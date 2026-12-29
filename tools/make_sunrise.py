#!/usr/bin/env python3
"""Writes mod-sunrise/, the port's package for Sunrise, from mod/, the package for Horizon.

Sunrise (github.com/sunrise-org/sunrise) is a fork of Horizon whose mod system is Horizon's under
its own names: a `.smod` with `sunrise-mod.toml`, the `sunrise-mod-api` crate from `.sunrise/sdk`,
the `sunrise_mod` and `sunrise_part` attributes, `data/<id>/sunrise/` for content declarations and
`[native] sunrise = "<build>"`. Everything else is mod/ as it is: one source, two packages. Where
the two APIs differ, the code goes through `platform`: src/platform/horizon.rs in mod/,
sunrise/platform.rs, kept outside mod/ so the Horizon package doesn't carry it, compiled here
as src/platform/sunrise.rs (a native package may not choose Cargo features).

    python3 tools/make_sunrise.py          # then: cd mod-sunrise && cargo sunrise-mod build

mod-sunrise/ is generated: edit mod/ (or tools/build_content.py) and run this again. Its fetched
SDK (mod-sunrise/.sunrise/) is kept between runs.
"""
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "mod"
OUT = ROOT / "mod-sunrise"
# The Sunrise build this is made for (Dev 2026-12-02, whose signed SDK it compiles against).
# Move it forward deliberately, to a Dev build with an SDK release, as horizon-mod.toml's pin.
SUNRISE = "814d486a73389a36d02a4e5b1e04e43edd13a439"
# That build's game version and the horizon-mixins commit its SDK names, which differ from Horizon's.
SUNRISE_GAME = "26.3"
SUNRISE_MIXINS = "e59da9094f0c2fdda6c627fe9eff22dec6a906f0"
# Kept between runs: the fetched SDK and the build output.
KEEP = {".sunrise", "target", "Cargo.lock"}


def die(message):
    sys.exit(f"make_sunrise: {message}")


def replace_once(text, old, new, what):
    if old not in text:
        die(f"{what}: {old!r} not found; mod/ changed shape, update this script")
    return text.replace(old, new)


def manifest(text):
    """horizon-mod.toml as sunrise-mod.toml: the same mod, pinned to a Sunrise build."""
    text = re.sub(r'(?m)^horizon = "[0-9a-f]{40}"$', f'sunrise = "{SUNRISE}"', text)
    text = re.sub(r'(?m)^game = "[0-9.]+"$', f'game = "{SUNRISE_GAME}"', text)
    text = re.sub(r'(?m)^mixins = "[0-9a-f]{40}"$', f'mixins = "{SUNRISE_MIXINS}"', text)
    if f'sunrise = "{SUNRISE}"' not in text:
        die("horizon-mod.toml has no [native] horizon pin")
    text = re.sub(r"(?m)^# The Horizon build this is made for.*\n(# .*\n)*",
                  "# The Sunrise build this is made for (written by tools/make_sunrise.py from mod/horizon-mod.toml).\n", text)
    # Sunrise's registry lists the port as `occultism`: the id is the namespace, and the
    # `occultism_horizon` listing's namespace line and AdLf0208's incompatibility are Horizon's alone.
    text = replace_once(text, 'id = "occultism_horizon"\n', 'id = "occultism"\n', "id")
    text = re.sub(r"(?m)^# Its files and in-game ids.*\nnamespaces = .*\n", "", text)
    text = re.sub(r"(?m)\n# AdLf0208's port.*\n\[incompatible\]\n(.*\n)*", "", text)
    if "namespaces" in text or "[incompatible]" in text:
        die("horizon-mod.toml's namespace or incompatible lines changed shape")
    text = replace_once(text, "port to Horizon of Occultism", "port to Sunrise of Occultism", "description")
    text = replace_once(text, "Dawnforger (Horizon port)", "Dawnforger (Sunrise port)", "authors")
    return text


