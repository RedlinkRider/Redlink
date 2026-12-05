# Redlink

> [!NOTE]
> Redlink is in early development, so expect bugs and unfinished features. If you run into a problem or have feedback, please [open an issue](https://github.com/redlinkrider/redlink/issues).

![E1M1 rednered in Redlink.](assets/e1m1-wayland.png)

Redlink is an independent, modern Doom engine written in Rust, built from first principles with an emphasis on correctness, performance, maintainability, and developer experience. It aims to be faithful to Doom’s gameplay and content without inheriting the limitations of its original implementation, with room for future support for modern mapping and modding features.

## What works today

- Load a Doom IWAD, choose a map, and explore with Doom-style movement and collision.
- Open supported doors, operate supported floor movers, and collect health, armor, ammo, and keys.
- Use the classic automap to follow, pan, and zoom around the level.

Map rendering still has gaps across the original levels. Combat, monsters, weapons, and campaign progression are not implemented yet.

## Get started

Prerequisite: Rust 1.100+

Graphics are tested with Vulkan. Supposedly compatible with OpenGL, Metal and DirectX 12, as well.

From the repository root:

```
cargo test --workspace
cargo build --workspace
```

Run the executable’s help:

```
cargo run -p redlink -- --help
```

Run the game with an IWAD:

```
cargo run -p redlink -- --iwad /path/to/doom2.wad
```

For the full set of supported flags, see Help. (TODO: work in progress)

## Architecture

See the [Rust crate architecture guide](docs/crate-architecture.md) for workspace dependencies, state ownership, and how startup and the frame loop cross crate boundaries.

## Contributing

> [!NOTE]
> Redlink is still in early development, and I currently guide most decisions about its direction and development. Broad community contributions aren't planned yet, but focused contributions and constructive feedback are welcome.

Before opening a pull request, read [Getting started](docs/00_START.md) and the [engineering standards](docs/engineering-standards.md). Include reproducible steps in bug reports and record the provenance of any assets or fixtures.

## Credits

**[RedlinkRider](https://github.com/redlinkrider)** — project author and maintainer.

**Budavári Márk / [budavarimark](https://github.com/budavarimark)** — BSP and player-movement
corrections, & classic and Boom rendering-compatibility contributions.

**Amir Masri and the [crustywad](https://github.com/masriamir/crustywad) project** — safe, typed Doom WAD and map-format decoding used in the project.

**Technical references:**

**Daniel Olano / [NeuroDoom](https://codeberg.org/olanod/NeuroDoom)** and **Luke Jones / [room4doom](https://gitlab.com/flukejones/room4doom)** — useful references for (among others) player-movement design and edge cases. This project contains no code copied from these projects.

**id Software's Classic Doom source / [DoomGeneric](https://github.com/ozkl/doomgeneric)** — references for classic gameplay and movement behavior. **[PrBoom+](https://github.com/coelckers/prboom-plus)** — reference for Boom generalized special definitions.

Redlink is an independent project and is not affiliated with or endorsed by id Software.

## License

Redlink is free software licensed under the [GNU General Public License, version 3 only (`GPL-3.0-only`)](LICENSE).

You may redistribute and/or modify it under the terms of that license. There is no warranty, to the extent permitted by law.
