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

About 10 to 14 commits and 2,500 lines.

**Today:** generalized doors run when used. The other generalized families decode only their trigger and monster
permission, generalized crossing and shot triggers do not run, and the numbered specials (78, 85 and 142 onwards) decode
to `Unknown`. See [line specials and sector movers](../architecture/sector-movers.md#compatibility-status).

- [ ] **1. Generalized triggers.** Run crossing and shot triggers, starting with the doors that already work.
- [ ] **2. Generalized floors and ceilings.** Targets, speeds, crushing, and texture and type changes with both models.
- [ ] **3. Generalized lifts, stairs and crushers.**
- [ ] **4. Numbered versions of classic actions.** The added trigger forms of Doom's own actions, and the new floor and
  type changes among them, such as 153, 219 and 221. Mostly a table over actions that exist by now.
- [ ] **5. Elevators, teleports and exits.** Elevators (227 to 238), silent teleports (207 to 210), line-to-line
  teleports (243, 244 and 262 to 269), and the shot exits (197 and 198).
- [ ] **6. Scrolling.** Walls, floors and ceilings, and carried things (85, 214 to 218 and 245 to 255), including the
  forms driven by a sector's height change. Two commits: simulation, then drawing.
- [ ] **7. Friction and pushers.** Friction (223), wind (224), current (225) and point pushers (226), with their sector
  bits.
- [ ] **8. Light and translucency.** Floor and ceiling light transfer (213 and 261), and translucent lines (260). Build
  translucency so that sprites can use it later; the general item stays in the
  [TODO](../TODO.md#later-scripting-and-boom).
- [ ] **9. Sky transfer.** MBF's 271 and 272 with scrolling skies. The fire sky and animated skies belong here too if
  they stay small; Helion is the reference.
- [ ] **10. Deep water, simulation (242).** The control sector's heights, light and colormaps.
- [ ] **11. Deep water, drawing.** The riskiest step: one sector shows different planes above, below and inside the
  water. Decide how it is drawn before writing code. It must not drop geometry.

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
- [ ] **6. MBF.** Its action functions and the actors it adds.
- [ ] **7. MBF21.** Action functions with arguments, the new thing, frame and weapon properties, and its line and sector
  additions. Actors need [their own flags](../architecture/actors.md#fuzz-and-other-flags-on-a-single-actor), since
  MBF21 can change them on one actor. MBF and MBF21 WADs then get their own rules instead of Boom's.
- [ ] **8. More slots.** DEHEXTRA's additional slots and DSDHacked's extensible tables.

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
