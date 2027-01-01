<p align="center">
  <img align="center" src="public/assets/redlink-logo.png" alt="Redlink logo">
</p>

<h1 align="center">Redlink</h1>

<p align="center">
  <a href="https://github.com/RedlinkRider/Redlink/actions/workflows/tag-builds.yml"><img src="https://img.shields.io/github/actions/workflow/status/RedlinkRider/Redlink/tag-builds.yml?label=build" alt="Build status"></a>
  <a href="https://github.com/RedlinkRider/Redlink/tags"><img src="https://img.shields.io/github/v/tag/RedlinkRider/Redlink?sort=semver&label=version" alt="Latest version"></a>
  <a href="#build-targets"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-blue" alt="Platforms: Linux, Windows and macOS"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue" alt="License: GPL-3.0-or-later"></a>
</p>

**Redlink** is a modern Doom source port written in Rust, built for playing Doom and its mods, with an emphasis on performance, maintainability, and developer experience. It aims to keep the feel of the original without inheriting its limitations.

![E1M1 rendered in Redlink.](public/assets/e1m1-wayland.png)

<p align="center"><i>Doom E1M1</i></p>

![Frozen Time rendered in Redlink.](public/assets/frozent-wayland.png)

<p align="center"><i><a href="https://doomwiki.org/wiki/Frozen_Time">Frozen Time</a> by Alexander "Eternal" S.</i></p>

Support for more modern mapping and modding features is on the way.

## Features 

- Vanilla Doom and Doom 2 gameplay loop from start to finish.
  - Combat, pickups, doors and lifts, the automap, level traversal, intermissions, boss fights, statistics.
- Running mods: vanilla and limit-removing maps, DeHackEd patches and most features of Boom, MBF and MBF21 maps. 
- GPU-accelerated rendering with widescreen support, classic palette effects and customizable FOV.
  - Large maps run well, and performance on huge ones is still improving.
- Sound effects, and music through OPL emulation.
- Custom options menu for an extended set of settings, persisted in a CFG file.
  - Compatibility flags for imitating engine quirks and staying close to the original. *(broad set of settings in progress)*
- Quicksave with F6 and quickload with F9. *The Load Game and Save Game menus are in progress.*
- Open to developers: Written in Rust as separate crates, with [developer tools](docs/developer-tools/README.md) for profiling, automated screenshots, and more.

Redlink has been playtested thoroughly but discrepancies may remain here and there. In addition, certain extra features (most notably settings and devtools) may still be rough so far.

[More details and documentation. (Work in Progress)](/public/docs/README.md)

