# Plan: Boom to ID24

A temporary working plan for the third step of the [long-term target](../compatibility/status.md#long-term-target). It
is not a status record or a release condition. Plan 1, Boom's line and sector actions, and Plan 2, patchable actors and
DeHackEd up to MBF21, are done; the [compatibility status](../compatibility/status.md#boom-and-mbf-features) says what
works and what differs.

**How long it lives.** Each commit of a plan ticks its own step here. When a plan is finished, remove its section; the
commit that finishes the last one deletes this file and its links. Before removing anything, move what must last into
the architecture documents, the [compatibility status](../compatibility/status.md) or the [TODO](../TODO.md).

**How to use it.** A step is about one commit, or the few it names. The [commit
size](../engineering-standards.md#commit-size) and [approval rules](../../AGENTS.md#commits) apply to each. Sizes are
rough estimates of production lines. Correct the later steps as the earlier ones teach something.

## Plan 3: UMAPINFO, then ID24

About 9 commits and 2,000 lines. Plan the ID24 half again before its first step, as MBF21 works now.

**Today:** map titles already come from `MAPINFO` and other lumps. Routes, skies, music, par times and endings come from
built-in campaign data, but for the skies that `UMAPINFO` names.

### UMAPINFO

Pin the specification revision before the first step, and keep fields that nothing uses yet.

- [ ] **1. Parser, titles and routes.** Map titles and labels, and the normal and secret next map.
- [ ] **2. Sky, music and par times.** The sky (`skytexture`) is done.
- [ ] **3. Intermissions and endings.** Pages, texts, end pictures, the cast call and the bunny scroll.
- [ ] **4. Boss actions.** They name things by type, also types that a patch adds.
- [ ] **5. Episodes.** The New Game menu's list.

**Test WADs:** `SOS_Boom.wad`, `InAbsentia.wad`, `UTAKATA.wad` and `grindfestdlc.wad`.

### ID24

The [specification](https://github.com/doom-cross-port-collab/id24) is the reference, and *Legacy of Rust* the target.

- [ ] **6. `GAMECONF`.** The game, its WADs and its options.
- [ ] **7. `SKYDEFS`.** Builds on the skies of single sectors, MBF's 271 and 272.
- [ ] **8. Screens.** `SBARDEF` status bars, and intermission and finale definitions.
- [ ] **9. `ID24HACKED` and the map additions.** Extends the [patch reader](../architecture/resources.md#redlink-resources).

**Done when** the UMAPINFO test WADs follow their own routes, skies, music and endings, and *Legacy of Rust* can be
played through, with gaps recorded.

## Left out

ACS, DECORATE, ZScript, UDMF, ZDoom's `MAPINFO` settings, and a player-facing choice of
compatibility level. They stay in the [TODO](../TODO.md). Demo synchronization is not a goal.
