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

About 13 commits and 1,850 lines for UMAPINFO. Plan the ID24 half again before its first step, as MBF21 works now.

**Today:** map titles come from `MAPINFO` and other lumps. Routes, skies, music, par times and endings come from
built-in campaign data, but for the skies that `UMAPINFO` names.

### UMAPINFO

The reference is [UMAPINFO](https://github.com/doom-cross-port-collab/umapinfo) Rev 3.0, tag `rev3.0`, commit
`606d404cdea5967a635aabe766d7e3fa7ee35b23` (2026-09-29). Where it is silent, follow Helion, except as decided here:

- The entry of a WAD mounted later replaces an earlier one for the same map as a whole.
- Entries count at every compatibility level.
- Of several `end*` keys in one entry the last counts.
- Text that does not fit its page shrinks, to half size at most, and then wraps. A story scrolls if it is still too long.
- Without the lump, everything plays and looks as before. Keys that nothing uses yet are kept, and a malformed one is
  logged with its line; the rest of its entry counts.

Steps:

- [x] **1. Parser, titles and routes.** Every key of an entry; map titles, labels, title pictures and authors; the normal
  and secret next map, from `MAP00` to maps beyond the original's last.
- [x] **2. Sky, music and par times.** `skytexture`, `music` and `partime`.
- [x] **3. Intermissions and endings.** `exitpic` and `enterpic`; stories with their backdrop, a flat or a picture, and
  music; `endgame`, `endpic`, `endcast`, `endbunny` and `nointermission`; texts too long for their page.
- [x] **4. Boss actions.** They name things by type, also types that a patch adds, and run any action but shots,
  teleports and locked doors. `clear` drops the actions before it.
- [x] **5. Episodes.** The New Game menu's list, up to ten, for Doom II too, as pictures or as text.

| Test WAD | What it exercises |
|---|---|
| `SOS_Boom.wad` | Secret routes, MAP30 leading to MAP31, stories wider than the page |
| `InAbsentia.wad` | `label = clear`, a picture behind stories, entries without a map |
| `UTAKATA.wad` | Full entries at the `vanilla` level, `endcast` |
| `grindfestdlc.wad` | Titles and episodes drawn as text, one title of extreme width |
| `Eviternity II.wad` | Par times, `intertextsecret`, `enterpic`, `endpic`, seven episodes |
| `cynights.wad` | `MAP00`, `bossaction`, `author`, `nointermission`, `endgame`, `intermusic` |
| `afternoon.wad` | `exitpic` and `enterpic` on every map, `endcast` followed by `endpic` |

No known mapset uses `endbunny`; the specification's own Doom template does. Heretic's keys are read and kept.

### ID24

The [specification](https://github.com/doom-cross-port-collab/id24) is the reference: version 0.99.2, commit
`ccd12ca65414769dee682ec2285c716fd08ba3f2` (2026-11-09). *Legacy of Rust* is not at hand, so free WADs are the target.
What they use comes first, the rest of the specification after it:

| Test WAD | What it exercises |
|---|---|
| `DominusD-BethesdaEdition.wad` | `GAMECONF` with ID24's level, both new weapons and their fuel on 15 maps, `DEMOLOOP`, a finale lump |
| `Eye Juice Mixtape.wad` | Line specials 2048, 2051, 2057, 2075 and 2077 on 14 maps, at the level of MBF21 and without `GAMECONF` |
| `rum-and-raisin-id24test.wad`, from the specification | `SKYDEFS`, a translation, a finale lump, over 50 new things, eight line specials |

- [x] **6. `GAMECONF`.** The main game, the WADs, the level and the options, with ID24's shared file.
- [x] **7. Line specials and mixed pictures.** Offsets and rotation of flats, music and colormaps of sectors first,
  then the others.
  - [x] Any wall texture on a floor and any flat on a wall. MAP04, MAP22 and MAP33 of Eye Juice Mixtape and the
    specification's test map were refused without it. On MAP04 and MAP33 a flat is found nowhere at all.
  - [x] 2048 to 2056: shifted and turned flats of floors and ceilings.
  - [x] 2069 to 2074: exits that reset the inventory.
  - [x] 2057 to 2068 and 2087 to 2098: lines that change the music.
  - [x] 2075 to 2081: colormaps of sectors.
  - [x] 2082 to 2086: walls that scroll on both sides.
  - [x] `bossaction` with a DeHackEd thing number.
- [x] **8. `ID24HACKED`.** Extends the [patch reader](../architecture/resources.md#redlink-resources). Things without a
  picture stay invisible.
  - [x] Thing numbers of 32 bits, which ID24 writes as negative ones.
  - [x] ID24's own sprites, sounds, states and things as tables.
  - [x] Those things in the game, but only for ID24.
  - [x] The new fields of things and frames, and `USER_` strings.
  - [x] Pickups by field instead of sprite.
  - [x] Respawn and self damage.
  - [x] The new fields of ammunition.
  - [x] The incinerator, the calamity blade and fuel, on keys 8 and 9.
  - [x] Slots and priorities of weapons.
  - [x] Weapons and ammunition that a patch adds.
- [x] **See-through things**, once step 8 is done.
  - [x] The `TRANSLUCENT` flag, with the WAD's `TRANMAP`.
  - [x] `Tranmap` of frames.
  - [x] The tables that see-through lines name.
- [x] **9. `SKYDEFS`.** Builds on the skies of single sectors, MBF's 271 and 272.
  - [x] Reading the lump.
  - [x] Other flats as skies.
  - [x] Shots that vanish in them.
  - [x] Placement, scale and scrolling.
  - [x] A second sky in front.
  - [x] Fire.
- [x] **10. Colors, endings and title pages.**
  - [x] Translations and the original's color flags.
  - [x] The endings that `endfinale` names.
  - [x] `DEMOLOOP`.
- [x] **11. Status bars.** `SBARDEF`, up to version 1.2 of the community.
  - [x] Reading the lump.
  - [x] Pictures, numbers and faces, and a view that ends where the bar begins.
  - [x] View sizes for more than three bars.
  - [x] Lists, animations and texts.
  - [x] Widgets, with settings for the speed and the last commands.
  - [x] Weapon carousels and minimaps.
- [x] **12. Screens between maps.** Interlevel lumps: animated backgrounds with conditions and songs.

Helion shows the way for `GAMECONF`, `SKYDEFS`, `SBARDEF`, translations, the weapons and some of the line specials. It
has nothing for the new monsters, interlevel and finale lumps and `DEMOLOOP`: these follow the specification and its
reference tables, with *Rum and Raisin Doom* and Woof for ideas.

**Done when** the UMAPINFO test WADs follow their own routes, skies, music and endings, and the ID24 test WADs can
be played through, with gaps recorded.

## Left out

ACS, DECORATE, ZScript, UDMF, ZDoom's `MAPINFO` settings, and a player-facing choice of
compatibility level. They stay in the [TODO](../TODO.md). Demo synchronization is not a goal.
