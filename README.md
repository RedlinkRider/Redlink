# Redlink

A Doom source port written in Rust.

## Get started

Prerequisites:
* Rust 1.100+
* SDL3

Graphics are compatible with Vulkan, OpenGL, Metal and DirectX 12.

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

## Credits

**RedlinkRider** — project author and maintainer.

Redlink is an independent project and is not affiliated with or endorsed by id Software.

## License

Redlink is free software licensed under the [GNU General Public License, version 2](LICENSE).

You may redistribute and/or modify it under the terms of that license. There is no warranty, to the extent permitted by law.