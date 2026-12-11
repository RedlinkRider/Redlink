# Developer tools

Tools for developing Redlink rather than for playing it: reports, measurements and the view
snapshot. They live in the [`redlink-devtools`](../../crates/devtools/src/lib.rs) crate, and the
`redlink` app reaches them only through its optional, default-on `devtools` feature. A build with
`--no-default-features` holds none of them.

* [Tools](tools.md): the `redlink dev` subcommands (`iwad`, `gpu`, `map-geometry`, `actor-sim`,
  `frame-stats` and `snapshot`).
* [Switches](switches.md): the `--dev-*` game switches, which change how the game runs.

## Rules

* This folder holds every specification and document about the developer tools, and the planned
  `redlink-samples` crate
  ([offscreen view](../../crates/samples/examples/offscreen_view.rs)). Put new ones here, not in
  `architecture/`.
* Lines in this folder wrap at 100 columns.
* Game options (`-iwad`, `-file`, `-warp` and the other classic player options) live in the
  `redlink` app, not here; see [Command-line architecture](../architecture/command-line.md).
* The crates may not depend on the app, winit, `redlink-input` or `redlink-ui`; see
  [Crate modularity](../architecture/crates.md#crate-modularity).
* Use the Redlink terms of the [glossary](../glossary.md#redlink-terms), apart from the classic
  and source-port terms.
