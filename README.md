# Redlink

> [!NOTE]
> Redlink is in early development, so expect bugs and unfinished features. If you run into a problem or have feedback, please [open an issue](https://github.com/redlinkrider/redlink/issues).

![E1M1 rednered in Redlink.](assets/e1m1-wayland.png)

Redlink is an independent, modern Doom engine written in Rust, built from first principles with an emphasis on correctness, performance, maintainability, and developer experience. It aims to be faithful to Doom’s gameplay and content without inheriting the limitations of its original implementation, with room for future support for modern mapping and modding features.

## Features 

TODO :')

- [Developer tools](docs/developer-tools/README.md): with `redlink dev`, you can have IWAD, GPU, map geometry and actor simulation reports, frame statistics, and a PNG of any view rendered without a window, after running tics and trigger lines.

## What works today

- Load Doom IWAD maps and explore them with Doom-style movement and a GPU-rendered world.
- Interact with maps through pickups, doors, sector movers, and a developing set of combat and actor behaviors.
- Start at the title screen and use Doom's menus, including Options and the end-game confirmation.
- Use the automap, the count-up intermission with par times, and the finale with its story text, bunny scroll and
  Doom II cast call.

Redlink implements a partial slice of Doom gameplay. Map-rendering coverage, actor and weapon behavior, and full campaign play remain incomplete.

### Used crates

TODO. Not sure if needed, but may be nice for an intruction.

## Get started

Prerequisite: Rust 1.100+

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

You can explore samples of developer tool examples in crate `samples`.

For the full set of supported flags, see Help. (TODO: work in progress)

### Build targets

Builds have been tried on these Rust targets so far:

| Target | Triple | Details | Tier |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | 64-bit Linux (kernel 3.2+, glibc 2.17+) | 1 |
| Windows x86_64 (GNU) | `x86_64-pc-windows-gnu` | 64-bit MinGW (Windows 10+, Windows Server 2016+) | 1 |

<details>
<summary>Future targets</summary>

| Target | Triple | Tier | Why |
| --- | --- | --- | --- |
| Windows x86_64 (MSVC) | `x86_64-pc-windows-msvc` | 1 | The usual Windows toolchain - worth testing alongside GNU. |
| macOS Apple Silicon | `aarch64-apple-darwin` | 1 | Current Macs - would need Metal testing. |
| macOS Intel | `x86_64-apple-darwin` | 1 | Older Macs - could be bundled with Apple Silicon as a universal app. |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | 1 | ARM laptops and handhelds - graphics support varies by device. |
| Android ARM64 | `aarch64-linux-android` | 2 (no host tools) | Opens phones and tablets, but needs mobile lifecycle, touch controls, and app packaging. |
| WebAssembly | `wasm32-unknown-unknown` | 2 (no host tools) | Experimental. Browser runtime needs architectural reconsiderations (e.g. threading) before it can work; see the [web build notes](docs/web-build.md). |

</details>

See [Graphics backend selection](docs/architecture/platform-rendering.md#graphics-backend-selection)
for the selectable backends and documented frame verification.

## Architecture

See the [Rust crate architecture guide](docs/architecture/crates.md) for workspace dependencies, state ownership, and how startup and the frame loop cross crate boundaries.

## Contributing

> [!NOTE]
> Redlink is still in early development, and I currently guide most decisions about its direction and development. Broad community contributions aren't planned yet, but focused contributions and constructive feedback are welcome.

Before opening a pull request, read [Getting started](docs/00_START.md) and the [engineering standards](docs/engineering-standards.md). Include reproducible steps in bug reports and record the provenance of any assets or fixtures.

## Credits

**[RedlinkRider](https://github.com/redlinkrider)** — project author and maintainer.

**Budavári Márk / [budavarimark](https://github.com/budavarimark)** — BSP and player-movement
corrections, & classic and Boom rendering-compatibility contributions.

**Amir Masri and the [crustywad](https://github.com/masriamir/crustywad) project** — safe, typed Doom WAD and map-format decoding used in the project.

### Technical references

**Daniel Olano / [NeuroDoom](https://codeberg.org/olanod/NeuroDoom)** — for structural reference for player-physics organization.

**Luke Jones / [room4doom](https://gitlab.com/flukejones/room4doom)** — for behavior cross-check for player movement and classic linedef actions.

**The [Helion](https://github.com/Helion-Engine/Helion) contributors, including [Nick St. Laurent](https://github.com/nstlaurent)** — references for modern Doom-port behavior and design.

**[PrBoom+](https://github.com/coelckers/prboom-plus)** — for Boom generalized special definitions.

**[id Software's Classic Doom source](https://github.com/id-Software/DOOM) / [DoomGeneric](https://github.com/ozkl/doomgeneric)** — cross-references for classic behavior; original-source strings are included as documented in `docs/licensing/original-strings.md`.

Redlink is an independent project and is not affiliated with or endorsed by id Software.

## License

Redlink is free software licensed under the [GNU General Public License, version 3 only (`GPL-3.0-only`)](LICENSE).

You may redistribute and/or modify it under the terms of that license. There is no warranty, to the extent permitted by law.
