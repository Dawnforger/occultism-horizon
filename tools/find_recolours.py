#!/usr/bin/env python3
"""Writes tools/recolours.json: which of Occultism's textures are a Minecraft texture with its colours
swapped, and the swap. The package may not carry those pictures (Horizon's mod policy), so
tools/recolour.py leaves them out and has the mod recolour the player's own at load.

    python3 tools/find_recolours.py <Occultism textures folder> <Minecraft textures folder>

Needs Pillow and numpy, and is only run when a texture is added to TEXTURES. The table holds colours
and the pixels that aren't Minecraft's, never its pictures.
"""
import collections
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SILVER = "silver"
BOOKS = ("book_of_calling_cleaner", "book_of_calling_farmer", "book_of_calling_lumberjack", "book_of_calling_transport_items")
# Ours -> the Minecraft texture it was made from, as the registry's review and a comparison of every
# texture (the same shape, the same light and dark) found them.
TEXTURES = {
    **{f"block/{SILVER}_{n}": f"block/copper_{n}" for n in (
        "bars", "bulb", "bulb_lit", "bulb_powered", "bulb_lit_powered", "chain", "door_top", "door_bottom", "grate", "trapdoor")},
    "block/chiseled_silver": "block/chiseled_copper",
    "block/cut_silver": "block/cut_copper",
    "block/otherplanks": "block/bed_down",
    "block/otherworld_leaves": "block/oak_leaves",
    "block/spirit_campfire_log_lit": "block/soul_campfire_log_lit",
    "block/spirit_lantern": "block/copper_lantern",
    "block/spirit_torch": "block/torch",
    "item/silver_door": "item/copper_door",
    "item/silver_ingot": "item/copper_ingot",
    "item/silver_chain": "item/copper_chain",
    "item/spirit_lantern": "item/weathered_copper_lantern",
    "item/infused_sword": "item/golden_sword",
    "item/infused_horse_armor": "item/copper_horse_armor",
    **{f"item/{n}": "item/book" for n in BOOKS},
    **{f"item/{SILVER}_{n}": f"item/iron_{n}" for n in (
        "axe", "hoe", "pickaxe", "shovel", "sword", "spear", "spear_in_hand", "helmet", "chestplate", "leggings", "boots",
        "horse_armor", "nautilus_armor")},
    **{f"item/infused_{n}": f"item/iron_{n}" for n in (
        "helmet", "chestplate", "leggings", "boots", "nautilus_armor", "spear", "spear_in_hand")},
    **{f"item/{n}": "item/sugar" for n in (
        "amethyst_dust", "lapis_dust", "netherite_scrap_dust", "otherworld_ashes", "crushed_ice", "crushed_packed_ice",
        "crushed_blue_ice", "gold_dust", "emerald_dust", "echo_dust", "netherite_dust")},
    **{f"item/{n}": "item/glowstone_dust" for n in ("copper_dust", "iesnium_dust", "iron_dust", "silver_dust", "crushed_end_stone")},
    "item/obsidian_dust": "item/redstone",
    # Minecraft's own colours, with some of Occultism's pixels over them.
    "block/silver_ore": "block/stone",
    "block/silver_ore_deepslate": "block/deepslate",
    "item/spirit_campfire": "item/soul_campfire",
}
UNCHANGED = ("block/silver_ore", "block/silver_ore_deepslate", "item/spirit_campfire", "block/spirit_torch")


def pixels(path):
    return np.array(Image.open(path).convert("RGBA"))


def main():
    ours, minecraft = Path(sys.argv[1]), Path(sys.argv[2])
    table = {}
    for name, base in sorted(TEXTURES.items()):
        a, b = pixels(ours / f"{name}.png"), pixels(minecraft / f"{base}.png")
        # A made sprite can't move: the first frame.
        a, b = a[:a.shape[1]], b[:b.shape[1]]
        if a.shape != b.shape:
            sys.exit(f"{name}: {a.shape} is not {base}'s {b.shape}")
        a[a[..., 3] == 0] = 0
        votes = collections.defaultdict(collections.Counter)
        for source, target in zip(map(tuple, b.reshape(-1, 4)), map(tuple, a.reshape(-1, 4))):
            if source[3]:
                votes[source[:3]][target] += 1
        swap = {} if name in UNCHANGED else {s: c.most_common(1)[0][0] for s, c in votes.items()}
        flat = [swap.get(s[:3], s) if s[3] else (0, 0, 0, 0) for s in map(tuple, b.reshape(-1, 4))]
        own = {n: "%02x%02x%02x%02x" % tuple(map(int, o if o[3] else (0, 0, 0, 1)))
               for n, (o, made) in enumerate(zip(map(tuple, a.reshape(-1, 4)), flat)) if o != tuple(made)}
        table[name] = {"base": base, "size": a.shape[1::-1], "own": own, "swap": {
            "%02x%02x%02x" % tuple(map(int, s)): "%02x%02x%02x%02x" % tuple(map(int, t)) for s, t in sorted(swap.items())}}
        print(f"{name:36} <- {base:32} {len(swap):3} colours, {len(own):3} pixels of its own")
    out = Path(__file__).resolve().parent / "recolours.json"
    out.write_text("{\n" + ",\n".join(f"{json.dumps(n)}: {json.dumps(t)}" for n, t in table.items()) + "\n}\n")
    print(f"{len(table)} textures, {len({t['base'] for t in table.values()})} of Minecraft's")


if __name__ == "__main__":
    main()
