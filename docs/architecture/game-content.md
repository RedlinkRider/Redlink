# Game identity, map encoding, and action rules

This document defines the terms Redlink uses for game content. Keep these layers separate when adding IWADs, map
formats, or gameplay rules.

## The layers

| Layer | Scope | Example | Responsibility |
|---|---|---|---|
| IWAD profile | One mounted base archive | Doom shareware, Freedoom Phase 2 | Identify the base archive and provide edition metadata. |
| Game edition | Campaign or release | Doom, Doom II, TNT, Plutonia | Name the campaign and describe its map set and presentation. |
| Map encoding | One map | Doom binary, Hexen binary, UDMF, Doom 64 | Decode the map's records and retain its encoding metadata. |
| Action game family | One map's action numbering | Doom, Hexen, Strife | Select the family-specific line and sector action definitions. |
| Action dialect | One map's action language | Doom specials, Boom generalized specials, UDMF namespace | Interpret encoded action values and arguments. |
| Compatibility level | One map's behavior rules | Doom 1.9, Boom, MBF21 | Select behavior changes within the action dialect. |

An IWAD profile is not a map encoding. A game edition is not a map encoding. Map encoding is not enough to determine
what every action means. The action game family, dialect, and compatibility level provide that context.

## Keeping feature sets apart

Doom, Boom, MBF, MBF21 and ID24 each add to the one before, and sometimes change how older things work. Four rules keep one
from leaking into another:

1. **Content has an origin.** Every flag, action function, state, thing, sprite and sound belongs to the
   [`CompatibilityStandard`](../../crates/definitions/src/compat.rs) that introduced it. The table of flags and
   `ActionFunction::introduced_by` do not compile without it, and `GameDefinitions::builtin_for` cuts the numbered tables
   where a standard ends. The [patch reader](../../crates/resources/src/dehacked/apply.rs) lists the properties that
   MBF21 added to patches, and [`standard.rs`](../../crates/resources/src/dehacked/standard.rs) those of ID24.
2. **One gate lets content in.** `ResourceStore::definitions_for` applies the patches for the level that the map's WAD
   names in `COMPLVL` or `GAMECONF`. What is newer is left out and logged with its line, so the engine never sees it and
   needs no check of its own. A WAD that names no level gets everything up to MBF21, because many use MBF's additions
   without saying so. What ID24 adds has to be asked for: by `GAMECONF`, or by a patch that says `Doom version = 2024`
   or has a number or property that only ID24 has (`Patch::standard`). Then the whole launch has it.
3. **Rules are asked for by name.** Where a level changes how older content works, the engine asks
   `CompatibilityProfile` a question such as `dead_players_exit`. It cannot compare levels itself: the profile keeps its
   level private.
4. **New behavior has a module of its own**, which shared code enters at one place, only for actors that have the new
   content. The path of all others stays as it was.

Rules 1 and 2 are tested: a patch for an older level that uses an addition of MBF must give the same definitions as one
without it. They cannot stop a mistake in shared code; comparing play with the commit before
([`compare-play`](../verification.md)) looks for those.

Helion has no such gate. There, patches can use everything at any level.

## How they relate

The resource layer decodes a map according to its map encoding. The engine interprets its linedef and sector actions
using the action game family and dialect, with a compatibility level selecting the applicable behavior. This context
belongs to each map because a PWAD can supply a map independently of the base IWAD, and one mounted archive can contain
maps from different sources or formats.

The base IWAD profile identifies an archive. It can provide defaults for campaign selection or map interpretation when
those defaults are established. It does not override evidence carried by a map, such as its encoding or UDMF namespace.
A map-specific marker or future metadata can refine those defaults. When required parameters are unavailable or
conflicting, runtime conversion must return an error naming the map and the missing or ambiguous parameter. Do not
silently treat an unsupported action system as having no actions.

The campaign's map naming convention is descriptive metadata, not proof of record encoding. Doom II, TNT, Plutonia,
Ultimate Doom, Doom shareware, and Freedoom can use Doom binary maps. A `MAP01` campaign is not automatically a
different binary format from an `E1M1` campaign.

## Terminology in Redlink

* `IwadProfile` in `redlink-definitions` describes a recognized base archive. Each adapter lives in its own Rust module
  under `crates/resources/src/iwad/`. Adapters match the base WAD's map groups and identifying lumps. Detection is
  independent of filename, runs before PWADs are mounted, and logs successful, unknown, and ambiguous results at DEBUG
  level. Static edition metadata can also declare expected episode title pictures for menu construction. Normal startup
  requires one supported match. `redlink dev iwad` can inspect an unrecognized WAD.
* `GameEdition` means the campaign/release concept in architecture discussion. The current `IwadProfile` is the
  recognized edition record; it is not yet a general campaign definition and does not encode every edition's gameplay
  rules.
