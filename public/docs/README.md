# Redlink - documentation

Work in progress.

## Crates

Redlink consists of the following crates:

`redlink-app`: the entry point. It handles the interfacing features of the game: progression, the HUD, timing, and much more.

`redlink-engine`: the Doom engine, essentially. Handles weapons, monster roster and AI, items, decorations, the automap, linedef actions, IWAD profiles, and so on.

`redlink-render`: display of maps from WAD data, palette handling, effects, everything around visuals.

`redlink-resources`: asset parsing and loading. Supports only WAD files so far; uses Rust crate `crustywad`.

`redlink-ui`: building and handling menus, button, texts, everything like that.

`redlink-definitions`: IWAD-specific texts and behaviour is defined here.

`redlink-input`: keyboard, mouse, and future controller handling.

`redlink-devtools`: under the hood behaviour with `redlink dev`.

`redlink-samples`: some example code for using Redlink in other Rust crates.

Redlink was created with modularity in mind; many of these crates can work as standalone modules for programming.