# Plan: Boom to ID24

A temporary working plan for the second and third step of the [long-term
target](../compatibility-status.md#long-term-target). It is not a status record or a release condition. Plan 1, Boom's
line and sector actions, is done; the [compatibility status](../compatibility-status.md#boom-and-mbf-features) says
what works and what differs.

**How long it lives.** Each commit of a plan ticks its own step here. When a plan is finished, remove its section; the
commit that finishes the last one deletes this file and its links. Before removing anything, move what must last into
the architecture documents, the [compatibility status](../compatibility-status.md) or the [TODO](../TODO.md).

**How to use it.** A step is about one commit, or the few it names. The [commit
size](../engineering-standards.md#commit-size) and [approval rules](../../AGENTS.md#commits) apply to each. Sizes are
rough estimates of production lines. Correct the later steps as the earlier ones teach something.

In Plan 3, most of UMAPINFO can start at any time, while `ID24HACKED` needs Plan 2.

## Plan 2: patchable actors and DeHackEd

About 12 commits and 3,500 lines. The steps are coarse until the first one is done.

**Today:** actor definitions are static data chosen by a fixed `ActorClass` list. States belong to the class that plays
them, without numbers. `--deh` is a reserved option.

- [ ] **1. Decide where the tables live.** The frame design and the source are decided; see below.
- [ ] **2. Definitions built at load.** Replace the static lookup with a table the level is given. Play must not change;
  compare with the probe. Two or three commits.
- [ ] **3. Numbered frames.** Saved games keep an actor's state as its class, label and position, which a patched jump
  can leave, so they need the frame number and a new format number.
- [ ] **4. Classic patches.** Things, frames, weapons, ammunition, sounds, cheats and texts, from `--deh` files and
  `DEHACKED` lumps, including Freedoom's own strings. Two or three commits.
- [ ] **5. BEX.** Named action functions, strings, par times and flag names.
- [ ] **6. MBF.** Its action functions, the actors it adds, and the rules it changes: see [what MBF
  changes](#what-mbf-changes). Friendly monsters, monster behavior and falling off ledges are likely a commit each.
- [ ] **7. MBF21.** Action functions with arguments, the new thing, frame and weapon properties, and its line and sector
  additions. Actors need [their own flags](../architecture/actors.md#fuzz-and-other-flags-on-a-single-actor), since
  MBF21 can change them on one actor. MBF and MBF21 WADs then get their own rules instead of Boom's.
- [ ] **8. More slots.** DEHEXTRA's additional slots and DSDHacked's extensible tables.

### What MBF changes

From [MBF.txt](https://github.com/coelckers/prboom-plus/blob/master/prboom2/doc/MBF.txt) and
[mbfedit.txt](https://github.com/fragglet/boomref/blob/trunk/mbfedit.txt). Boom and MBF share one implementation. Where MBF
only fixes a Boom defect, both already use the fixed form. Where the rules differ, the compatibility level
decides, and that belongs to this plan.

| Subject | Boom 2.02 | MBF |
|---|---|---|
| Fixed defects, done | Friction on players only, wind on some actors, door light that jumps, view bob from conveyors, sprite defects in deep water | Corrected; Redlink uses these forms for both |
| Sky per sector, done | One sky per map | Lines 271 and 272 |
| Tag 0, stairs, god mode, endless cheats | Boom's own rules | Options that restore Doom's |
| Telefrags | Doom's | Any monster on MAP30; boss cubes only there |
| Dead players leaving a level | Stay "zombies" | Fixed |
| Monsters | Doom's, less stuck at door tracks | Return to an earlier enemy, avoid crushers, stay on a lift with their target, recover at ledges; optionally back away from melee and climb steep stairs; friends help the player |
| Objects on ledges | Stay | Tip over and fall in an arc |
| Actor flags | None new | `FRIEND`, `BOUNCES`, `TOUCHY` |
| Actors | 5001 and 5002 | Also dogs (888) |
| Action functions | Doom's, named in BEX | Adds `Detonate`, `Mushroom`, `Spawn`, `Turn`, `Face`, `Scratch`, `PlaySound`, `RandomJump`, `LineEffect`, `Die` |
| Thing flags | 32 and 64 | Also 128 for friends; 256 set clears every flag newer than Doom |
| Rules set by a WAD | None | The `OPTIONS` lump |

**Decided by the owner on 2026-12-26: one numbered frame table.** All states move into one table with the original's
numbers, and the classes point into it. Two actors sharing a frame then both see a patch to it, as in the original.
Before the change, record the expected states of such a pair of actors.

**Decided by the owner on 2026-12-26: tables may come from published sources.** The [reference source
rules](../engineering-standards.md#reference-sources) now allow the original's tables of actor data, with their
origin recorded. Neither tool below is run, shipped or needed by Redlink:

* [DoomTools](https://github.com/MTrop/DoomTools) (MIT): its DECOHack patch compiler numbers frames, things, sprites and
  sounds. The first choice.
* [WhackEd4](https://github.com/GitExl/WhackEd4) (BSD-2-Clause): a DeHackEd editor with complete tables, to compare the
  finished table with. Its Doom 1.9 tables hold addresses in the original program, so they look extracted from it.

**Open decision: where the tables live.** Ask the owner before step 2: one data file in `redlink-definitions`
(recommended), the same file behind an optional feature, or a crate of its own that builds can leave out.

**Test inputs.** A small hand-written patch, DECOHack-generated patches, the `DEHACKED` lumps of `freedoom1.wad`,
`freedoom2.wad` and `REKKR.wad`, and *Eviternity II* for MBF21.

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
