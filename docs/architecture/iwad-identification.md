# IWAD identification

Redlink decides which edition a base IWAD is before any add-on is mounted. The result is an `IwadProfile`
(`crates/definitions/src/lib.rs`), which chooses the map naming scheme, the map titles, the episode menu pictures and
the weapons and things the edition lacks. Each edition's rules live in its own adapter module in
[`crates/resources/src/iwad/`](../../crates/resources/src/iwad/).

## Order of evidence

Every adapter declares the same three kinds of evidence. The detector tries them in this order. A step that matches
exactly one adapter decides; a step that matches none falls through to the next; a step that matches several is reported
as ambiguous.

1. **Checksum.** The MD5 of the whole file, compared with the adapter's known releases. Add-on WADs are hashed too, for
   [saved games](saved-games.md), but only files whose header says `IWAD` are identified.
2. **File name.** The name the original executable looks for (`D_IdentifyVersion`), compared case-insensitively.
3. **Contents.** Maps and lumps the edition must have and must not have.

So a known release is recognized whatever its name; an unknown build is taken by its name, as in the original, even when
the name belongs to another edition; and a renamed unknown build is recognized by its contents. Running with `--verbose
--verbose` logs the step that matched.

## Editions

| Profile | File name | Known checksums | Contents rule |
| --- | --- | --- | --- |
| `doom-shareware` | `doom1.wad` | 9 | E1M1–E1M9; no E2M1, E3M1, E4M1 or MAP01 |
| `ultimate-doom` | none | 4 | E1M1, E2M1, E3M1 and E4M1; no MAP01 |
| `doom-ii` | `doom2.wad` | 9 | MAP01, MAP15 and MAP30; no E1M1, `REDTNT2` or `CAMO1` |
| `tnt` | `tnt.wad` | 2 | as Doom II, plus the `REDTNT2` patch |
| `plutonia` | `plutonia.wad` | 2 | as Doom II, plus the `CAMO1` patch |
| `freedoom-phase-1` | `freedoom1.wad` | 0 | the `FREEDOOM` lump, E1M1–E3M1; no MAP01 |
| `freedoom-phase-2` | `freedoom2.wad` | 0 | the `FREEDOOM` lump and MAP01; no E1M1 |

All but Freedoom also need `PLAYPAL` and `COLORMAP`; neither Doom edition may contain `FREEDOOM` or `FREEDM`.

- **`doom.wad`** names both registered Doom and The Ultimate Doom, so it is not matched by name. Registered Doom has no
  profile yet, and its checksums are not listed.
- **Freedoom** changes with every release, so it is matched by name and contents only.
- **Checksums** were cross-checked against Helion's table; the Doom 1.9 shareware entry was also verified against a
  local copy (see `docs/third-party-notices.md`).

## Open question

How games that share a base (Doom and Freedoom Phase 1; Doom II, Freedoom Phase 2, TNT and Plutonia) split their
behaviour is parked in `docs/TODO.md`.
