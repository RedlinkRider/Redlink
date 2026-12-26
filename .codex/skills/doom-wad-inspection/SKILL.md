---
name: doom-wad-inspection
description: Inspect local Doom WAD directories and classic maps, trace BSP sectors and nearby linedefs, and diagnose discrepancies between authored geometry, collision, and rendered coverage. Use for Doom map and lump investigation when a read-only probe or crustywad would help.
---

# Doom WAD inspection

Start with the exact WADs, mount order, map marker, and a player position or camera from the report. PWADs override complete map groups. Lookup for flats and textures is separate and can depend on the base IWAD and other mounts.

Use the bundled standard-library Python probe for quick, read-only inspection. Run it from the repository root, where the owner’s WADs are.

```sh
python3 .codex/skills/doom-wad-inspection/scripts/inspect_wad.py freedoom2.wad --list
python3 .codex/skills/doom-wad-inspection/scripts/inspect_wad.py freedoom2.wad --map MAP04 --radius 128
python3 .codex/skills/doom-wad-inspection/scripts/inspect_wad.py freedoom2.wad --map MAP04 --point 527.4 -375.4
python3 .codex/skills/doom-wad-inspection/scripts/inspect_wad.py freedoom2.wad --map MAP04 --walk 135 120 --step 0.25
```

The map report identifies the player-one start, BSP leaf, seg sides, sector heights and flats, and nearby authored linedefs. The walk samples the original BSP in a straight line. Reported floor changes are data, and can be compared with the engine’s movement limits. To inspect an extremely narrow strip, decrease the step or use exact points either side.

For extended nodes, UDMF, Doom 64, or engine-specific map assembly, prefer an existing crustywad CLI or the repository’s loader. Read the local version’s help or source to confirm command syntax and feature flags. If an engine binary is present, run its own diagnostics first. In Redlink these are the `redlink dev` tools, documented in `docs/developer-tools/tools.md`:

```sh
cargo run --release -p redlink -- dev map-geometry -iwad freedoom2.wad -warp 4
cargo run --release -p redlink -- dev specials -iwad freedoom2.wad -warp 4
cargo run --release -p redlink -- dev specials --special 242 -iwad freedoom2.wad
```

`map-geometry` reports rejected plane leaves. `specials` lists line specials with their meaning under the map’s compatibility profile; with `--special`, it lists the lines, the sectors their tag selects, and a spot to stand on. The engine’s `check_position` function returns the effective floor, ceiling, and blocking linedef, when present. Compile a narrow temporary probe only if those runtime facts are needed and an existing binary cannot expose them.

Keep three kinds of evidence distinct:

- **Authored geometry.** Compare actual sidedefs, flags, and heights. A missing upper or lower texture is a wall-tier property. A flat can be uniformly black in the mounted data.
- **BSP ownership.** Locate the sample in the WAD’s tree and inspect its whole seg run. Side 0 faces the linedef’s right side in map coordinates. A one-seg leaf can rely on implicit partition edges. A self-referencing linedef alone cannot identify the visible room.
- **Runtime behavior.** A clear position probe can still yield a step above the player’s limit. A valid polygon can have the wrong height or be absent from a rendered frame. Recheck the same position or view after any change.
