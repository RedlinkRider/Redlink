# Developer tools

Tools for developing Redlink rather than for playing it: reports, measurements and the view
snapshot. They live in the [`redlink-devtools`](../../crates/devtools/src/lib.rs) crate, and the
`redlink` app reaches them only through its optional, default-on `devtools` feature. A build with
`--no-default-features` holds none of them.

* [Tools](tools.md): the `redlink dev` subcommands (`iwad`, `gpu`, `map-geometry`, `specials`,
  `actor-sim`, `world-sim`, `frame-stats`, `snapshot` and `view-coverage`) and the `redlink-probe` program.
* [Switches](switches.md): the `--dev-*` game switches, which change how the game runs.

The workspace's own checks and line counts are `cargo xtask` commands, described in
[Required verification](../engineering-standards.md#required-verification).

## Rules

* This folder documents developer tools and the standalone library samples, such as
  [loading a map](../../crates/samples/examples/read_map.rs).
* Each sample teaches one task through public Redlink library APIs. Each example must work as documented
  and be easy to follow for someone who is new to Rust. Use descriptive names and explicit steps.
  Keep examples concise where that helps readability and preserves working behavior.
* Samples MUST contain only demonstration code. Put real features and reusable code in the crate
  that owns them. Samples may use Redlink library crates. No code, tests, tools, or workflows may
  depend on the samples crate or use sample output. Workspace checks may compile the examples to
  check that they still build.
* Lines in this folder wrap at 100 columns.
* Game options (`-iwad`, `-file`, `-warp` and the other classic player options) live in the
  `redlink` app, not here; see [Command-line architecture](../architecture/command-line.md).
* The crates may not depend on the app, winit, `redlink-input` or `redlink-ui`; see
  [Crate modularity](../architecture/crates.md#crate-modularity).
* Use the Redlink terms of the [glossary](../glossary.md#redlink-terms), apart from the classic
  and source-port terms.
