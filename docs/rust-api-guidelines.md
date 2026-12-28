# Rust library API guidelines

The intended callers are developers using Redlink without its app. Review the reachable
Rust interfaces of `redlink-definitions`, `redlink-resources`, `redlink-engine`,
`redlink-render` and `redlink-scene`. Include re-exports, public fields, variants,
trait implementations and feature- or target-specific paths. The app, input, UI,
developer tools, samples and xtask are outside this policy. Keep using
[the two independent consumers](architecture/crates.md#crate-modularity) to test it.

The [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) give ecosystem
advice. The C- labels are Rust checklist identifiers. They map the [upstream checklist](https://rust-lang.github.io/api-guidelines/checklist.html)
to review decisions for Redlink. Start with a caller task. Can a developer find the
operation, supply valid inputs, understand its cost and recover from failure using
only the public documentation?

## Scope of review

Apply every relevant rule below to new and changed public contracts. Review existing
interfaces as callers encounter them. Record the caller need and technical reason
for each exception. A guideline never authorizes weakening workspace safety,
dependency, performance or compatibility rules.

* Identify the public import path and affected callers before changing an interface.
  Check construction, exhaustive matches, trait bounds, lifetimes, feature defaults
  and observable behavior as well as signatures. Treat public re-exports as part
  of the interface. Use the narrowest visibility that serves actual callers.
* Prefer an additive migration when callers still need the old path. Before a
  breaking change, document the affected uses, replacement and migration order.
  Keep mechanical renames separate. This policy makes no publication or stability
  promise for the workspace.
* Keep the [glossary](glossary.md) authoritative for terminology. Update affected
  examples and documentation in the same commit, and record significant public
  changes under Unreleased per the [changelog policy](versioning/changelog-policy.md)
  (C-RELNOTES).

## Review by caller task

### Find and call an operation

* Follow Rust casing, including acronyms (`LumpName`, `MountId`), and consistent
  word order. Name features for the capability. Omit routine `get_` prefixes,
  reserving `get` for lookups. Keep the glossary term when adapting case.
  (C-CASE, C-WORD-ORDER, C-FEATURE, C-GETTER)
* Put operations on their natural receiver and constructors on the resulting type.
  Put ad hoc conversions on the more specific type. Use `as_` for cheap views,
  `to_` for potentially costly conversions by borrow and `into_` for consumption.
  Prefer standard traits such as `From`, `TryFrom`, `AsRef` and `AsMut` where the
  contract fits. (C-METHOD, C-CTOR, C-CONV, C-CONV-SPECIFIC, C-CONV-TRAITS)
* For collections support the meaningful borrowed, mutable and consuming modes
  through `iter`, `iter_mut`, `IntoIterator` and matching iterator names. Support
  `FromIterator` and `Extend` where collection preserves invariants.
  (C-ITER, C-ITER-TY, C-COLLECT)
* Keep operators conventional. Reserve dereferencing for smart pointers and avoid
  inherent methods that shadow the target. For exported macros, match the syntax
  of the expansion, accept general type fragments and test item positions,
  attributes and visibility where relevant. (C-OVERLOAD, C-DEREF, C-SMART-PTR,
  C-EVOCATIVE, C-MACRO-TY, C-ANYWHERE, C-MACRO-ATTR, C-MACRO-VIS)

### Supply valid data and control costs

* Distinguish interchangeable-looking IDs and units with newtypes. Prefer named
  modes for ambiguous booleans or optional arguments, bitflags for independent
  switches and builders for complex optional construction. Validate at entry and
  preserve decoded map fields. (C-NEWTYPE, C-CUSTOM-TYPE, C-BITFLAG, C-BUILDER,
  C-VALIDATE)
* Keep invariant-bearing fields private. Expose a plain record field only when
  callers may construct and change it freely and its representation can remain
  public. Hide implementation types behind wrappers, constrain generics only
  where needed and seal traits when only Redlink may implement them.
  (C-STRUCT-PRIVATE, C-NEWTYPE-HIDE, C-STRUCT-BOUNDS, C-SEALED)
* Borrow data the caller retains. Return values directly by default. For reusable
  buffers describe allocation, append or overwrite behavior and contents on
  failure. For example, review [take_visible_surfaces](../crates/render/src/lib.rs)
  against frame allocation measurements and check what happens to the buffer
  when no result is ready. Make useful intermediate results accessible when
  recomputing them is costly. (C-CALLER-CONTROL, C-NO-OUT, C-INTERMEDIATE)
* Choose the narrowest useful parameter contract. Take generic readers and writers
  by value so callers can also pass mutable references. Keep traits dyn-compatible
  when callers need heterogeneous implementations. (C-GENERIC, C-RW-VALUE, C-OBJECT)

### Integrate, diagnose and recover

* Review clone, copy, equality, ordering, hashing, default and display semantics
  for each type. Preserve `Send` and `Sync` where possible and test promised bounds.
  Offer radix formatting for binary numeric types. Consider Serde for a concrete
  interchange need subject to dependency review. Deriving it can commit a private
  representation to a file format. (C-COMMON-TRAITS, C-SEND-SYNC, C-NUM-FMT, C-SERDE)
* Give public types useful `Debug` output. Summarize large buffers and omit secrets.
  Provide actionable errors implementing `Display` and `std::error::Error`, preserve
  relevant sources and prefer `Send + Sync + 'static` errors. Let callers use `?`
  and distinguish recoverable cases without parsing text. (C-DEBUG, C-DEBUG-NONEMPTY,
  C-GOOD-ERR)
* Keep `Drop` infallible. Offer an explicit operation for reporting finalization
  errors or controlling blocking cleanup. (C-DTOR-FAIL, C-DTOR-BLOCK)

### Learn from rustdoc

* Start each crate with its role and a minimal workflow. Give each public operation
  a tested example or link to a shared example exercising it. Link related types,
  modules and traits to that workflow. Show a useful result and propagate errors
  with `?`. Use `no_run` when execution needs external assets or a GPU and exercise
  behavior separately. (C-CRATE-DOC, C-EXAMPLE, C-QUESTION-MARK, C-LINK)
* Explain obligations, units, state changes and invalidation. Describe failure
  conditions under Errors and applicable panic conditions under Panics, including
  on trait methods. Unsafe APIs remain forbidden. Keep internal helpers private.
  Hiding an item in rustdoc leaves it callable. (C-FAILURE, C-HIDDEN)
* Before publication, review descriptions, authorship, license, repository,
  documentation, homepage and discovery metadata for relevance. Before promising
  stability, inspect dependencies exposed through signatures and bounds for
  stability. Keep Redlink's GPL-3.0-or-later license and existing dependency
  policy. Decline the upstream permissive-license preference. (C-METADATA,
  C-STABLE, C-PERMISSIVE)

## Verify the public interface

The roots of the five crates and of `redlink-audio` deny missing documentation,
missing `Debug` implementations and broken or private rustdoc links. `cargo xtask check` builds the five public
manuals for the host and runs the workspace doctests. A passing build cannot
establish that a contract is accurate or that examples cover every operation.
Review those questions explicitly, including target-specific paths.

1. Trace the public path from the crate root and exercise it from an independent
   caller. Record which caller depends on the change. Check failure and recovery
   with malformed or absent input where applicable.
2. Build the public docs and read the changed pages as a caller. Check navigation,
   links, re-exports, examples and the default feature set. Inspect any affected
   conditional exports on the relevant supported target.
3. Run the package doctests and the relevant consumer or regression test. Compare
   diagnostic locations before and after the change. A lower total can hide a
   new warning elsewhere. Finish with `cargo xtask check`.
4. Record the evidence in the handover. Explain how existing callers migrate,
   which invalid inputs are rejected and what the compiler cannot check.
   Keep the [verification methodology](verification.md) for behavioral claims.

For example, check the resource library and a map reader with a local IWAD.

```sh
cargo doc --locked --no-deps -p redlink-resources
cargo test --locked --doc -p redlink-resources
cargo run --locked -p redlink-samples --example read_map -- DOOM1.WAD E1M1
```

The renderer's interface differs in the browser. Build its documentation there
too, since links to native operations break:

```sh
cargo doc --locked --no-deps -p redlink-render --target wasm32-unknown-unknown
```

### Caller workflows

* **Definitions.** Trace [map records](../crates/definitions/src/map/mod.rs) from
  decode to level construction. Keep every parsed field. A decoded record can
  expose freely editable data, while [LumpName](../crates/definitions/src/lump_name.rs)
  must protect its normalized representation. Exercise both normalization and
  rejection. Keep the crate independent of the resource parser.
* **Resources.** Follow [read_map](../crates/samples/examples/read_map.rs) through
  mounting, lookup and decoding. Test a valid but absent marker separately from
  malformed data. Check override order, IDs retained across later mounts and the
  lifetime of borrowed bytes. Avoid exposing parser types.
* **Engine.** Trace [level startup](../crates/samples/examples/offscreen_view.rs)
  through player spawning into [World](../crates/engine/src/world/mod.rs).
  Test one tic with `tick` and elapsed seconds with `advance`. Check pending use,
  pause and the remainder between frames. Keep simulation ownership in the engine.
* **Render.** Trace scene upload and camera setup through an offscreen frame.
  Exercise invalid dimensions and palette sizes before GPU updates. For
  [visibility](../crates/render/src/visibility.rs), distinguish a completed empty
  result from a pending readback. Verify that polling preserves the caller's
  last result on failure and that repeated reads reuse capacity.
* **Scene.** Exercise [mesh construction and artwork decoding](../crates/scene/src/prepare.rs)
  independently so a geometry report can run without decoding textures. Check
  missing artwork and its error source. Trace [sprite upload and synchronization](../crates/scene/src/sprites/mod.rs)
  separately so placement changes do not require new image uploads.

## Public API audit

The review covers the five library crates. Every public operation has an example
or links to one that calls it, and every one that can fail names its errors. Give
a new operation the same, and prefer extending a shared example to writing
another. Engine examples play in the small room of
`crates/engine/tests/support/room.rs`.

These are intentional exceptions:

* Examples that need a WAD, a window or a graphics adapter are compiled but not
  run by the tests.
* `Renderer::new_web` exists only in browser builds, which run no doctests. See
  [the app](../crates/app/src/web/graphics.rs), which also tries the second backend.

| Library | Contracts reviewed | Remaining review |
| --- | --- | --- |
| Definitions | Lump naming and comparison, fallible string conversion, map record ordering, game metadata, actor sounds and state lookup, boss effects and menu text. Every operation has an example or links to one. | None. |
| Resources | Mount precedence, store-local IDs, borrowed bytes, map projections, catalog ranges, picture and palette decoding, and the typed errors of each decoder. Every operation has an example or links to one. | None. |
| Engine | World tic ownership, stationary-player diagnostics, collision results, actor ID validity, level and player construction errors, and runtime records, which callers read freely but change only through level, world and player operations. Every operation has an example or links to one. | None. |
| Render | Camera coordinates, scene replacement, palette writes, native and browser initialization, what each upload rejects and leaves in place, surface readback and screen wipes. Every operation has an example or links to one. | None. |
| Scene | Separate mesh and artwork preparation, camera transport, best-effort sprite decoding, upload order, missing artwork and rejected sprites. Every operation has an example or links to one. | None. |

Keep representation deliberately public for decoded map records and renderer
upload structures. They carry editable data across crate boundaries. The
consuming operation owns validation. Keep resource and actor IDs opaque and
document the store or level that issued them. Renderer visibility polling and
plane-height interpolation accept caller-owned buffers so repeated frame work can
reuse their allocation. These are intentional exceptions to returning owned
output.

The renderer still exposes GPU dependency types at its presentation boundary,
including native surface input and backend error sources. Treat those types as
part of its Rust interface during dependency upgrades. Resource mount failures
expose standard error sources. The WAD parser type is no longer a named member
of the resource API. The five libraries have no exported macros or public traits
that downstream callers can implement, so macro syntax and trait
sealing have no current review items. Apply Serde and publication guidance when
a concrete serialization or distribution interface is designed.
