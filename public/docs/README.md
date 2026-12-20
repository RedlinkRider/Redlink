# Redlink - documentation

*Work in progress.*

Redlink is created with the ambition to have a source port for Doom that is feature-rich, performant, and developer-friendly.

Before moving on to more advanced mapping features and scripting, we're focusing on having solid fundamentals. For this reason, most capabilities of Redlink are (and for a while will be) restricted to running vanilla-compatible Doom maps as flawlessly as possible while preserving compatibility with established formats, community standards and best practices.

The ambitions are high and the possibilities are endless; more is going to be announced in time, as the project goes on.

## Crates

Redlink consists of the following crates:

`redlink-app`: the entry point. It handles the interfacing features of the game: progression, the HUD, timing, and much more.

`redlink-engine`: the Doom engine, essentially. Handles weapons, monster roster and AI, items, decorations, the automap, linedef actions, IWAD profiles, and so on.

`redlink-render`: display of maps from WAD data, palette handling, effects, everything around visuals.

`redlink-scene`: an intermediary between `engine` and `render`. Mostly handles map meshes and decoded textures and flats.

`redlink-resources`: asset parsing and loading. Supports only WAD files so far; uses Rust crate `crustywad`.

`redlink-ui`: building and handling menus, buttons, texts, everything like that.

`redlink-definitions`: IWAD-specific texts and behaviour are defined here.

`redlink-input`: keyboard, mouse, and future controller handling.

`redlink-audio`: playing sound effects and music.

`redlink-devtools`: under-the-hood behaviour with `redlink dev`.

`redlink-samples`: some example code for using Redlink in other Rust crates.

Redlink was created with modularity in mind; many of these crates can work as standalone modules for programming.

## About this documentation

Redlink is developed with the use of AI tools. These tools have generated substantial documentation and instructions to rely on in agentic workflows. Maintainer and contributor time is precious and nobody can be expected to chew through such content.

This documentation is made for this reason, and with that in mind.
