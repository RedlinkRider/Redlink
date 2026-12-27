<p align="center">
  <img align="center" width="150" src="public/assets/redlink-logo.png" alt="Redlink logo">
</p>

# Redlink

> [!NOTE]
> Redlink is in early development, so expect bugs and unfinished features. If you run into a problem or have feedback, please [open an issue](https://github.com/redlinkrider/redlink/issues).

![E1M1 rendered in Redlink.](public/assets/e1m1-wayland.png)

Redlink is an independent, modern Doom engine written in Rust, built from first principles with an emphasis on correctness, performance, maintainability, and developer experience. It aims to be faithful to Doom’s gameplay and content without inheriting the limitations of its original implementation, with room for future support for modern mapping and modding features.

## Features 

- Vanilla Doom and Doom 2 gameplay loop.
  - Combat, pickups, doors and lifts, the automap, level traversal, intermissions, boss fights, statistics.
- Loading vanilla-compatible maps, even with custom textures. Limit-removing supported. 
- GPU-accelerated rendering with widescreen support, classic palette effects and customizable FOV.
  - Renderer performance has been measured on large maps. (`nuts.wad` works!)
- Custom options menu for an extended set of settings, persisted in a CFG file.
  - Compatibility flags for imitating engine quirks.
- [Developer tools](docs/developer-tools/README.md) for things like profiling and automated screenshots. Available via `redlink dev`.
- Quicksave with F6 and quickload with F9. The Load Game and Save Game menus are still missing.

Redlink has been playtested thoroughly but discrepancies may remain here and there. In addition, certain extra features (most notably settings and devtools) may be lackluster so far.

There's a lot of planned features - Boom-compatibility is certainly a goal.

[More details and documentation. (Work in Progress)](/public/docs/README.md)

Redlink is developed with the help of AI tools; see [how they are used](#use-of-ai-tools).

## Get started

Prerequisite: Rust 1.100+

On Linux, have `pkg-config` and the ALSA development files installed.
- `libasound2-dev` on Debian and Ubuntu
- `alsa-lib-devel` on Fedora
- `alsa-lib` on Arch

Without them the build stops with `Package alsa was not found in the pkg-config search path`.

From the repository root:

```
cargo test --workspace
cargo build --workspace
```

To build only the redlink app without developer tools:

```
cargo build -p redlink --no-default-features
```


Run the executable’s help:

```
cargo run -p redlink -- --help
```

Run the game with an IWAD:

```
cargo run -p redlink -- --iwad /path/to/doom2.wad
# or the build result directly:
./target/debug/redlink --iwad /path/to/doom2.wad
```

Run developer tools:
```
cargo run -p redlink -- dev gpu
# or the build result directly:
./target/debug/redlink dev gpu
```

You can explore samples of developer tool examples in crate `redlink-samples`.

For the full set of supported flags, see Help. (TODO: work in progress)

### Build targets

Builds have been tried on these Rust targets so far:

| Target | Triple | Details | Tier |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | 64-bit Linux (kernel 3.2+, glibc 2.17+) | 1 |
| Windows x86_64 (GNU) | `x86_64-pc-windows-gnu` | 64-bit MinGW (Windows 10+, Windows Server 2016+) | 1 |

Other build targets are planned for support.

See [Graphics backend selection](docs/architecture/platform-rendering.md#graphics-backend-selection)
for the selectable backends and documented frame verification.

## Architecture

See the [Rust crate architecture guide](docs/architecture/crates.md) for workspace dependencies, state ownership, and how startup and the frame loop cross crate boundaries.

## Contributing

> [!NOTE]
> Redlink is still in early development, and the project maintainer currently guides most decisions about its direction and development. Broad community contributions aren't planned yet, but focused contributions and constructive feedback are welcome.

Before opening a pull request, read [Getting started](docs/00_START.md) and the [engineering standards](docs/engineering-standards.md). Include reproducible steps in bug reports and record the provenance of any assets or fixtures.

## Credits

**[RedlinkRider](https://github.com/redlinkrider)** — project author and maintainer.

**Budavári Márk / [budavarimark](https://github.com/budavarimark)** — BSP and player-movement
corrections, & classic and Boom rendering-compatibility contributions.

**id Software** — the [original Doom source code](https://github.com/id-Software/DOOM).

**Developers and contributors of the crates used in Redlink**:
- The gfx-rs developers / [wgpu](https://github.com/gfx-rs/wgpu) — the graphics layer beneath the entire renderer.
- The winit contributors / [winit](https://github.com/rust-windowing/winit) — windowing and input across platforms.
- Amir Masri / [crustywad](https://github.com/masriamir/crustywad) — safe, typed Doom WAD and map-format decoding.
- ...and the authors of every other crate Redlink builds on, as well as the Rust community at large.

## Technical reference

Redlink wouldn't exist without the decades of accummulation of technical knowledge and know-how of developers in the Doom community. For this reason, the following projects were used as technical reference for compatibility and feature parity:
- Daniel Olano / [NeuroDoom](https://codeberg.org/olanod/NeuroDoom) — structural reference for organizing player physics.
- Luke Jones / [room4doom](https://gitlab.com/flukejones/room4doom) — behavior cross-checks for player movement and classic linedef actions, and the text of the Boom key-lock messages.
- Matt Tropiano / [DoomTools](https://github.com/MTrop/DoomTools) — MBF & DeHackEd parity.
- Nick St. Laurent and the contributors of [Helion](https://github.com/Helion-Engine/Helion)  — reference for modern Doom-port behavior and design.
- Fabian Greffrath and the contributors of [Crispy Doom](https://github.com/fabiangreffrath/crispy-doom) — reference for the accessibility settings.
- TeamTNT, for Boom, and Andrey Budko and the contributors of [PrBoom+](https://github.com/coelckers/prboom-plus) — reference for Boom's generalized specials and compatibility behavior.
- Developers of [DoomGeneric](https://github.com/ozkl/doomgeneric) — cross-references for classic behavior.

### Use of AI tools

Redlink uses LLM tools for research, implementation, debugging and documentation. The project maintainer handles project direction, new features, architectural decisions, interpersonal communications and most playtesting, and takes responsibility for the result.

Much of `/docs` was drafted with AI assistance. Those documents are a starting point, and may miss details or fall behind the code. A human-curated guide in [`/public/docs`](public/docs/README.md) is in progress.

*No artwork in Redlink is AI-generated.* The project aims to draw its own additions (such as the extended Options menu) using only graphics from loaded IWADs. Any custom artwork is listed in [`/public/docs/assets.md`](/public/docs/assets.md).

## License

Redlink is free software licensed under the [GNU General Public License, version 3 only (`GPL-3.0-only`)](LICENSE).

You may redistribute and/or modify it under the terms of that license. There is no warranty, to the extent permitted by law.

Redlink is an independent project and is not affiliated with or endorsed by id Software.

Redlink includes text strings from the original Doom source release; see [their provenance](docs/licensing/original-strings.md). Other third-party material is listed in the [third-party notices](docs/third-party-notices.md).