> [!NOTE]
> Redlink is in early development, so expect bugs and unfinished features. If you run into a problem or have feedback, please [open an issue](https://github.com/redlinkrider/redlink/issues).

Redlink is developed with the help of AI tools; see [how they are used](#use-of-ai-tools).

## Get started

You need a Doom IWAD: one from a copy of the game you own, or the free [Freedoom](https://freedoom.github.io/).

Download the archive for your [build target](#build-targets) from the artifacts of a successful
[version tag build](https://github.com/RedlinkRider/Redlink/actions/workflows/tag-builds.yml).
Artifacts expire after seven days.

Launch Redlink from a terminal in the extracted folder. For example, on Linux or macOS run

```
./redlink --iwad /path/to/doom2.wad
```

For the full set of supported flags, run the executable with `--help`.

### Build yourself

Prerequisite: Rust 1.100+

On Linux, install `pkg-config` and the ALSA development files first.
- Debian and Ubuntu: `sudo apt install pkg-config libasound2-dev`
- Fedora: `sudo dnf install pkgconf-pkg-config alsa-lib-devel`
- Arch: `sudo pacman -S pkgconf alsa-lib`

From the repository root:

```
cargo test --workspace
cargo build --release --workspace
```

To build only the redlink app without developer tools:

```
cargo build --release -p redlink --no-default-features
```


Run the executable’s help:

```
cargo run --release -p redlink -- --help
```

Run the game with an IWAD:

```
cargo run --release -p redlink -- --iwad /path/to/doom2.wad
# or the build result directly:
./target/release/redlink --iwad /path/to/doom2.wad
```

Add a mod or a patch:

```
cargo run --release -p redlink -- --iwad /path/to/doom2.wad --file mod.wad --deh patch.deh
```

Some mods name the IWAD they were made for, in a `GAMECONF` lump. If Redlink finds that IWAD beside the mod or beside
yours, it starts it and ignores `--iwad`. The log says so.

Run developer tools:
```
cargo run --release -p redlink -- dev gpu
# or the build result directly:
./target/release/redlink dev gpu
```

You can explore developer tool examples in crate `redlink-samples`.

### Build targets

Redlink supports these build targets. The tier is the Rust toolchain's.

| Target | Triple | Details | Tier |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | 64-bit Linux (kernel 3.2+, glibc 2.17+) | 1 |
| Windows x86_64 (GNU) | `x86_64-pc-windows-gnu` | 64-bit MinGW (Windows 10+, Windows Server 2016+) | 1 |
| macOS Intel | `x86_64-apple-darwin` | 64-bit Intel | 2 |
| macOS Apple silicon | `aarch64-apple-darwin` | ARM64 | 1 |

The two macOS archives contain separate, ad hoc signed executables. Native macOS builds
and Metal frame presentation still need verification.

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

### Technical reference

Redlink wouldn't exist without the decades of accumulation of technical knowledge and know-how of developers in the Doom community. For this reason, the following projects were used as technical reference for compatibility and feature parity:
- **Daniel Olano / [NeuroDoom](https://codeberg.org/olanod/NeuroDoom)** — structural reference for organizing player physics.
- **Luke Jones / [room4doom](https://gitlab.com/flukejones/room4doom)** — behavior cross-checks for player movement and classic linedef actions, and the text of the Boom key-lock messages.
- **Nick St. Laurent and the contributors of [Helion](https://github.com/Helion-Engine/Helion)**  — reference for modern Doom-port behavior and design.
- **Fabian Greffrath and the contributors of [Crispy Doom](https://github.com/fabiangreffrath/crispy-doom)** — reference for the accessibility settings.
- **TeamTNT, for Boom, and Andrey Budko and the contributors of [PrBoom+](https://github.com/coelckers/prboom-plus)** — reference for Boom's generalized specials and compatibility behavior, and the source of the Boom and MBF rows in Redlink's data tables.
- **Developers of [DoomGeneric](https://github.com/ozkl/doomgeneric)** — cross-references for classic behavior.
- **Matt Tropiano / [DoomTools](https://github.com/MTrop/DoomTools)** — cross-checks for the DeHackEd, MBF and MBF21 tables.

### Use of AI tools

Redlink uses LLM tools for research, implementation, debugging and documentation. The project maintainer handles project direction, new features, architectural decisions, interpersonal communications and most playtesting, and takes responsibility for the result.

Much of `/docs` was drafted with AI assistance. Those documents are a starting point, and may miss details or fall behind the code. A human-curated guide in [`/public/docs`](public/docs/README.md) is in progress.

*No artwork in Redlink is AI-generated.* The project aims to draw its own additions (such as the extended Options menu) using only graphics from loaded IWADs. Any custom artwork is listed in [`/public/docs/assets.md`](/public/docs/assets.md).

## License

Redlink is free software licensed under the [GNU General Public License, version 3 or any later version (`GPL-3.0-or-later`)](LICENSE).

You may redistribute and/or modify it under the terms of that license. There is no warranty, to the extent permitted by law.

Redlink is an independent project and is not affiliated with or endorsed by id Software.

Redlink includes [text strings](docs/licensing/original-strings.md) and [data tables](docs/licensing/original-tables.md) from the original Doom source release; the tables also have rows from PrBoom+. Other third-party material is listed in the [third-party notices](docs/third-party-notices.md).
