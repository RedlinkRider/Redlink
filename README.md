# Redlink

A Doom source port written in Rust.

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
