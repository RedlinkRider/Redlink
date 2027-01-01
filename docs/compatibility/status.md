# Compatibility status

Redlink's compatibility goal is broad and staged. This document defines how documentation, issues, and change
descriptions report its current state without turning an aspiration or a successful launch into an unsupported
compatibility claim.

## Scope

Record compatibility at the narrowest useful scope. Examples include:

* a named IWAD and release, episode, map, or demo-independent gameplay path;
* a map feature such as a malformed `BLOCKMAP`, linedef special, or sector layout;
* a resource or mod-loading behavior, including mount ordering and overrides;
* a gameplay behavior, save/load path, input path, or audio behavior; and
* a renderer/backend/platform combination, including the visual oracle used.

An entry must not imply results for other IWADs, maps, mods, platforms, or renderers unless its evidence covers them.
Commercial IWADs and PWADs must not be committed or redistributed; identify a contributor-supplied input only as far as
provenance and licensing permit. Prefer generated or freely licensed fixtures for automated regression coverage.

## Vanilla target

Until further notice, "vanilla" means the Doom and Doom II **1.9** executables. Quirks, defaults and compatibility flags
follow 1.9; the release-specific differences of earlier versions (1.2, 1.666) and of the later Ultimate Doom and Final
Doom executables are not targeted. The default profile's `CompatLevel::Doom19` records this in code. Add-on WADs made
for Boom are detected and run under Boom rules, whose support is partial. The owner's reference shareware IWAD is the
1.9 release.

As in Helion, whose "Vanilla" level is likewise 1.9-era behaviour, vanilla defaults to 1.9 and individual quirks are
compatibility flags. `CompatLevel` keeps the other executables, so per-version differences can be added later, but
emulating them in ordinary play is not a project goal.

Playing back historical demos is not a goal either. The owner dropped it on 2026-12-29, as other ports, such as DSDA
Doom, already serve it well.

## Long-term target

The long-term goal is to run mods made for Boom and UZDoom, and for the standards source ports share, and to offer the
features those mods use. This is a direction, not a status: it claims no current support and is not required for
`v1.0.0`.

The intended order, which may change as prerequisites become clear:

1. Boom line and sector actions.
2. Actor definitions and states as data that DeHackEd patches can change, from classic patches through BEX and MBF to
   MBF21.
3. UMAPINFO and ID24.
4. UDMF maps, ACS and DECORATE.
5. ZScript, by far the largest step.

UZDoom's map features, such as slopes, 3D floors and portals, may come alongside the later steps. Boom, MBF, MBF21 and
ID24 add no scripting language; ACS, DECORATE and ZScript come from the ZDoom family.

Boom and UZDoom can play the same map differently. The compatibility profile must select such rules, so that support for
one does not change play under the other.

## Voodoo dolls