def cargo(text):
    """Cargo.toml against Sunrise's SDK."""
    text = replace_once(text, 'horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }',
                        'sunrise-mod-api = { path = ".sunrise/sdk/api/crates/sunrise-mod-api" }', "Cargo.toml")
    text = re.sub(r"(?m)^# The SDK of the build.*\n(# .*\n)*",
                  "# The SDK of the build sunrise-mod.toml's [native] sunrise pins: any cargo sunrise-mod command\n"
                  "# fetches it into .sunrise/sdk/.\n", text)
    return text


def strip_horizon_only(text, what):
    """Drops the lines from `// #horizon-begin` to `// #horizon-end`: hooks only Horizon has, whose
    Sunrise forms are in sunrise/platform.rs or in a `#sunrise` block beside them.

    Uncomments the lines from `// #sunrise-begin` to `// #sunrise-end`: Sunrise's form of the code,
    kept next to Horizon's as comments, so Horizon's compiler skips it. Each line in one starts
    `// ` (after its indent), or is blank."""
    out, block = [], None
    for n, line in enumerate(text.split("\n"), 1):
        mark = line.strip()
        if mark.startswith("// #horizon-begin") or mark.startswith("// #sunrise-begin"):
            if block:
                die(f"{what}:{n}: a #{block} block inside another")
            block = "horizon" if "#horizon" in mark else "sunrise"
        elif mark.startswith("// #horizon-end") or mark.startswith("// #sunrise-end"):
            if block != ("horizon" if "#horizon" in mark else "sunrise"):
                die(f"{what}:{n}: {mark} without its begin")
            block = None
        elif block == "horizon":
            continue
        elif block == "sunrise":
            indent = line[: len(line) - len(line.lstrip())]
            if mark == "":
                out.append("")
            elif mark == "//" or mark.startswith("// "):
                out.append(indent + mark[3:])
            else:
                die(f"{what}:{n}: a line in a #sunrise block isn't commented out: {line!r}")
        else:
            out.append(line)
    if block:
        die(f"{what}: #{block}-begin without an end")
    return "\n".join(out)


def source(text):
    """A Rust source as Sunrise names the attributes, with Sunrise's `platform`."""
    return text.replace("mod_api::horizon_mod]", "mod_api::sunrise_mod]").replace(
        "mod_api::horizon_part]", "mod_api::sunrise_part]").replace(
        '#[path = "platform/horizon.rs"]', '#[path = "platform/sunrise.rs"]')


def main():
    if not (SRC / "horizon-mod.toml").exists():
        die("run tools/build_content.py first: mod/horizon-mod.toml is missing")
    OUT.mkdir(exist_ok=True)
    for old in OUT.iterdir():
        if old.name not in KEEP:
            shutil.rmtree(old) if old.is_dir() else old.unlink()
    for item in SRC.iterdir():
        if item.name in {".horizon", "target", "Cargo.lock", "horizon-mod.toml", "Cargo.toml"}:
            continue
        if item.is_dir():
            shutil.copytree(item, OUT / item.name)
        else:
            shutil.copy2(item, OUT / item.name)
    (OUT / "sunrise-mod.toml").write_text(manifest((SRC / "horizon-mod.toml").read_text()))
    (OUT / "Cargo.toml").write_text(cargo((SRC / "Cargo.toml").read_text()))
    for rs in (OUT / "src").rglob("*.rs"):
        rs.write_text(strip_horizon_only(source(rs.read_text()), rs.relative_to(OUT)).replace(
            '"occultism_horizon:recolour"', '"occultism:recolour"'))
    (OUT / "src" / "platform" / "horizon.rs").unlink()
    shutil.copy2(ROOT / "sunrise" / "platform.rs", OUT / "src" / "platform" / "sunrise.rs")
    # The atlases name the mod's own source by its id there.
    for atlas in (OUT / "assets" / "minecraft" / "atlases").glob("*.json"):
        atlas.write_text(replace_once(atlas.read_text(), "occultism_horizon:recolour", "occultism:recolour", atlas.name))
    # Content declarations: data/<id>/horizon/ is data/<id>/sunrise/ there.
    for declared in (OUT / "data").glob("*/horizon"):
        declared.rename(declared.with_name("sunrise"))
    print(f"mod-sunrise written for Sunrise {SUNRISE[:7]}")


if __name__ == "__main__":
    main()
