# Plan: Boom to ID24

A temporary working plan for the second and third step of the [long-term
target](../compatibility/status.md#long-term-target). It is not a status record or a release condition. Plan 1, Boom's
line and sector actions, is done; the [compatibility status](../compatibility/status.md#boom-and-mbf-features) says
what works and what differs.

**How long it lives.** Each commit of a plan ticks its own step here. When a plan is finished, remove its section; the
commit that finishes the last one deletes this file and its links. Before removing anything, move what must last into
the architecture documents, the [compatibility status](../compatibility/status.md) or the [TODO](../TODO.md).

**How to use it.** A step is about one commit, or the few it names. The [commit
size](../engineering-standards.md#commit-size) and [approval rules](../../AGENTS.md#commits) apply to each. Sizes are
rough estimates of production lines. Correct the later steps as the earlier ones teach something.

In Plan 3, most of UMAPINFO can start at any time, while `ID24HACKED` needs Plan 2.

## Plan 2: patchable actors and DeHackEd

Three parts of about ten commits each. The owner reviews after each part. Correct the later steps as the earlier ones
teach something.

**Today:** things, weapons, states and sounds are numbered tables. `DEHACKED` lumps and the files of `--deh` change them,
and the texts and cheats, as far as classic patches and Boom's extension go.

**Terms:** DeHackEd's "frame" is Redlink's *state*; see the [glossary](../glossary.md).

### Part A: numbered tables, with play unchanged

- [x] **1. The probe compares what states show and do**, not where the definitions keep them. Its commit is the base for
  comparing the rest of this part.
- [x] **2. Import the tables** of states, things, sprites and sounds into `redlink-definitions`, with their origin.
- [x] **3. Read them** into one set of definitions, and check today's definitions against them state by state. This
  corrected three states on MAP30 that nothing shows, so its commit is the base for the steps after it.
- [x] **4. Run actors and weapons by state number.** Saved games keep the class and the number, in a new format.
- [x] **5. Properties and sounds** from the table, in the ranges patches need.
- [x] **6. Decorations and pickups** from the table.
- [x] **7. Give the level its definitions**, and the sprite loader, the weapon sprites and the cast call.
- [x] **8. Remove the old definitions.** Done before step 6, as nothing read them any more.

### Part B: classic patches and BEX

- [x] **1. Read classic patches**, reporting problems with their line.
- [x] **2. Find and apply them:** `DEHACKED` lumps in load order, then the files of `--deh`. Things, frames and
  pointers.
- [x] **3. Patched things in play.** A decoration or pickup becomes an actor only when its definition acts, moves or can
  be shot, or when its states end: the original's dead lost soul vanishes after a few tics. Monsters
  drop things by number, whatever editor number a patch gives those.
- [x] **4. Weapons, ammunition and `Misc`**, with the places frames give weapons.
- [x] **5. Texts from a value that patches can change**, with play unchanged.
- [x] **6. `Text`, `Sound`, `Sprite` and `Cheat`**, including Freedoom's own strings.
- [x] **7. BEX:** named flags, action functions and strings, par times and included files.
- [x] **8. BEX names** of sprites, sounds and music. New numbers wait for Part C's additional slots.

### Part C: MBF, MBF21 and more slots

- [x] **1. Flags on [each actor](../architecture/actors.md#flags).**
- [x] **2. Own rules for MBF and MBF21** instead of Boom's, and the `OPTIONS` lump. The later steps add the entries
  for what they bring.
- [x] **3. MBF's action functions and actors**, and `BOUNCES` and `TOUCHY`. See [what MBF changes](#what-mbf-changes).
- [x] **3a. Keep the feature sets apart**, by [four rules](../architecture/game-content.md#keeping-feature-sets-apart):
  - [x] content has an origin, and one gate lets it in;
  - [x] nothing outside `CompatibilityProfile` can compare levels;
  - [x] bouncing enters the shared code at one place.
- [x] **4. Friendly monsters.**
- [x] **5. Monster behavior**, with its entries in `OPTIONS`.
- [x] **6. Objects tip over ledges.**
- [x] **7. MBF21's properties** of things, states and weapons.
- [x] **8. MBF21's action functions**, which take arguments.
- [x] **9. MBF21's line flags and sector types.**
- [x] **10. More slots:** DEHEXTRA's additional slots and DSDHacked's extensible tables.

### What MBF changes

From [MBF.txt](https://github.com/coelckers/prboom-plus/blob/master/prboom2/doc/MBF.txt) and
[mbfedit.txt](https://github.com/fragglet/boomref/blob/trunk/mbfedit.txt). Boom and MBF share one implementation. Where MBF
only fixes a Boom defect, both already use the fixed form. Where the rules differ, the compatibility level
decides, and that belongs to this plan.

| Subject | Boom 2.02 | MBF |
|---|---|---|
| Fixed defects, done | Friction on players only, wind on some actors, door light that jumps, view bob from conveyors, sprite defects in deep water | Corrected; Redlink uses these forms for both |
| Sky per sector, done | One sky per map | Lines 271 and 272 |
| Tag 0, stairs, god mode, done | Boom's own rules | Options that restore Doom's |
| Telefrags, done | Doom's: any monster, on MAP30 only | Only monsters out of boss cubes, on every map |
| Dead players carried over an exit, done | Leave the level | Stay; MBF21 lets them leave again |
| Monsters, done | Less stuck at door tracks, return to an earlier enemy | Look for another enemy when theirs is out of sight, avoid crushers, stay on a lift with their target, recover at ledges; optionally back away from melee and climb steep stairs; friends help the player |
| Objects on ledges, done | Stay | Tip over and fall in an arc |
| Actor flags, done | None new | `FRIEND`, `BOUNCES`, `TOUCHY` |
| Actors, done | 5001 and 5002 | Also dogs (888) |
| Action functions | Doom's, named in BEX | Adds `Detonate`, `Mushroom`, `Spawn`, `Turn`, `Face`, `Scratch`, `PlaySound`, `RandomJump`, `LineEffect`, `Die` |
| Thing flags, done | 32 and 64 | Also 128 for friends; 256 set clears every flag newer than Doom |
| Rules set by a WAD, done | None; Redlink reads it here too | The `OPTIONS` lump |

**Decided by the owner on 2026-12-26: one numbered frame table.** All states move into one table with the original's
numbers, and the classes point into it. Two actors sharing a frame then both see a patch to it, as in the original.
Before the change, record the expected states of such a pair of actors.

**Decided by the owner on 2026-12-26: tables may come from published sources.** The [reference source
rules](../engineering-standards.md#reference-sources) now allow the original's tables of actor data, with their
origin recorded. The sources:

* The original's things, frames, sprites and sounds: `info.c` and `info.h` of id Software's linuxdoom-1.10.
* What Boom and MBF add, such as the dogs: [PrBoom+](https://github.com/coelckers/prboom-plus) (GPL-2.0 or later), which
  carries on MBF's own tables. [Helion](https://github.com/Helion-Engine/Helion) (GPL-3.0) numbers them too, but its rows
  are rewritten for DECORATE.
* MBF21 and the additional slots: their published specifications, compared with Helion.
* [DoomTools](https://github.com/MTrop/DoomTools) (MIT), whose DECOHack patch compiler has the same tables, is only
  compared with. Nothing is copied from it, and Redlink doesn't run, ship or need it.

The [origin record](../licensing/original-tables.md) has the details and what the comparison found.

**Decided by the owner on 2026-12-26: the tables live in `redlink-definitions`**, as text files that every build holds.
Unpatched play needs them too, so a build without them would have no actors. An optional feature would need every check
twice, and a crate of its own can still be made later by moving the files.

**Test inputs.** Small hand-written patches and the `DEHACKED` lumps of `freedoom1.wad`, `freedoom2.wad` and
`REKKR.wad`. *KDiKDiZD* brings the same patch as a lump and as a file for `--deh`. *Eviternity II* and `InAbsentia.wad`
are for MBF21.

**Done when** those patches load and play as intended, unpatched play is unchanged by the probe, and malformed patches
are reported with their line.

## Plan 3: UMAPINFO, then ID24

About 9 commits and 2,000 lines. Plan the ID24 half again once MBF21 works.

**Today:** map titles already come from `MAPINFO` and other lumps. Routes, skies, music, par times and endings come from
built-in campaign data.

### UMAPINFO

Pin the specification revision before the first step, and keep fields that nothing uses yet.

- [ ] **1. Parser, titles and routes.** Map titles and labels, and the normal and secret next map.
- [ ] **2. Sky, music and par times.**
- [ ] **3. Intermissions and endings.** Pages, texts, end pictures, the cast call and the bunny scroll.
- [ ] **4. Boss actions.** They name things by type, so types a patch adds need Plan 2.
- [ ] **5. Episodes.** The New Game menu's list.

**Test WADs:** `SOS_Boom.wad`, `InAbsentia.wad`, `UTAKATA.wad` and `grindfestdlc.wad`.

### ID24

The [specification](https://github.com/doom-cross-port-collab/id24) is the reference, and *Legacy of Rust* the target.

- [ ] **6. `GAMECONF`.** The game, its WADs and its options.
- [ ] **7. `SKYDEFS`.** Builds on the skies of single sectors, MBF's 271 and 272.
- [ ] **8. Screens.** `SBARDEF` status bars, and intermission and finale definitions.
- [ ] **9. `ID24HACKED` and the map additions.** Needs Plan 2.

**Done when** the UMAPINFO test WADs follow their own routes, skies, music and endings, and *Legacy of Rust* can be
played through, with gaps recorded.

## Left out

ACS, DECORATE, ZScript, UDMF, ZDoom's `MAPINFO` settings, demo synchronization, and a player-facing choice of
compatibility level. They stay in the [TODO](../TODO.md).
