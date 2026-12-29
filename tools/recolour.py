"""Leaves the pictures that are Minecraft's, recoloured, out of the package (Horizon's mod policy: no
Minecraft textures, also not when Occultism carries them). Run by tools/build_content.py on what it wrote.

- tools/recolours.json (tools/find_recolours.py) names each such texture, Minecraft's, the colour swap
  and the pixels that are Occultism's own. The mod makes the sprite from the player's own files when the
  atlases load (mod/src/recolour.rs); the package has the colours, and
  at the texture's place only Occultism's pixels.
- Worn armour isn't in an atlas: it is Minecraft's iron armour under a constant tint.
- A made sprite can't move, so the flames are drawn here, in Occultism's colours; so are three blocks whose
  pictures follow Minecraft's gold and quartz blocks too closely.
"""
import json
import random
import struct
import zlib
from pathlib import Path

MOD = "occultism"
# Occultism's armour: Minecraft's layer it is drawn from and the tint nearest its own colours.
ARMOUR = {"silver": ("minecraft:iron", 0xF2FFFF), "attuned_crystal": ("minecraft:iron", 0xF8E9FF)}


def write_png(path, width, height, pixels):
    """RGBA `pixels` (4-tuples, in reading order)."""
    rows = b"".join(b"\0" + bytes(v for p in pixels[y * width:(y + 1) * width] for v in p) for y in range(height))

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")


def ramp(path, read_png, steps=None):
    """The colours of a picture, dark to light, each as often as it has it; or `steps` of them."""
    _, _, rows = read_png(path)
    colours = sorted((tuple(r[i:i + 3]) for r in rows for i in range(0, len(r), 4) if r[i + 3] > 127),
                     key=lambda c: 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2])
    return [colours[min(len(colours) - 1, round(i * (len(colours) - 1) / (steps - 1)))] for i in range(steps)] if steps else colours


def flames(size, frames, colours, seed, hearth):
    """`frames` pictures of a fire that ends as it began: heat rises, spreads and cools by a noise that repeats.
    A `hearth` fire is a cone in the middle; else it burns along the whole ground."""
    rng = random.Random(seed)
    noise = [[(rng.choice((-1, 0, 0, 1)), rng.random()) for _ in range(size * size)] for _ in range(frames)]
    ground = [rng.uniform(0.6, 1.0) for _ in range(size)]
    heat = [[0.0] * size for _ in range(size)]
    out = []
    # The first rounds only bring it to where it repeats.
    for tick in range(frames * 4):
        now = noise[tick % frames]
        new = [[0.0] * size for _ in range(size)]
        for x in range(size):
            middle = abs(x - (size - 1) / 2) / (size / 2)
            new[size - 1][x] = ground[x] if not hearth else max(0.0, 1.15 - middle * 1.1)
        for y in range(size - 1):
            for x in range(size):
                lean, cool = now[y * size + x]
                from_x = x + lean
                below = heat[y + 1][from_x % size] if not hearth else (heat[y + 1][from_x] if 0 <= from_x < size else 0.0)
                new[y][x] = max(0.0, below * 0.65 + heat[y + 1][x] * 0.35 - cool * (0.13 if hearth else 0.14))
        heat = new
        if tick >= frames * 3:
            out += [(0, 0, 0, 0) if h < 0.16 else (*colours[min(len(colours) - 1, int((h - 0.16) / 0.84 * len(colours)))], 255)
                    for row in heat for h in row]
    return out


# The flame that circles a bowl: each figure a step from the outer colour to the inner.
SPARK = ("...1....",
         "...12...",
         "..122...",
         "..1231..",
         ".123321.",
         ".123432.",
         ".1234321",
         "..12321.")


def draw(textures, read_png):
    blocks = textures / "block"
    for path in sorted(blocks.glob("spirit_fire_*.png")):
        write_png(path, 16, 512, flames(16, 32, ramp(path, read_png, 7), 1, False))
        write_json(path.with_name(path.name + ".mcmeta"), {"animation": {"frametime": 2}})
    path = blocks / "spirit_campfire_fire.png"
    write_png(path, 16, 256, flames(16, 16, ramp(path, read_png, 6), 2, True))
    write_json(path.with_name(path.name + ".mcmeta"), {"animation": {"frametime": 2}})
    path = textures / "particle" / "spirit_fire_flame.png"
    colours = ramp(path, read_png, 4)
    write_png(path, 8, 8, [(0, 0, 0, 0) if c == "." else (*colours[int(c) - 1], 255) for row in SPARK for c in row])
    # A plate with a lit upper left edge and a shaded lower right one; the metal has a stud in each corner.
    for name, seed, stud in (("silver_block", 3, True), ("polished_otherstone", 4, False), ("polished_otherrock", 5, False)):
        path = blocks / f"{name}.png"
        shades, rng = ramp(path, read_png, 9), random.Random(seed)
        pixels = []
        for y in range(16):
            for x in range(16):
                shade = 4 + rng.choice((-1, 0, 0, 0, 1))
                if x == 15 or y == 15:
                    shade = 1
                elif x == 0 or y == 0:
                    shade = 7
                elif stud and x in (2, 3, 12, 13) and y in (2, 3, 12, 13):
                    shade = 8 if x in (2, 12) and y in (2, 12) else 2 if x in (3, 13) and y in (3, 13) else 5
                elif stud and (x in (1, 14) or y in (1, 14)):
                    shade = 5
                pixels.append((*shades[shade], 255))
        write_png(path, 16, 16, pixels)


def swaps(out, textures, table):
    lines = []
    for name, t in table.items():
        picture = textures / f"{name}.png"
        picture.with_name(picture.name + ".mcmeta").unlink(missing_ok=True)
        # Clear where the mod puts Minecraft's.
        width, height = t["size"]
        write_png(picture, width, height, [tuple(bytes.fromhex(t["own"].get(str(n), "00000000"))) for n in range(width * height)])
        swap = ", ".join(f"(0x{a.upper()}, 0x{b.upper()})" for a, b in t["swap"].items())
        lines.append(f'    Recolour {{ name: "{name}", base: "{t["base"]}", own: {str(bool(t["own"])).lower()}, swap: &[{swap}] }},')
    (out / "src" / "recolour_data.rs").write_text(
        "// Generated by tools/recolour.py from tools/recolours.json: don't edit.\n\nuse super::recolour::Recolour;\n\n"
        "pub const RECOLOURS: &[Recolour] = &[\n" + "\n".join(lines) + "\n];\n")
    for atlas in ("blocks", "items"):
        write_json(out / "assets" / "minecraft" / "atlases" / f"{atlas}.json", {"sources": [{"type": "occultism_horizon:recolour"}]})


def armour(assets):
    for material, (texture, tint) in ARMOUR.items():
        path = assets / "equipment" / f"{material}.json"
        equipment = json.loads(path.read_text())
        for layer, parts in equipment["layers"].items():
            for part in parts:
                own = assets / "textures" / "entity" / "equipment" / layer / f"{part['texture'].split(':')[1]}.png"
                own.unlink(missing_ok=True)
                part.update({"texture": texture, "dyeable": {"color_when_undyed": tint}})
        write_json(path, equipment)


def apply(out, read_png):
    assets = out / "assets" / MOD
    table = json.loads((Path(__file__).resolve().parent / "recolours.json").read_text())
    draw(assets / "textures", read_png)
    swaps(out, assets / "textures", table)
    armour(assets)
    print(f"  made from the player's Minecraft: {len(table)} textures, {len(ARMOUR)} armours")
