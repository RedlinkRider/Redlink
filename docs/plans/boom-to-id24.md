# Plan: Boom to ID24

A temporary working plan for the first three steps of the [long-term
target](../compatibility-status.md#long-term-target). It is not a status record or a release condition.

**How long it lives.** Each commit of a plan ticks its own step here. When a plan is finished, remove its section; the
commit that finishes the last one deletes this file and its links. Before removing anything, move what must last into
the architecture documents, the [compatibility status](../compatibility-status.md) or the [TODO](../TODO.md).

**How to use it.** A step is about one commit, or the few it names. The [commit
size](../engineering-standards.md#commit-size) and [approval rules](../../AGENTS.md#commits) apply to each. Sizes are
rough estimates of production lines. Correct the later steps as the earlier ones teach something.

Plan 2 does not need Plan 1, except that MBF21's line and sector additions build on Boom's. In Plan 3, most of UMAPINFO
can start at any time, while `ID24HACKED` needs Plan 2.

## Plan 1: Boom line and sector actions

About 23 commits and 5,000 lines. The numbers come from Boom's own [mapping
reference](https://github.com/fragglet/boomref/blob/trunk/boomref.txt), and every extended number in it belongs to one
step. What already works is in the [compatibility status](../compatibility-status.md#boom-and-mbf-features).

Triggers and voodoo dolls:

- [x] **1. One trigger rule for every numbering scheme.** Generalized crossing and shot triggers, locked walk-over doors,
  and once-only lines that Boom uses up only when they start something.
- [x] **2. Pass-through use.** A line flag lets one press work the line and the ones behind it.
- [ ] **3. Voodoo dolls.** Extra player starts become bodies that move, cross lines and pass damage on to the player.
  Original behavior, so it applies under Doom 1.9 too. They move and cross lines; damage and pickups are next.

Movers:

- [ ] **4. Generalized floors.** Targets, speeds, crushing, and texture and type changes with both models.
- [ ] **5. Generalized ceilings.**
- [ ] **6. Door lighting.** Push doors with a tag fade the light of the tagged sectors.
- [ ] **7. Generalized lifts, stairs and crushers.**
- [ ] **8. Numbered versions of classic actions.** 78, 142 to 206, 219 to 222, 239 to 241 and 256 to 259, mostly a table
  over actions that exist by then.
- [ ] **9. Elevators and instant toggles.** 227 to 238, 211 and 212.
- [ ] **10. Teleports and exits.** 174, 195, 207 to 210, 243, 244 and 262 to 269, and the shot exits 197 and 198.

Things that keep moving:

- [ ] **11. Scrolling, simulation.** Walls, floors, ceilings and carried things: 85, 214 to 218 and 245 to 255.
- [ ] **12. Scrolling, drawing.**
- [ ] **13. Friction.** 223 and its sector bit.
- [ ] **14. Wind, current and point pushers.** 224 to 226, their sector bit, and things 5001 and 5002.

Light, translucency and sky:

- [ ] **15. Light transfer.** 213 and 261.
- [ ] **16. Translucent lines.** 260 at a fixed opacity. Build it so that sprites can use it later; the general item stays
  in the [TODO](../TODO.md#later-scripting-and-boom).
- [ ] **17. Sky transfer.** MBF's 271 and 272.

Deep water, 242:

- [ ] **18. Simulation.** The control sector's effect on sight, carrying, friction and wind.
- [ ] **19. Drawing.** The riskiest step: one sector shows different planes above, below and inside the water. It must not
  drop geometry. Two commits.
- [ ] **20. Colormaps.** Named colormaps, and a generated `WATERMAP`.

Closing:

- [ ] **21. Rules Boom changed for all play.** The "Fewer Bugs" list of
  [boom.txt](https://github.com/coelckers/prboom-plus/blob/master/prboom2/doc/boom.txt).
- [ ] **22. Audit.** Decode every special in the test maps, and complete the compatibility status.

**Test maps.** WADs in the owner's collection that use these actions, from a scan of their `LINEDEFS` and `SECTORS`
lumps on 2026-12-25. Never commit them.

| Subject | WADs with the most use |
|---|---|
| Generalized floors, ceilings and doors | `dv2.wad`, `aaliens.wad`, `SOS_Boom.wad`, `1024cla2.wad` |
| Generalized crushers (rare) | `SOS_Boom.wad`, `1024cla2.wad` |
| Generalized stairs (rare) | `hg.wad`, `InAbsentia.wad` |
| Elevators | `hg.wad`, `cchest4.wad`, `NDCP2.wad` |
| Silent and line-to-line teleports | `cchest4.wad`, `1024cla2.wad`, `NDCP2.wad`, `dv2.wad` |
| Scrolling | `aaliens.wad`, `Sunder2512.wad`, `NDCP2.wad` |
| Friction | `NDCP2.wad`, `cchest4.wad`, `vg.wad` |
| Wind, current and pushers | `aaliens.wad`, `cchest4.wad`, `hg.wad` |
| Light transfer | `dv2.wad`, `aaliens.wad`, `cchest4.wad` |
| Translucent lines | `aaliens.wad`, `NDCP2.wad`, `cchest4.wad` |
| Sky transfer | `aaliens.wad`, `SOS_Boom.wad`, `1024cla2.wad` |
| Deep water | `aaliens.wad`, `cchest4.wad`, `Sunder2512.wad`, `NDCP2.wad` |

**Done when** every Boom number has an action that runs or a recorded reason why not, generated tests cover each family,
Doom 1.9 play is unchanged by the probe, and voodoo doll conveyors, crossing triggers and mover timing match the
original *Going Down* and *Ancient Aliens* releases.

## Plan 2: patchable actors and DeHackEd

About 12 commits and 3,500 lines. The steps are coarse until the design decision is made.

**Today:** actor definitions are static data chosen by a fixed `ActorClass` list. States belong to the class that plays
them, without numbers. `--deh` is a reserved option.

- [ ] **1. Decide the frame design.** See the open decisions below. Record the result in the [actor
  architecture](../architecture/actors.md#preparing-for-mod-defined-behavior).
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
only fixes a Boom defect, both use the fixed form, and Plan 1 covers it. Where the rules differ, the compatibility level
decides, and that belongs to this plan.

| Subject | Boom 2.02 | MBF |
|---|---|---|
| Fixed defects, in Plan 1 | Friction on players only, wind on some actors, door light that jumps, view bob from conveyors, sprite defects in deep water | Corrected; Redlink uses these forms for both |
| Sky per sector, in Plan 1 | One sky per map | Lines 271 and 272 |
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

**Open decisions**

* **How numbered frames map to class-owned states.** Recommended: one numbered frame table that the classes point into,
  so that two actors sharing a frame both see a patch to it, as in the original. The alternative, translating patches
  into class-owned states at load, keeps today's data but must copy an edit to every class that reaches the frame.
  Record the expected states of such a pair of actors before choosing.
* **Where the numbering comes from.** Patches need the original numbers of things, frames, sprites and sounds. The
  [reference source rules](../engineering-standards.md#reference-sources) forbid extracting tables from the original, so
  the owner must approve a source first.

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
- [ ] **7. `SKYDEFS`.** Builds on the sky work of Plan 1.
- [ ] **8. Screens.** `SBARDEF` status bars, and intermission and finale definitions.
- [ ] **9. `ID24HACKED` and the map additions.** Needs Plan 2.

**Done when** the UMAPINFO test WADs follow their own routes, skies, music and endings, and *Legacy of Rust* can be
played through, with gaps recorded.

## Left out

ACS, DECORATE, ZScript, UDMF, ZDoom's `MAPINFO` settings, demo synchronization, and a player-facing choice of
compatibility level. They stay in the [TODO](../TODO.md).
