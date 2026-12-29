# How mod features could share the engine

Proposal for evaluation as new callers appear. The [long-term target](../compatibility/status.md#long-term-target)
still sets the order. No crate split or public API is decided here.

## What exists today

Full means the stated responsibility is covered within the named scope. Mostly means the main path exists
with the listed gaps. These ratings describe architecture. See [compatibility status](../compatibility/status.md)
for evidence about playable content.

| Foundation | Assessment and remaining work |
|---|---|
| Stable actor identity | Full within one live level. [Actor IDs](../../crates/engine/src/level/runtime/actor/mod.rs) distinguish reused slots by generation. Script references would also need to track the owning level. |
| Extensible definitions | Partial. [Built-in actors](../architecture/actors.md) separate properties and numbered states from behavior. Classes, labels and actions are Rust enums. DeHackEd patches can change them and add things and states by number. Mods cannot register new behavior. |
| Engine-owned mutations | Mostly in place for runtime actors. The level owns insertion, removal and spatial links. Spawn paths still differ in initialization and there is no script interface. |
| Explicit compatibility rules | Mostly in place, for classic, Boom, MBF and MBF21 rules. [Game content](../architecture/game-content.md) separates encoding, dialect and compatibility level. MBF and MBF21 have rules of their own. |
| Serializable simulation | Mostly in place for classic play. [Saved games](../architecture/saved-games.md) preserve actor IDs, movers and random state and rebuild spatial links. Some settings come from the session. Script objects and suspended execution have no representation yet. |

Boom, MBF and MBF21, with DeHackEd patches, have [partial coverage](../compatibility/status.md#boom-and-mbf-features).
Treat [UMAPINFO and ID24](boom-to-id24.md) as planned work. UDMF, ACS, DECORATE and ZScript are future integrations.
DECORATE-style state lines in Rust do not establish support for reading DECORATE.

## Choose implementations where the differences enter

A UDMF map could invoke ACS and contain actors defined by both DECORATE and ZScript. No single choice
of mod format describes that combination. Keep these decisions independent.

* Select a map decoder per map in resources. Adapt records to shared map data while retaining the namespace,
  arguments and extra properties the engine needs. Interpret actions using the map's dialect.
* Apply numbered patches preserving shared frame references. Resolve named classes, inheritance and labels
  as definitions load. Keep load order and replacement rules explicit. Resolve actions to built-in operations
  or script functions before play where possible.
* Select gameplay rules when building the level. Use data for simple variations. Where algorithms differ,
  select a function or small strategy for that operation. Keep decisions about live state inside the operation.
  Avoid repeating format and profile checks across callers.
* Let each script runtime adapt arguments, references and results to shared engine operations. Allow both
  runtimes in one world. Keep scheduling and the order of effects under engine control.

For a fixed set of representations, a local exhaustive Rust match may suffice. Use a trait when independent
implementations need the same contract. Avoid a global backend that forces unrelated features to change
together. Measure dispatch costs on frequent paths.

## Evaluate spawning first

Today, `RuntimeLevel::spawn_actor` checks bounds and looks up the sector. Other paths supply map identity,
angle or grounding separately. Several converge on `self.actors.spawn`. That shares storage, but spawning
a monster by class also requires its gameplay initialization.

Compare a built-in action and a script spawning the same class. Let adapters resolve caller-specific inputs
such as a class name or map thing number. Share class defaults, insertion, spatial linking and initial state
setup wherever semantics agree. Keep map skill filtering and missile launch checks with the callers that
need them. Return the actor ID or failure immediately where required.

Compare initial state, position, links, random draws and first tic of activity. Include a callback that removes
the actor or spawns another one. Resolve the ID again after callbacks. Deferring every spawn until the end of
the tic could change what the caller observes. Apply the same reasoning to damage, movement and removal.

## Crate boundaries to evaluate

Keep the [engine together](../architecture/crates.md) for now. ZScript will live outside this workspace, in
*Bloodstone*, a crate with its own repository; see the [ZScript entry](../TODO.md#parking-lot).
Prefer a separate ACS crate here once it has a loader and execution logic that can run against a small test host.

Each runtime could define the host operations its language needs. The engine would depend on the runtimes
and implement their interfaces using short-lived access to the world. For ZScript, Redlink registers its
engine functions by name, so adding one needs no change in Bloodstone. Neither runtime would depend on
the engine or on the other runtime. Check nested calls and borrowing before committing to that design.

| Proposed crate allocation | Responsibility |
|---|---|
| `redlink-acs` (new) | Load and execute ACS bytecode. |
| `bloodstone` (new, separate repository) | Parse, type-check, compile and execute ZScript. |
| `redlink-engine` | Own gameplay operations and implement the scripting interfaces. |
| `redlink-definitions` | Represent shared gameplay definitions and state transitions. |
| `redlink-resources` | Resolve resources and decode content, including UDMF maps. |

Start UDMF, DECORATE and DeHackEd readers as modules in the responsible crates. Consider extraction for
an independent caller or a dependency worth isolating. Keep Boom, MBF and ID24 behavior with the operations
they affect. Revisit a shared scripting interface once both runtimes demonstrate common requirements.

## Questions for future work

1. Can an actor reference survive save and restore while rejecting slot reuse and level changes?
2. Can mod-defined classes share a patched state and override a label without adding Rust enum variants?
3. Can native and scripted calls share spawning while preserving immediate results and callback order?
4. Can one operation change with the compatibility profile without changing callers or the map decoder?
5. Can a save resume a suspended script with the same references, execution order and random draws?
