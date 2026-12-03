# Linedef and sector action reference

This document is Redlink's long-term reference manual for linedef and sector
actions. Over time, it will cover the full corpus of action variants in the
supported numbering schemes and compatibility generations. Its descriptions
must match the factual behavior of those actions, including trigger conditions,
parameters, and compatibility differences. Each entry should distinguish
documented behavior from Redlink's implementation status and known deviations.
The manual is an independent account, not a reproduction of another site's
action table.

## Reference sources and provenance

Use the released [id Software Doom source](https://github.com/id-Software/DOOM/tree/a77dfb96cb91780ca334d0d4cfd86957558007e0/linuxdoom-1.10)
as the primary behavior reference for classic Doom specials. The local sibling
checkout is at commit `a77dfb96cb91780ca334d0d4cfd86957558007e0`. The dispatch
logic is mainly in `p_spec.c`; door, floor, ceiling, and lighting behavior is
implemented in their corresponding `p_*` modules. The source is licensed under
GPL-2.0-or-later.

Use [PrBoom+](https://github.com/coelckers/prboom-plus) to check Boom
generalized specials and compatibility behavior. Its generalized-special
decoding is in `p_genlin.c` and `p_spec.h`. Check each file's license notice
before considering code reuse.

Use the [MBF21 developer specification](https://github.com/dsda-org/mbf21/blob/master/docs/developer_spec.md)
to establish the intended MBF21 additions, then cross-check behavior against
an implementation. Record additional specifications and source revisions here
as the corpus grows.

Translate verified behavior into Redlink's own action model and prose. Keep
source links with each entry and distinguish specified behavior, observed
implementation behavior, and Redlink's implementation status where they differ.

## Redlink implementation index

The translators are the source of truth for mapping raw action numbers or
bit-fields into typed semantics. Runtime lines and sectors store the
translated values, and gameplay systems consume those values.

| Scope | Decoder catalog | Semantic result | Current boundary |
|---|---|---|---|
| Classic Doom linedef specials | [`doom.rs`](../crates/engine/src/specials/doom.rs) | Trigger plus `Door`, `Recognized(ActionFamily)`, or `Unknown` | Classic numbers 1–141 are tabulated, except unused 78 and 85. Doors are modeled in detail. Other defined actions are recognized by family and do not yet execute. |
| Boom generalized linedef specials | [`boom.rs`](../crates/engine/src/specials/boom.rs) | Trigger and decoded door parameters, or recognized action family | Generalized bit-fields are decoded. Doors are modeled in detail. Other families do not yet execute. Numbered Boom and MBF additions are not tabulated. |
| Classic Doom sector types | [`doom.rs`](../crates/engine/src/specials/doom.rs) | Light, damage, secret, timed door, or unrecognized marker | Types 1–17 are decoded, with unused values remaining unrecognized. Listed lighting effects run; timed-door scheduling, damage and secrets are data only. |
| Boom generalized sector types | [`boom.rs`](../crates/engine/src/specials/boom.rs) | Decoded light, damage, secret, friction, and pusher flags | Generalized fields are decoded. Damage, friction, and pushers do not yet have runtime behavior. |

`specials/mod.rs` selects a catalog using map format and compatibility
profile. The public helpers are `decode_line_special` and
`decode_sector_special`. The typed definitions are in
[`action.rs`](../crates/engine/src/specials/action.rs), and level construction stores
the result on each `RuntimeLine` or `RuntimeSector` in
[`runtime.rs`](../crates/engine/src/level/runtime.rs).

## Verification

Translation tests in
[`decode.rs`](../crates/engine/src/specials/tests/decode.rs) checks
classic number coverage, generation availability, triggers, monster
permissions, door parameters, sector effects, and generalized decoding. The
sector-mover architecture document records implemented behavior, measured
map results, and exclusions. Update those records when support changes.
