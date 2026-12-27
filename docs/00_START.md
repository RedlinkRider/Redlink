# AGENTS: START HERE

Redlink strives for architectural clarity and excellent engineering practices. Here listed are principles fundamental for that ambition.

All implementation work must also follow the concrete coding, testing, verification, dependency, and documentation requirements in [Engineering standards](engineering-standards.md).

Follow the [glossary](glossary.md) for Doom and source-port terms, compatibility concepts and important shared
architecture. Ordinary programming terms and local implementation details need no entry.

The [Rust crate architecture guide](architecture/crates.md) describes the workspace dependency graph and traces how the crates work together at runtime.

Subsystem work must also follow the relevant architecture documents:

* [Command-line architecture](architecture/command-line.md) for launch options, legacy Doom argument compatibility and application boundaries.
* [Platform and rendering architecture](architecture/platform-rendering.md) for windows, input, GPU access and presentation ownership.
* [Presentation UI architecture](architecture/presentation-ui.md) for WAD-backed screen UI, presentation snapshots and UI action boundaries.
* [Audio architecture](architecture/audio.md) for decoded effects, playback and stereo mixing.
* [Resource and WAD architecture](architecture/resources.md) for WAD/PK3 loading, lump lookup, content decoding and resource ownership.
* [IWAD identification](architecture/iwad-identification.md) for how the base game edition is recognized.
  Follow [source and asset provenance](engineering-standards.md#source-and-asset-provenance): resolve IWAD content as data and do not embed it in Redlink.
* [Game identity, map encoding, and action rules](architecture/game-content.md) for the separation between IWAD profiles, game editions, per-map encodings, action dialects and compatibility levels.
  Use its [compatibility-note vocabulary](architecture/game-content.md#compatibility-note-vocabulary)
  when describing vanilla, limit-removing, Boom, MBF, MBF21 or ID24 support.
* [Player movement and runtime-level architecture](architecture/player-movement.md) for player simulation on the 35 Hz tic, collision and gameplay map ownership.
* [Verification methodology](verification.md) for which check proves which claim, and how to run and report it.
* [Player feel audit](vanilla-feel-audit.md) for how player movement, view and weapon behaviour compare with the original source.
* [Classic scene rendering](architecture/classic-rendering.md) for sector lighting, the sky, masked middle textures, texture animation and switch textures: the classic software-renderer behaviors reproduced on the GPU.
* [Line and sector specials](architecture/line-specials.md) for special translation, compatibility profiles, activation, teleports, exits, keys and sector light.
* [Sector movers](architecture/sector-movers.md) for doors, floors, ceilings, lifts and elevators, the world tic and GPU plane heights.
* [Level exits, intermission and finale](architecture/level-progression.md) for what happens between levels and at the end of a game.
* [Visibility and culling](architecture/visibility.md) for which map geometry a frame submits: requirements, measurements and decisions.
* [Actor architecture](architecture/actors.md) for actor definitions, their states and action functions, and implemented actor behavior.
* [Developer tools](developer-tools/README.md) for the `redlink dev` tools, the `--dev-*` switches and
  their rules; its documents wrap at 100 columns.
* [Automap architecture](architecture/automap.md) for automap state, line classification, the map view and GPU-assisted line mapping.
* [Saved games](architecture/saved-games.md) for what a save holds, its format, and quicksave and quickload.
* [Resource throttling](resource-throttling.md) for the local Linux launch helper and its CPU and memory limits.
* [Compatibility status](compatibility/status.md) for the evidence required to describe
  IWAD, map, gameplay, renderer, and mod-support behavior accurately.
* [Research findings](research.md) for revision-specific investigations and measurements.
* [Rust library API guidelines](rust-api-guidelines.md) for public interfaces in definitions, resources, engine, render and scene.
* [Working TODO](TODO.md) for the mutable development queue.
* [Versioning](versioning/README.md) for the version history register,
  changelog and milestone policy.

## Long-term vision

Redlink aims to play classic Doom faithfully and support extensive modding, up to running
*Brutal Doom* and the original *Total Chaos* Doom II mod. Follow the
[compatibility plan](compatibility/status.md#long-term-target) and track each
[mod](compatibility/wad-checklist.md#gzdoom--udmf) against a specific release.

* **Consistent performance.** Keep frame times steady on modest hardware and demanding maps.
  Publish reproducible benchmarks that show slow frames as well as typical ones.
* **Ease of use.** Make it easy to load, configure and play community content. When something
  goes wrong, help the player identify the file, load order or missing feature involved.
* **Accessible tools and reusable libraries.** Let mappers inspect and test their work without
  learning Rust. Let developers use the same simulation and rendering code in other applications.
  Judge reuse by what a caller can do, such as previewing a map inside an editor.

## Core principles

* **Rust first.** Build a Rust-native engine rather than engineering practices known from C++ expressed in Rust syntax.
* Prioritize extensibility, maintainability, correctness, performance and long-term architectural coherence.
* While maintainer time is constrained, prioritize gameplay and development capabilities over customization. Customization remains welcome, but it has lower priority and must not delay core work.
* Preserve Doom's identity and relevant gameplay behavior without unnecessarily inheriting historical technical limitations. Original software renderer compatibility is not a requirement.
* Design with advanced rendering, extended map geometry, moddability and scripting in mind. That said, do not sacrifice future extensibility merely to simplify an initial implementation.
* Avoid artificial restrictions on modern hardware utilization.
* **Performance is a primary goal.** Redlink aims to be a very performant source port. GPU optimizations are strongly warranted: move work to the GPU wherever it measurably reduces CPU cost or frame time, without letting the renderer own gameplay state. See [Performance](engineering-standards.md#performance).
* Avoid premature abstractions and unnecessary complexity. Optimization is not speculative when it follows a measurement or a known workload; it is speculative when it complicates code without either.

## Dependencies

Redlink should take advantage of established Rust libraries, popular and maintained crates are welcome where they provide meaningful technical benefits. There is no requirement to minimize dependencies at the expense of implementation quality.

However, Redlink should remain an independently architected engine. Do not adopt general-purpose game engines or comprehensive game frameworks.

## Development workflow

### Change management

When making significant technical decisions:

* Consider multiple viable approaches.
* Evaluate immediate and long-term consequences.
* Identify architectural assumptions and limitations.
* Consider implications for advanced engine features.
* Recommend an approach with clear technical justification.
* Document consequential decisions.

Distinguish established requirements from proposals and experimental designs.

Do not treat an unapproved proposal as an immutable project requirement.

Do not introduce major irreversible architectural commitments without discussing their implications.

Small, reversible implementation decisions may be made autonomously.

## Compatibility

Redlink should be designed with the long-term possibility of supporting advanced Doom engine functionality.

Classic Doom gameplay and content compatibility is not optional.

The following is an excerpt of potential features required in the future for feature parity with other source ports:
* PK3 resources.
* UDMF.
* Data-driven actor definitions.
* Advanced sector geometry.
* Slopes, 3D floors, portals and polyobjects.
* Modern hardware-accelerated rendering.
* Dynamic lighting.
* Extensible scripting and modding interfaces.
* Advanced gameplay customization.
* Multiple game definitions.

These capabilities may appear in the working TODO when they become relevant.
Their presence there records direction, not an approved design or implementation
order.

Compatibility is a claim about a defined input, behavior, and evidence; it is
not established by a successful launch alone. Record implemented, partial,
unsupported, untested, and blocked behavior according to
[Compatibility status](compatibility/status.md). Do not describe a planned or
untested capability as compatible.

## Ownership

Preserve the coherence of Redlink as a single evolving engine.

Respect existing project decisions while remaining willing to revisit them when justified.

Follow [Resolving ambiguity](../AGENTS.md#resolving-ambiguity) when a choice remains open. Ask the owner about
consequential design decisions, externally observable behavior and choices that would be expensive to reverse.

The objective is not merely to produce code, but to collaboratively build a technically sound, extensible and sustainable Doom engine.