* `MapFormat` in `redlink-definitions` means map record encoding. It is detected per decoded map. `DecodedMap::namespace`
  retains a UDMF namespace when one exists.
* `GameFamily` and `CompatibilityProfile` in `redlink-definitions` describe the game action family and compatibility
  level used by existing action translation. `CompatibilityStandard` groups the historical vanilla release variants
  under Vanilla and keeps Boom, MBF, MBF21 and ID24 distinct. ID24 has the rules of MBF21 for now, with the things,
  states, sprites and sounds it adds. For add-on WADs, [`ResourceStore::compat_level`](../../crates/resources/src/compat_level.rs) checks the WAD's
  own `COMPLVL` and the `GAMECONF` lumps of the launch first. Without a recognized level, a patch that
  needs MBF21 or ID24 selects it, or else Boom-only line or sector specials select Boom. Otherwise Doom 1.9 applies. The engine applies
  decoded map evidence through `compatibility_for_map`, which adjusts the game family when the map identifies Strife.
* The action dialect is the combined interpretation selected from map encoding, action game family, UDMF namespace when
  present, and compatibility level. It is a design term, not yet a standalone Rust type.

## Current support and failure behavior

Runtime conversion currently implements Doom binary map encoding and Doom action game rules. Other map encodings and
non-Doom action families have no action parameters configured. `RuntimeLevel::from_map_data` returns a map-specific
error for those inputs. Resource decoding may still inspect or retain such map data, but the runtime must not open it as
a playable level.

The existing line and sector action translators keep raw values and decode known Doom and Boom definitions into
Redlink's typed semantic model. An action number not defined by the selected profile remains unknown; adding a map
encoding or action family requires its own field decoding and action rules. Do not attach Doom-only tag assumptions to
Hexen or UDMF fields.

## When adding support

1. Add or refine an IWAD adapter only for evidence that identifies a base archive or edition. Do not use the adapter as
   a substitute for map parsing.
2. Detect and retain each map's encoding and format-specific metadata in `redlink-resources`.
3. Define how that encoding and metadata select an action game family, namespace, and dialect. Leave unsupported
   parameters absent.
4. Make runtime conversion fail with a contextual error until all required parameters and decoders for that map are
   implemented.
5. Translate supported actions into the engine's semantic model. Keep action execution independent of the source
   numbering scheme.
6. Document evidence and limits in the [compatibility status](../compatibility/status.md) record. An IWAD identity match
   alone does not establish map or gameplay compatibility.

The [resource architecture](resources.md#map-encoding-and-action-rules) documents decoding and ownership. The [specials
architecture](line-specials.md#map-encoding-action-dialect-and-compatibility-profile) documents action interpretation
and execution.

## Compatibility-note vocabulary

Use the following labels in compatibility notes. Name the map/action feature set separately from map encoding, IWAD
identity, and engine capacity:

| Label | Meaning in Redlink documentation |
|---|---|
| **Vanilla-compatible** | Supports the stated original Doom behavior. Name the relevant game/version when it affects the claim, such as Doom 1.9, Ultimate Doom, or Final Doom. |
| **Limit-removing** | Supports vanilla-style behavior while lifting the classic engine limits required by the stated maps. Record any limits Redlink still has; this label does not promise literally unlimited maps. |
| **Boom-compatible** | Supports the Boom 2.02 feature set (commonly complevel 9). Do not use it as an umbrella term for MBF, MBF21, or later standards. |
| **MBF-compatible** | Supports the MBF feature set (commonly complevel 11 in PrBoom-lineage ports). |
| **MBF21-compatible** | Supports the MBF21 specification (commonly complevel 21 in supporting ports). |
| **ID24-compatible** | Supports the stated revision and features of the ID24 specification. Identify partial support rather than implying the complete specification. |

These labels describe different capabilities and can be combined when the evidence supports them, for example
**“Vanilla-compatible; limit-removing.”** Limit-removing describes engine capacity, not a new map encoding, action
dialect, or complevel. Redlink does not emulate vanilla map-size limits, so vanilla-compatible maps are always loaded
limit-removing. Boom, MBF, MBF21, and ID24 describe distinct feature sets; do not shorten them to a vague
**“Boom-compatible”** claim.

Complevel numbers are historical behavior and demo-compatibility identifiers used by particular ports, not a universal
registry of map standards. If a compatibility note includes one, name the port or lineage and use the exact number
supported there. In particular, do not infer ID24 support from MBF21 support or assign ID24 a complevel number by its
name.

Every label remains subject to the [compatibility evidence standard](../compatibility/status.md#evidence-standard): state
the tested inputs, behavior, limitations, and status. Planned support does not justify a compatibility claim.