**Implemented.** Earlier starts of the player leave dolls that move, cross lines and teleport as the player, under every
profile, and hand the player their damage and the items they touch. The
[actor record](../architecture/actors.md#voodoo-dolls) has the details and the small differences left.

## Boom and MBF features

**Partial.** Add-on WADs run under the rules of Boom, MBF or MBF21 that they name. What works, with its
evidence in the records of [line specials](../architecture/line-specials.md#compatibility-status) and
[sector movers](../architecture/sector-movers.md#compatibility-status):

* choosing the rules from `COMPLVL`, `GAMECONF`, a patch that needs MBF21 or ID24, or the specials the maps use, and single rules by a WAD's `OPTIONS` lump: those
  about telefrags, dead players, arch-viles, pain elementals, doors, floors, stairs, tag 0 and god mode;
* `ANIMATED` and `SWITCHES` lumps;
* generalized doors, locked ones included, when used, crossed or shot;
* generalized floors and ceilings: every target, speed, crushing, and changes of flat and sector type by both models;
* generalized crushers, which also start when crossed, unlike in Boom;
* generalized lifts: every target, speed and wait, and perpetual ones;
* generalized stairs: every step and speed, both directions in turn, and chains across flats;
* Boom's [numbered versions](../linedef-action-reference.md#boom-numbered-linedefs) of Doom's actions, and lines that
  only change a floor's flat and sector type;
* elevators, which move a floor and ceiling together, and instant floor toggles;
* teleporters used as switches, and silent teleports to a destination or to another line;
* exits that work by a shot;
* walls, floors and ceilings that scroll, and floors that carry what stands on them, at a constant speed or controlled
  by another sector, also by MBF21's lines 1024 to 1026;
* floors and ceilings lit by another sector;
* translucent lines, at Boom's default of 66% or as the table of mixed colors says that they or the WAD bring;
* skies that some sectors have of their own, by MBF's lines, also with offsets, scrolling and animation;
* skies that ID24's `SKYDEFS` lump defines: on any flat, floors included, with a place, scale and speed of their own, with
  a second one in front, or on fire. It counts at every compatibility level;
* wind and currents that push the player, and points that push or pull everything alive near them, as in MBF, where
  Boom's points move the player alone;
* deep water, drawn from above, inside and below: it hides what is under it from monsters, and carries, slows and pushes
  bodies up to its surface. The colormaps its line names color the view. Redlink's `WATERMAP` is its own, so its green
  differs from Boom's;
* arch-viles raise crushed corpses whole, pain elementals spit without a limit but not past walls, monsters free
  themselves from door tracks as in MBF, walls below a sky stop shots, and god mode stops all damage;
* under MBF's and MBF21's rules, a monster out of a boss cube kills what it lands on, on every map, and no other monster
  does; under MBF's, a dead player carried over an exit stays in the level;
* each sector looks only at others for the heights and light around it, where Doom's may see itself, and small rules of
  doors, platforms and stairs that Boom changed;
* icy and muddy floors for every body, as in MBF, where Boom's work on players alone;
* floors and ceilings that stop at each other, and crushing floors that wait at the body they damage;
* doors that light the sectors their line tags, gradually as in MBF, where Boom switches the light at the end;
* once-only lines that stay until they start something;
* the line flag that passes a use on to the lines behind it;
* MBF21's line flags that block walking monsters or players, which flag 2048 turns off with all others that Doom lacks,
  unless `OPTIONS` says otherwise; and
* generalized sector types: light, damage, secrets, friction and pushers, and MBF21's floors that kill
  players, also with an exit, or walking monsters.

Every line number of Boom's [mapping reference](https://github.com/fragglet/boomref/blob/trunk/boomref.txt) and MBF's
two sky lines have an action, which a test checks. A scan of 665 maps in add-on WADs on 2026-12-26 found no other line
numbers but two, which Boom and MBF ignore, too: 282 in `hg.wad`, Doom Legacy's colored sector light, and 65535 in
`NeoDoom.wad`, on lines without a tag.

**Known differences:**

* Single colors of translucent lines can differ from the table a map names, and the green of `WATERMAP` is Redlink's.
* Where MBF only corrects Boom, Boom maps get MBF's form: friction, pushers, door light, view bob, and monsters at
  doors. Recordings made with Boom would need Boom's own.
* Generalized crushers start when crossed, and the silent teleports 268 and 269 accept tag 0; Boom ignores both.
* The player passes a silent line-to-line teleport as in Helion, monsters and dolls as in Boom.
* Each body looks past a water surface from its own height, as in Helion. Decorations that hang under water are not
  carried by its current.
* An action that works once does so each time MBF's `LineEffect` asks for it, as in Helion. In MBF, the state that asked
  has no effect any more.
* The flags that keep things out of deathmatch and cooperative play do nothing, as there is no multiplayer yet.

**Partial:** Classic DeHackEd patches apply, from `DEHACKED` lumps and `--deh`. Two of their blocks change nothing:
`Sound`, because Redlink decides with [its own groups](../../crates/definitions/src/sound.rs) which sound gives way, and
`Sprite`, which holds a place in the original's program file and which Boom ignores too.

Boom's extension applies: `[CODEPTR]`, `[STRINGS]`, `[PARS]` and the names of flags. So do `[SPRITES]`, `[SOUNDS]` and
`[MUSIC]` of later ports. Strings that other ports added, such as obituaries, are left out and listed in the log. A patch file may include others; a patch in a WAD may not, as in Boom.

MBF's action functions `Detonate`, `Spawn`, `Turn`, `Face`, `Scratch`, `PlaySound`, `RandomJump`, `Die`,
`Mushroom` and `LineEffect` work in any patch, and so do its flags `BOUNCES` and `TOUCHY`. Only a WAD
whose `COMPLVL` or `GAMECONF` asks for Doom's or Boom's rules gets [nothing newer](../architecture/game-content.md#keeping-feature-sets-apart).

Maps can hold MBF's dogs (888) and the sceptre and bible of its beta emulation (2016 and 2017). Redlink brings no
pictures or sounds for them, so a WAD must have its own; without them they cannot be seen or heard. Monsters with the
`FRIEND` flag, or with flag 128 on the map, [fight for the player](../architecture/actors.md).

Monsters behave as [each level's rules](../architecture/actors.md) say, with the `monster_*`, `help_friends`,
`friend_distance`, `dog_jumping` and `monkeys` entries of `OPTIONS`. These entries have no effect yet: `player_helpers`,
`weapon_recoil`, `comp_infcheat`, `comp_skymap` and `comp_thingsectorlight`. Three action functions are missing, which
the log names: `BetaSkullAttack`, `FireOldBFG` and `Stop`. MBF has them for its beta emulation.

MBF21's properties of things (groups, `MBF21 Bits`, rip sound, fast speed and melee range), states and weapons work,
except in a WAD whose `COMPLVL` or `GAMECONF` asks for an older level.

Patches can give MBF21's `Args1` to `Args8` to states, for `MonsterMeleeAttack`, `MonsterBulletAttack`, `RadiusDamage`,
`NoiseAlert`, `HealChase`, `JumpIfHealthBelow`, `JumpIfTargetInSight`, `JumpIfTargetCloser`, `JumpIfFlagsSet`, `AddFlags`,
`RemoveFlags`, `SpawnObject`, `MonsterProjectile`, `SeekTracer`, `FindTracer`, `ClearTracer`, `JumpIfTracerInSight`,
`JumpIfTracerCloser`, and with weapons for `WeaponProjectile`, `WeaponBulletAttack`, `WeaponMeleeAttack`, `WeaponSound`,
`WeaponJump`, `ConsumeAmmo`, `CheckAmmo`, `RefireTo`, `GunFlashTo` and `WeaponAlert`. A `NoiseAlert` starts where the
actor is, not where its target is, and monsters hear it only if the target is the player. The log names an argument
that the action function does not take; the specification has the game stop there.

If a WAD's `GAMECONF` or a patch asks for ID24, the game has ID24's 61 things, such as the ghoul and the tyrant, with their
states, sprites and sounds. Their pictures and sounds are in `id24res.wad` or Freedoom's `fd24res.wad`; without a picture
a thing cannot be seen, but is there. The incinerator and the calamity blade are on
keys 8 and 9 and burn fuel: 10 in a can, 50 in a tank, 20 with a weapon and 150 at most, or 300 with a backpack. The
specification names no amounts, so these are Helion's. `IDFA` gives the two only where ID24 is asked for.
Patches for ID24 can give a weapon a number key and priorities, say when it can be chosen and what the player starts with.
They can also add weapons and ammunition under numbers of their own. There is room for 64 weapons and 32 kinds of
ammunition with the known ones; the log names those that do not fit.
`Carousel icon` names the pictures in the weapon carousels of status bars. New ammunition changes weapons by priority under ID24, as in Helion,
and by number under MBF21.

Things with Boom's `TRANSLUCENT` flag show what is behind them. They cover 66% of it, Boom's default, unless the WAD
brings a `TRANMAP`: its table may also make them glow. Redlink mixes true colors by the shares it measures in the table,
so single colors can differ a little. Boom makes some of Doom's own things translucent, too, such as plasma; here only
a patch does.

Patches for ID24 may add strings whose names start with `USER_`. The `Pickup` properties say what [an item](../architecture/actors.md)
gives, and `ID24 Bits` whether it stays and whether a monster rises again. `Min respawn tics`, `Respawn dice` and
`Self damage factor` work too, and `Tranmap` says how a frame mixes with what is behind it, also for a weapon in hand.
`Translation` gives a thing other colors, by a lump or a built-in table. In any WAD, the original's two `TRANSLATION` flags give it those of
a player, as `GAMECONF` or the original has them. An action function that changes these flags does not change its colors.
True color pictures keep theirs.
The new properties of ammunition work, but for deathmatch, which Redlink does not have. A dropped box or backpack gives
as much as another, as in the original, unless the patch sets `Dropped box ammo` or `Dropped backpack ammo`.
`Dropped item` works in any WAD but those whose `COMPLVL` or `GAMECONF` asks for a level before
MBF21. The specification wants it only under ID24; Redlink follows Helion, as older ports have it too.
`Valid hashes` refuses no patch: by the specification itself, hashes cannot match yet.

Patches can add states, things, sprites and sounds under any number up to 2147483647, as with DSDHacked.
Those of DEHEXTRA have their names, such as `SP00` and `DSFRE000`, from the start. A WAD whose `COMPLVL` asks for an older
level cannot use them.

## UMAPINFO

**Implemented**, by [revision 3.0](https://github.com/doom-cross-port-collab/umapinfo) of the shared specification and at
every compatibility level: titles, labels, title pictures and authors; exits; skies, music and par times; the pictures,
stories and endings between maps, ID24's `endfinale`, `exitanim` and `enteranim` among them; boss actions; and the episodes of the New Game menu.
The [resource record](../architecture/resources.md#map-entries) describes how it is read.

**Known differences:**

* `freeaim = disallow` keeps the player's view level, as in Helion, so that only autoaim shoots up or down. `require`
  does not turn mouselook on for a player who turned it off.
* `endpalette` changes the colors of the ending's picture or bunny, and those of a menu opened over it, but not the
  story before. Pictures in true color keep their own.
* Redlink cannot jump or crouch, so a map that requires either logs a warning.
* ID24's additions work too: `bossactionednum`, and a DeHackEd thing number in `bossaction`. No specification names
  ID24's own things there. Redlink takes its own class names, such as `ID24Tyrant`, and the form `DEHTHING_Tyrant`,
  which the specification's test WAD uses. Keys that start with the name of a port are skipped.
* Heretic's keys are read, but Redlink does not play Heretic.

## Status bars (`SBARDEF`)

**Implemented**, by version 1.2.0 of the [community's specification](https://github.com/doom-cross-port-collab/id24), which contains ID24's 1.0: pictures, numbers, faces, animations, lists, texts, widgets, weapon carousels and minimaps, with all conditions. The last lump counts as a whole. View sizes up to 10 show its first bar, 11 the second, 12 the third and 13 on any further ones. Where a WAD has no bar for a size, Redlink shows its own HUD at 11 and nothing at 12. The [resource record](../architecture/resources.md#redlink-resources) describes how it is read.

**Choices where the specification leaves room, or ports differ:**

* A mistake costs only the element it is in and logs its line. A condition that Redlink cannot answer hides its element.
* Pictures in the middle of their place ignore their own offset, as in Woof. Helion applies it, which moves icons made for Woof, such as armor and ammunition, by 12 to 17 pixels.
* Widgets are placed from the top of their bar, as in Woof. Helion places those outside of any group from the top of the screen, which puts texts of bars made for Woof above it.
* The keys `STKEYS6` to `STKEYS8`, which Doom lacks, show as the skull key. Texts in a font that no WAD has use Doom's small letters.
* A widget replaces Redlink's own version of its text. The settings for the title, the statistics and time, and the frame rate count for both. Speed and last commands have settings of their own, which are off at first.
* A weapon carousel appears with every change of weapons. Without the pictures that Woof brings, weapons show as they lie on the floor. Those that never do, such as the fist and the pistol, show as the player holds them, made small.
* A minimap shows 1024 map units from side to side; a larger `scale` shows more, as in Woof. Only the first one of a bar shows, and none while the automap is open.
* The numbers for frags are 0 and chat is empty, since Redlink has only games for one player.

## Status vocabulary

Use one of these statuses in compatibility-facing documents and change descriptions:

| Status | Meaning |
|---|---|
| **Implemented** | Defined behavior is present and supported by automated evidence, or by recorded manual verification where automation is not practical. |
| **Partial** | Some defined cases work, but listed limitations, inputs, platforms, or interactions do not. State both the covered and excluded scope. |
| **Unsupported** | The behavior is intentionally unavailable or rejected. State the observable diagnostic or fallback where relevant. |
| **Untested** | No adequate evidence establishes the behavior. Do not infer support from nearby work or from a successful launch. |
| **Blocked** | Verification or implementation cannot proceed because a required environment, licensed local input, dependency, or decision is unavailable. State the blocker and what would unblock it. |
| **Regression** | Previously evidenced behavior now fails. Link the evidence, affected scope, and tracking work; do not downgrade the claim silently. |

"Planned", "target", and TODO items describe direction, not a compatibility status. Experimental behavior may be listed
as **Partial** only when its working and non-working scope is explicit; otherwise it is **Untested**.

## Evidence standard

Every **Implemented**, **Partial**, or **Regression** entry must retain enough evidence for another contributor to
evaluate the claim:

* input identity and provenance (or a reproducible generated fixture);
* Redlink revision, platform, and renderer/backend when relevant;
* setup and exact action or command;
* expected and observed behavior;
* the automated test, corpus result, image comparison, or manual-verification record that supports the result; and
* limitations, fallback behavior, and known deviations.

Use behavior-oriented assertions. For visual or renderer work, a valid scene construction or emitted geometry count is
an integrity signal, not proof of correct appearance; retain a rendered-view or image-based oracle where visual
correctness is claimed. Performance claims require a recorded measurement, machine context, and workload; unmeasured
claims must remain unproven.

For cross-port features, consult the applicable specification and record its revision. Compare named port versions using
reproducible inputs; treat existing implementations, including DSDA Doom and demo recordings for Boom-lineage behavior,
as evidence rather than universal authority.

Redlink does not play back historical demos and claims no synchronization with them.

## Where to record evidence

* Record malformed-map and recovery-policy findings in [Map compatibility log](map-log.md), with generated regression
  coverage where possible.
* Keep mutable planned work in [Working TODO](../TODO.md), without marking it compatible merely because it is listed.
* Put lasting architecture or policy decisions in their applicable architecture document, including alternatives,
  limitations, and why the chosen scope is safe.
* Put focused regression tests beside the subsystem. Record external/manual evidence in the relevant issue, change
  description, or a focused document; identify inputs without committing proprietary content.

When a feature becomes more compatible, update the established status record in the same change. Do not erase
limitations just because the happy path now works.

## Review checklist

Before describing compatibility, ask:

1. What exact input, behavior, platform, and renderer does this claim cover?
2. What evidence supports it, and can another contributor reproduce or inspect that evidence lawfully?
3. Which nearby inputs or interactions remain untested, partial, or unsupported?
4. Does the wording distinguish a parser/integrity pass from gameplay and rendered visual correctness?
5. Are fallback paths, diagnostics, and data-loss or crash risks disclosed?

If any answer is absent, use **Untested**, **Partial**, or **Blocked** rather than implying complete compatibility.
