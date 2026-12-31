# Glossary

Redlink names concepts with the terms of the original Doom source or of the
Doom community (the Doom Wiki, ZDoom's DECORATE and ZScript, DEHACKED/BEX and
MBF21), so code, documentation and mods share one vocabulary. Do not invent
Redlink-specific terms for concepts that already have a name. Each entry
gives the source identifier or community usage it follows; where the two
differ, both are listed.

The glossary has two parts that never mix. Every section before
[Redlink terms](#redlink-terms) holds classic Doom terms and consensus
source-port and compatibility terms (Boom, MBF, ZDoom). Redlink terms names
Redlink's own concepts, which have no classic or community name. Never give a
Redlink concept a classic or community term, and never reuse a Redlink term
for a classic or community concept.

## Things and actors

* **Thing.** Any object in the game world that is not level geometry:
  monsters, missiles, pickups, decorations and player starts. Doom Wiki usage.
* **Map thing.** One placement record in a map's `THINGS` lump: type, position,
  angle and flags. Source: `mapthing_t`.
* **Editor number (DoomEdNum).** The type number a map thing uses to select
  what it spawns. Source: `doomednum` in `mobjinfo_t`; ZDoom: `DoomEdNum`.
* **Map object (mobj).** A thing alive in the simulation. Source: `mobj_t`.
* **Actor.** A map object, and the definition of its kind. ZDoom/DECORATE
  usage; Redlink uses it in place of mobj. Every in-game thing is an actor,
  including pickups and decorations.
* **Actor class (thing type).** One kind of actor, such as `ZombieMan` or
  `DoomImpBall`. Source: `mobjtype_t` (`MT_POSSESSED`); DEHACKED: `Thing n`;
  ZDoom: class names, which Redlink uses.
* **Species.** Actor classes treated as one kind, whose missiles spare each
  other, such as the baron of Hell and the hell knight. Source: the type
  check in `PIT_CheckThing`; ZDoom: `Species`.
* **Flags.** Boolean actor properties such as `SOLID`, `SHOOTABLE`,
  `COUNTKILL`, `FLOAT`, `NOGRAVITY`, `SHADOW`, `MISSILE` and
  `SPAWNCEILING`, which hangs a map's actor from the ceiling. Source: `MF_*`;
  DECORATE uses the same names without the prefix.

## States and animation

* **Tic.** One step of the game simulation, 1/35 second. Source: `TICRATE`.
* **Sprite.** A four-character sprite name such as `POSS`, whose lumps hold
  the frames. Source: `spritenum_t` (`SPR_POSS`).
* **Frame.** One letter of a sprite (`POSSA`), optionally with rotations
  (`POSSA1`). DEHACKED also calls states "frames"; Redlink reserves frame for
  the sprite frame.
* **Rotation.** The angle a frame is seen from, 1 for the front to 8, or 0
  for every angle. A lump name may hold a second frame and rotation drawn
  mirrored, as `SKELA2D8` shows frame D from rotation 8. Source:
  `R_InitSpriteDefs`.
* **State.** One step of an actor's animation: sprite, frame, duration in tics
  (`-1` lasts forever), full brightness, an optional action function and the
  next state. Source: `state_t`; DECORATE: state.
* **Full bright.** A state or frame drawn at full light whatever its
  sector's light, such as torches, lamps and power-ups. Source:
  `FF_FULLBRIGHT`.
* **State label.** The first of the states for one behavior: `Spawn`, `See`,
  `Melee`, `Missile`, `Pain`, `Death`, `XDeath` (and `Raise` in Doom II).
  Weapons add `Select`, `Deselect`, `Ready`, `Fire` and `Flash`. Source:
  `spawnstate`, `seestate`, `upstate`, `downstate`, `readystate`,
  `atkstate`, `flashstate`; DECORATE: the same labels.
* **Action function (codepointer).** Behavior a state runs on entry, such as
  `A_Look`, `A_Chase` or `A_TroopAttack`. ZDoom: action function; DEHACKED/BEX:
  codepointer, named without the `A_` prefix, which Redlink's names follow.
  MBF21 adds parameterized ones such as `A_MonsterBulletAttack`.

## Weapons

* **Weapon.** An actor class whose weapon states the player shows and
  fires, such as `Pistol`. Source: `weaponinfo_t`; DECORATE: classes derived
  from `Weapon`.
* **Added weapon.** A weapon that a patch for ID24 adds under a number of its
  own, `WeaponType::Added`. Source: the ID24 specification.
* **Weapon type.** One of the player's weapons, which the player owns once
  picked up. Source: `weapontype_t`, `weaponowned`; DECORATE: the weapon
  class names.
* **Ammo type.** The ammunition a weapon uses: bullets, shells, rockets or
  cells, and fuel in ID24. Source: `ammotype_t`; DECORATE:
  `Weapon.AmmoType1`.
* **Ammo use.** Ammunition used per attack. DECORATE: `Weapon.AmmoUse1`.
* **Weapon sprite (psprite).** The weapon or its flash drawn in the
  player's view, with its own state. Source: `pspdef_t`; community: psprite.
* **Ready weapon.** The weapon in the player's hands. Source: `readyweapon`.
* **Pending weapon.** The weapon the player changes to once the ready
  weapon is lowered, chosen with a number key, by picking up a new weapon
  or ammo, or when the ready weapon runs out of ammo. Source:
  `pendingweapon`, `P_CheckAmmo`.
* **Refire.** Shots fired in a row by holding attack; only the first pistol
  shot is accurate. Source: `refire`.
* **Extra light.** Light steps the muzzle flash adds to every sector while
  it shows. Source: `extralight`.
* **Autoaim.** The vertical aim of the player's attacks at the first
  shootable actor straight ahead or slightly to either side, since classic
  Doom has no vertical aiming. Source: `P_BulletSlope`, `P_AimLineAttack`;
  community: autoaim.
* **Berserk.** The power from the berserk pack that makes the fist's punch
  ten times as hard for the rest of the level. Source: `pw_strength`,
  `A_Punch`; DECORATE: `PowerStrength`.
* **Missing weapons.** Weapons an edition lacks, which the player never
  selects even when owned through a cheat: the super shotgun outside Doom
  II, and also the plasma rifle and BFG9000 in shareware. Source: the
  `gamemode` checks in `P_PlayerThink` and `P_CheckAmmo`.
* **Gun flash.** Showing the muzzle flash without firing, as the rocket
  launcher and BFG9000 do before they fire. Source: `A_GunFlash`.
* **BFG spray.** The 40 tracers the BFG9000's ball sends out from the
  player who fired it as it explodes, spread over a quarter turn along its
  flight. Each hits the first shootable actor autoaim finds for 15 to 120
  damage and shows a burst on it. Source: `A_BFGSpray`, `MT_EXTRABFG`;
  community: BFG tracers.
* **Gun activation.** Triggering a linedef special by hitting it with a
  hitscan attack, written G1 or GR in action tables. Doom Wiki usage.

## Monster behavior

* **Hitscan.** An attack that hits instantly along a line, such as bullets.
  Doom Wiki usage.
* **Bullet puff.** The small smoke a hitscan leaves where it hits a wall or
  a bloodless actor. Source: `MT_PUFF`, `P_SpawnPuff`; DECORATE:
  `BulletPuff`.
* **Blood.** The spray a hitscan leaves where it hits a bleeding actor, or
  a crusher draws. Source: `MT_BLOOD`, `P_SpawnBlood`; DECORATE: `Blood`.
* **Missile (projectile).** An actor that flies and damages what it hits.
  Source: `MF_MISSILE`; DECORATE uses `Missile` for both the flag and the
  attack state label.
* **Pain chance.** Chance out of 256 that damage sends an actor to its `Pain`
  state. Source: `painchance`; DECORATE: `PainChance`.
* **Target.** The actor or player a monster chases and attacks. Source:
  `target` in `mobj_t`.
* **Melee range.** The 64-unit reach of melee attacks, within which a monster
  also notices a player behind it. Source: `MELEERANGE`.
* **Move direction.** One of the eight directions a monster walks in.
  Source: `movedir`.
* **Move count.** Steps a monster keeps its move direction before choosing
  again. Source: `movecount`.
* **Drop-off.** A floor drop of more than 24 units, which walking monsters
  refuse to step off. Source: `dropoffz`, `MF_DROPOFF`; DECORATE: `DROPOFF`.
* **Missile chance.** How likely a chasing monster is to start its missile
  attack; it falls with distance. Source: `P_CheckMissileRange`; DECORATE:
  `MinMissileChance`, `MISSILEMORE`.
* **Missile range.** The 2048-unit reach of hitscan attacks. Source:
  `MISSILERANGE`.
* **Just attacked.** Marks a monster that started a missile attack, so its
  next `Chase` moves instead of attacking. Source: `MF_JUSTATTACKED`.
* **Just hit.** Marks a monster that entered its pain state, so its next
  missile range check attacks at once. Source: `MF_JUSTHIT`.
* **Momentum.** An actor's movement per tic along x, y and z. Source:
  `momx`, `momy`, `momz`; ZDoom: velocity.
* **Inflictor.** What deals damage directly: the attacker itself, or the
  missile it fired. Thrust pushes away from it. Source: `inflictor` in
  `P_DamageMobj`.
* **Wipe.** The transition between game screens; Doom's only wipe is the
  melt, in which the old screen's columns slide down to reveal the new one.
  Source: `wipe_StartScreen`, `wipe_doMelt`; community: screen melt.
* **Fuzz.** How shadow actors such as the spectre, and an invisible
  player's weapon, are drawn: the scene behind them, shifted a pixel up or
  down and darkened. Source: `R_DrawFuzzColumn`; community: fuzz effect.
* **Fixed colormap.** One COLORMAP row the whole view takes whatever its
  light: the inverse greys of invulnerability, or the near full brightness
  of light amplification. Source: `fixedcolormap`.
* **Lookstrafe.** A source port option that sends horizontal mouse motion
  to side movement even when the strafe key is released. Source: UZDoom
  `lookstrafe`.
* **Show messages.** Whether game messages appear, switched with F8; the
  switch's own report shows either way. Source: `showMessages`,
  `M_ChangeMessages`.
* **Gamma correction.** One of five brightening levels for the palette,
  stepped with F11 or under Options > Display. Source: `usegamma`.
* **View palette.** The PLAYPAL palette the whole screen is drawn with:
  0 normally, red for damage, gold for pickups, green for the radiation
  suit. Source: `ST_doPaletteStuff`.
* **Palette translation.** Maps source palette indices to other indices so
  art can change colour while retaining its shading. Doom uses this for
  player colours in `R_InitTranslationTables`. ID24 lets WADs bring their own
  as `translation` lumps.
* **Bonus count.** The player's recent pickups, 6 per item, fading by one
  per tic; it tints the view gold. Source: `bonuscount`.
* **Damage count.** The player's recent damage, at most 100, fading by one
  per tic; it reddens the view. Source: `damagecount`.
* **Attacker.** The monster that last hurt the player, which the status
  bar face looks toward. Source: `attacker` in `player_t`.
* **God mode.** A cheat, typed as `IDDQD`, under which the player takes no
  damage. Source: `CF_GODMODE`; community: god mode, degreelessness mode.
* **All weapons cheat.** `IDFA` gives every weapon, full ammunition and
  blue armor; `IDKFA` also gives every key. Source: `cheat_ammonokey`,
  `cheat_ammo`; community: IDFA, IDKFA.
* **No clipping.** A cheat, typed as `IDCLIP` or `IDSPISPOPD`, under which
  the player walks through walls and things. Source: `CF_NOCLIP`;
  community: noclip. Not the [free-flight camera](#redlink-terms).
* **Choppers cheat.** `IDCHOPPERS` gives the chainsaw and sets
  invulnerability to true, which lasts a single tic. Source:
  `cheat_choppers`.
* **Position cheat.** `IDMYPOS` shows the player's binary angle and
  fixed-point position in hex. Source: `cheat_mypos`.
* **Power-up cheat.** `IDBEHOLD` prompts for a letter; `V`, `S`, `I`, `R`,
  `A` or `L` then gives that power, or leaves a held one a tic to run out.
  Berserk is taken away at once and the computer map stays. Source:
  `cheat_powerup`; community: IDBEHOLD.
* **Music cheat.** `IDMUS` and two digits select classic music by numeric
  identifier, or report an invalid selection. Commercial values `01`–`35`
  cover the Doom II tracks, while episodic values use the original episode/map
  arithmetic and special values `41`–`45` alias `INTER`, `INTRO`, `BUNNY`,
  `VICTOR` and `INTROA`. Redlink rejects invalid values safely. Source:
  `cheat_mus`, `mus_*`; community: IDMUS.
* **Map cheat.** `IDDT`, typed on the automap, shows every line and then
  every thing as a triangle. Source: `cheat_amap`, `cheating`; community:
  IDDT.
* **Computer area map.** The power-up that shows the lines not yet seen in
  grey. Source: `pw_allmap`.
* **Automap crosshair.** The grey point at the centre of the automap view.
  Source: `AM_drawCrosshair`.
* **Status bar face.** The player's face in the status bar, bloodier as
  health drops, looking toward the attacker, grinning at a new weapon and
  raging while attack is held. Source: `ST_updateFaceWidget`; community:
  Doomguy's face, mugshot.
* **Fullscreen HUD.** The health, armor, ammo and keys drawn over a view that
  fills the screen, in place of the status bar. Community: fullscreen HUD.
* **Splash damage.** Damage an explosion deals to every shootable body in
  sight around it, less with distance. Source: `P_RadiusAttack`; community:
  splash damage.
* **Skull fly.** A lost soul's charge: it flies at the target at 20 units
  per tic without slowing until it rams something. Source: `MF_SKULLFLY`,
  `A_SkullAttack`.
* **Boss death.** What the death of a map's last boss of a class starts on
  the maps that expect it, such as E1M8's floor lowering once both barons
  die. Source: `A_BossDeath`.
* **Boss action.** What a WAD makes the death of a map's last thing of a
  kind start instead: any line special with a tag. Source: the UMAPINFO
  specification's `bossaction`; community: boss action.
* **Boss brain.** The brain on Doom II's MAP30 that flinches when hurt and,
  when it dies, fills its room with explosions until the level ends. Source:
  `MT_BOSSBRAIN`; community: boss brain.
* **Brain explosion.** A falling burst from the boss brain's death that
  starts the next one beside it. Source: `MT_ROCKET` in its
  `S_BRAINEXPLODE` states, `A_BrainScream`, `A_BrainExplode`.
* **Boss spit.** The eye that, once awake, spits spawn shots at the boss
  brain's targets in turn. Source: `MT_BOSSSPIT`, `A_BrainSpit`.
* **Boss target.** An invisible spot the boss brain's spawn shots fly to.
  Source: `MT_BOSSTARGET`.
* **Spawn shot.** The cube a boss spit fires, which flies to its target and
  brings a random monster there. Source: `MT_SPAWNSHOT`, `A_SpawnFly`;
  community: spawn cube.
* **Spawn fire.** The teleport fog where a spawn shot brings its monster.
  Source: `MT_SPAWNFIRE`.
* **Teleport fog.** The green flash where something teleports or a monster
  rises again on Nightmare. Source: `MT_TFOG`.
* **Shooter.** The player or actor that fired a missile, which the missile
  passes through. Source: a missile's `target`.
* **Tracer (seeker missile).** A missile that steers toward its target as
  it flies, such as the revenant's. Source: `tracer`, `A_Tracer`; DECORATE:
  `RevenantTracer`.
* **Long melee.** Holding the missile attack within a distance to fight in
  melee, as the revenant does. Source: the `MT_UNDEAD` check in
  `P_CheckMissileRange`; MBF21: `LONGMELEE`; DECORATE: `MeleeThreshold`.
* **Short missile range.** Holding the missile attack beyond a distance, as
  the arch-vile does. Source: the `MT_VILE` check in `P_CheckMissileRange`;
  MBF21: `SHORTMRANGE`; DECORATE: `MaxTargetRange`.
* **Raise.** A corpse standing up again at its spot with full health, as the
  arch-vile does. Source: `raisestate`, `A_VileChase`.
* **Noise alert.** The player's attack waking monsters that hear it: the
  noise floods through open two-sided lines and crosses at most one line that
  blocks sound. Source: `P_NoiseAlert`.
* **Sound target.** Who a sector's monsters last heard attacking. Source:
  `soundtarget`.
* **Sound-blocking line.** A linedef flagged to block sound, flag 64; noise
  crosses only one. Source: `ML_SOUNDBLOCK`.
* **Ambush (deaf).** A monster that noise alone does not wake; it must also
  see the player. Map thing flag 8. Source: `MTF_AMBUSH`, `MF_AMBUSH`;
  community: deaf.
* **Threshold.** `Chase` calls a monster keeps the target that last hurt
  it before more damage may switch its target. Source: `threshold`,
  `BASETHRESHOLD`.
* **Infighting.** Monsters fighting each other after one hurts another.
  Doom Wiki usage.
* **Reaction time.** Tics a woken monster waits before it may attack. Source:
  `reactiontime`; DECORATE: `ReactionTime`.
* **Fast monsters.** On Nightmare or with `--fast`, states marked fast last
  half as long, some missiles fly faster, and monsters can fire more often. Source: `fastparm`;
  DECORATE: `Fast` state flag, `FastSpeed`.
* **Nightmare respawn.** A monster corpse rising again at its map spot on
  Nightmare or with `--respawn`. Source: `respawnmonsters`, `P_NightmareRespawn`.
* **Level time.** Tics since the level started. Source: `leveltime`.
* **XDeath (gib).** The death used when damage takes health far below zero.
  Source: `xdeathstate`; DECORATE: `XDeath`; community: gibbing.
* **Crush (gibs).** The pool of remains a corpse becomes when a moving
  sector leaves it too little room. Source: `S_GIBS` in `PIT_ChangeSector`;
  DECORATE: `Crush`.
* **Ghost monster.** A monster an arch-vile raised from gibs. The original
  restores only the height the death quartered, so it rises with no radius
  or height: hitscans pass through it, while projectiles and splash still
  hurt it. Community: ghost monster; Boom: `comp_vile`.
* **Infinitely tall things.** The original's rule that solid things block
  walking and flying bodies whatever their heights; only missiles pass over
  or under them. Source: `PIT_CheckThing`; community: infinitely tall
  actors.
* **Wall sliding.** How a blocked body keeps moving along a wall: the
  original traces from the leading corners of its box and keeps the rest
  of the move along the nearest wall. Source: `P_SlideMove`.
* **Drop item.** The pickup a monster leaves when killed. DECORATE: `DropItem`.
  The item is marked dropped; a dropped clip holds half the ammo. Source:
  `MF_DROPPED`; DECORATE: `DROPPED`.

## Maps

* **Map.** One level, stored as a marker lump (`E1M1`, `MAP01`) followed by
  its map lumps. Doom Wiki usage.
* **Map unit.** The distance unit of map coordinates; the player is 56 units
  tall. Doom Wiki usage.
* **Vertex.** A point that linedefs connect. Source: `vertex_t`; lump
  `VERTEXES`.
* **Linedef (line).** A line between two vertices with flags, a line special
  and a tag. Source: `line_t`, `maplinedef_t`; lump `LINEDEFS`.
* **One-sided and two-sided lines.** A one-sided line has only a front
  sidedef and blocks; a two-sided line joins two sectors. Source:
  `ML_TWOSIDED`.
* **Opening.** The vertical gap through a two-sided line, from the higher of
  its two floors to the lower of its two ceilings. Source: `openbottom`,
  `opentop`, `P_LineOpening`.
* **Line flags.** Linedef flags such as blocking (blocks everything),
  block monsters and secret (drawn one-sided on the automap; monsters do not
  open its door). Source: `ML_BLOCKING`, `ML_BLOCKMONSTERS`, `ML_SECRET`.
* **Sidedef.** One side of a linedef: texture offsets, upper, lower and
  middle textures, and the sector it faces. The front (right) side is
  required, the back (left) side optional. Source: `side_t`, `mapsidedef_t`;
  lump `SIDEDEFS`.
* **Sector.** An area with floor and ceiling heights, flats, light level, a
  sector special and a tag. Source: `sector_t`; lump `SECTORS`.
* **Line special (linedef type, action).** The action number on a linedef
  and what activates it: walk over (`W`), switch or use (`S`), shoot (`G`) or
  manual door (`D`), once (`1`) or repeatable (`R`), as in `W1` and `SR`.
  Source: `special`; Doom Wiki: linedef type.
* **Sector special (sector type).** A sector's damage, light or secret
  effect. Source: `special` in `sector_t`; Doom Wiki: sector type.
* **Secret sector.** A sector of type 9; standing on its floor counts it
  once toward the intermission's secret tally. Source: `secretcount`,
  `totalsecret`.
* **Episode map.** The map of a Doom episode behind the intermission, with
  its animations, a splat on each finished level and the "you are here"
  pointer at the next. Source: `WIMAP0` to `WIMAP2`, `lnodes`,
  `WI_drawShowNextLoc`.
* **Map exit.** Leaving a level by its normal or secret exit; the map left
  and the exit taken decide the next map and whether a finale comes first.
  Source: `G_ExitLevel`, `G_SecretExitLevel`, `G_DoCompleted`.
* **Intermission background.** The full-screen picture behind the tallies or a
  finale: `INTERPIC`, an episode map, or `BOSSBACK` behind the cast call.
  Source: `wi_stuff.c`, "background (map of levels)".
* **Intermission.** The screens between two levels: the tallies, then the
  next location. Source: `GS_INTERMISSION`, `wi_stuff.c`.
* **Finale.** The screens after an episode or a Doom II map group: the
  finale text, then the end art or the cast call. Source: `GS_FINALE`,
  `f_finale.c`.
* **Par time.** The target time the intermission shows beside the level
  time; Doom's fourth episode has none. Source: `pars`, `cpars`,
  `wminfo.partime`.
* **Timed door.** A door sector that runs itself: type 10 closes 30
  seconds into the level, type 14 opens after five minutes. Source:
  `P_SpawnDoorCloseIn30`, `P_SpawnDoorRaiseIn5Mins`.
* **Tag.** The number linking a line special to the sectors it affects.
  Source: `tag`.
* **Seg.** A part of a linedef on one side, made by the node builder. Source:
  `seg_t`; lump `SEGS`.
* **Subsector.** A convex region bounded by segs; the BSP tree's leaves.
  Source: `subsector_t`; lump `SSECTORS`.
* **Node (BSP node).** A partition line splitting space into two children,
  with their bounding boxes; together the nodes form the BSP tree. Source:
  `node_t`; lump `NODES`.
* **Node builder.** The tool that builds segs, subsectors and nodes from a
  map. Doom Wiki usage.
* **GL nodes.** Nodes whose subsectors are closed polygons, with extra
  segs (minisegs) along edges no linedef covers, built for polygon
  renderers. Source: glBSP; lumps `GL_VERT`, `GL_SEGS`, `GL_SSECT`,
  `GL_NODES`.
* **Blockmap.** A grid of 128-unit blocks listing the linedefs in each, used
  for collision. Source: `BLOCKMAP`.
* **Blocklinks.** The things filed under the blockmap block their center is
  in, so a movement check looks only at nearby blocks. Source: `blocklinks`,
  `P_SetThingPosition`.
* **Teleport destination.** The thing (editor number 14) a teleporter line
  sends actors to, found in a sector carrying the line's tag. Source:
  `MT_TELEPORTMAN`; DECORATE: `TeleportDest`.
* **Silent teleport.** A Boom teleport without fog, sound or pause, which
  keeps the height above the floor and turns the momentum with the body.
  A line-to-line teleport is a silent one that leads to another linedef.
  Source: `EV_SilentTeleport`, `EV_SilentLineTeleport`; community: silent
  teleporter, silent line teleporter.
* **Telefrag.** The kill of whatever stands where a body teleports: the
  player always telefrags, monsters only on MAP30 or, from MBF on, only out of boss cubes. Source: `PIT_StompThing`;
  community: telefrag.
* **Voodoo doll.** The body left at each start of a player but the last,
  which crosses lines and takes damage for the player. Boom maps push them
  along conveyors as timers. Source: `P_SpawnPlayer`; community: voodoo doll.
* **REJECT.** A sector-to-sector table that marks pairs that can never see
  each other, used to skip sight checks. Source: `REJECT`.

## Textures and flats

* **Patch.** A column-based picture used for walls, sprites and menus.
  Source: `patch_t`; lump `PNAMES` lists the wall patches.
* **Texture (wall texture).** A wall picture composed of patches. Source:
  `TEXTURE1`, `TEXTURE2`.
* **Flat.** A 64 by 64 floor or ceiling picture between `F_START` and
  `F_END`. Doom Wiki usage.
* **Sky.** The ceiling flat `F_SKY1` drawn as the level's sky texture.
  Source: `skyflatnum`.
* **Stretched sky.** A sky drawn taller than its texture, to cover more of
  the view. Community term.
* **Dynamic sky.** A sky placement that shows the bottom 128 rows of a taller
  sky texture where a classic sky lies, and the rest above. Source port term:
  Helion's "Dynamic" sky render mode.
* **Color blind filter.** A change of the palette's colours that keeps apart
  what a colour blind player confuses. Community term.
* **Mouselook.** Looking up and down with the mouse. Community term, also
  free look.
* **Hall of mirrors (HOM).** The smeared picture left where the map draws
  nothing, as on a wall without a texture: the earlier frames show through.
  Doom Wiki usage; code: `HallOfMirrors`.

## Simulation

* **Thinker.** Anything updated once per tic, such as an actor or a moving
  floor. Source: `thinker_t`.
* **Tic command.** The player's intent for one tic: forward move, side
  move, turn and buttons, built from the held keys. Source: `ticcmd_t`,
  `G_BuildTiccmd`.
* **Weapon bob.** The sway of a ready weapon while the player moves, by up
  to 16 units on a 64-tic cycle. Source: `A_WeaponReady`.
* **View bob.** The rise and fall of a grounded player's view while moving,
  by up to 8 units on a 20-tic cycle. Source: `bob`, `MAXBOB`,
  `P_CalcHeight`.
* **View height.** The eye's height above the feet, 41 units standing. A
  landing squat or a step up lowers it, and its change speeds up each tic
  until it is back at 41. Source: `viewheight`, `deltaviewheight`,
  `P_CalcHeight`.
* **Slow turn.** The reduced turn speed for the first tics a turn key is
  held, so a tap turns a small angle. Source: `SLOWTURNTICS`.
* **Always run.** A preference that inverts the run key, so the player runs
  unless it is held. Source: `G_BuildTiccmd` (`speed = alwaysrun ^ run key`).
* **Random number.** A gameplay byte from 0 to 255, drawn from one fixed
  sequence for each new game. Redlink counts the numbers drawn, as the
  original keeps the position of the next one. Source: `P_Random`,
  `prndindex`.
* **Quirk.** A behaviour of the original, or of a port, that looks like a
  mistake but is kept because maps and players rely on it. Community usage,
  as in "compatibility quirks"; the Doom Wiki lists many as engine bugs.
  Code: `// QUIRK:` comments.
* **World.** One running level with its thinkers and its player, advanced
  together tic by tic, and paused as a whole. Helion: `World`; the original
  keeps this state in globals that `P_Ticker` advances. Code: `World`.
* **Mover.** A thinker that moves a sector's floor or ceiling: a door,
  lift (platform), moving floor, moving ceiling, crusher or elevator. Source:
  `vldoor_t`, `plat_t`, `floormove_t`, `ceiling_t`; ZDoom: `DMover`.
* **Friction.** How much of its momentum a body on the floor loses each tic. Boom's
  line 223 makes a floor *ice*, which takes less, or *mud*, which takes more; both
  make it harder to push off. Source: `P_SpawnFriction`, `P_GetFriction`.
* **Scroller.** What a line moves for as long as the level runs: the texture of
  a wall, floor or ceiling, or the bodies on a floor. A *displacement*
  scroller moves only while its *control sector* does, and an *accelerative*
  one changes its speed by that. Source: Boom's `T_Scroll` and reference.
* **Light transfer.** A line that lights a floor or ceiling by another sector than
  its own. Source: Boom's `floorlightsec`, `ceilinglightsec`; ZDoom:
  `Transfer_FloorLight`.
* **Sky transfer.** A line that gives sectors a sky other than the map's. Source:
  MBF's lines 271 and 272; ZDoom: `Static_Init`.
* **Deep water.** A second floor and ceiling inside a sector, those of its
  *control sector*. What lies below that floor is under water. Source: Boom's
  line 242, `heightsec`; ZDoom: `Transfer_Heights`. Code: `DeepWater`.
* **Translucent.** Drawn mixed with what lies behind it, unlike a masked texture,
  whose texels either cover it or don't, and unlike *fuzz*. Source: Boom's
  `tranmap`, `MF_TRANSLUCENT`.
* **Pusher.** What moves the bodies near it for as long as the level runs: *wind*, a
  *current* on the floor, or a *point* that pushes them away or pulls them near.
  Source: Boom's `pusher_t`, `T_Pusher`; ZDoom: `DPusher`.
* **Carry.** What a floor does to the bodies on it when it moves them along
  like a conveyor belt. Source: `sc_carry` in Boom's `T_Scroll`.
* **Elevator.** A mover that moves a sector's floor and ceiling together, so
  the room travels. Source: Boom's `elevator_t`, `EV_DoElevator`.
* **Saved game (savegame, save).** A level in progress kept in a file, to
  play on from later. Source: `G_DoSaveGame`, `G_DoLoadGame`.
* **Quicksave, quickload.** Saving and loading with one key, without the
  menus. Source: `M_QuickSave`, `M_QuickLoad`.

## Resources

* **IWAD.** The base game archive, such as `DOOM2.WAD`, that every other
  archive (PWAD) adds to or overrides. Source: `D_IdentifyVersion`.
* **IWAD identification.** Recognizing which edition an IWAD is: by the
  checksum of a known release, then its file name, then its contents.

* **PWAD.** An add-on archive whose lumps add to the IWAD's or replace them.
  Source: `W_AddFile`; the archive's first four bytes are `PWAD`.
* **Lump.** One named entry of a WAD, with a name of at most eight characters.
  When several share a name, the last one counts. Source: `lumpinfo_t`,
  `W_CheckNumForName`.
* **Marker.** An empty lump that names a map or bounds a group of lumps, such as
  `F_START` and `F_END`. Doom Wiki usage.
* **PLAYPAL.** The lump with the 14 palettes; see view palette. Source:
  `I_SetPalette`.
* **Colormap.** The `COLORMAP` lump's tables of palette indices, 32 for light
  from bright to dark, one for invulnerability and one unused. Source:
  `colormaps`. Under Boom rules a WAD may bring more between `C_START` and
  `C_END`, which deep water names; Boom's own is `WATERMAP`.
* **PNAMES.** The lump that lists the patches wall textures are made of. Source:
  `R_InitTextures`.

## Mod formats and scripting

* **DeHackEd (DEHACKED).** A patch format that changes the original's actors,
  states, weapons and texts by number. BEX is Boom's extension of it; MBF21
  and ID24 extend it further. Doom Wiki usage.
* **MBF21 flags.** The second word of flags that MBF21 gives things, mostly
  for rules the original keeps for one class, such as bosses. Source: the
  `MBF21 Bits` field of its specification. Weapons have some of their own.
  Code: `Mbf21Flags`, `WeaponFlags`.
* **UMAPINFO.** A lump that describes maps, their order and their
  intermissions, shared by several source ports. Doom Wiki usage.
* **GAMECONF.** ID24's lump in which a WAD names its main game, the WADs it
  needs and the feature set it was made for. Source: the ID24 specification.
  Code: `GameConf`.
* **Compatibility level.** The engine or standard whose rules a WAD was made
  for. Players and ports of PrBoom's line shorten it to complevel and number
  the levels, such as 9 for Boom and 21 for MBF21; ID24 has no number. Lump:
  `COMPLVL`. Code: `CompatLevel`.
* **UDMF.** The Universal Doom Map Format, which stores a map as text with
  named fields. Doom Wiki usage.
* **ACS.** The Action Code Script language for map scripts, introduced by
  Hexen and extended by ZDoom. Ports run its compiled bytecode. ZDoom usage.
* **DECORATE.** ZDoom's text format for defining actor classes. ZDoom usage.
* **ZScript.** ZDoom's object-oriented scripting language, the successor of
  DECORATE. ZDoom usage.

## Status bar

* **Status bar.** The panel along the bottom of the view with the ammo, health,
  arms, face, armor and keys. Source: `st_stuff.c`; lump `STBAR`.
* **Ready ammo.** The large number of rounds for the ready weapon. Source:
  `w_ready`.
* **Arms.** The numbers 2 to 7 that light up for each weapon owned. Source:
  `w_arms`; lump `STARMS`.
* **Key boxes.** The three places that show the keys carried. Source:
  `w_keyboxes`; lumps `STKEYS0` to `STKEYS5`.
* **Ammo counts.** The small table of rounds held and their maximum for the
  four ammo types. Source: `w_ammo`, `w_maxammo`.
* **Font.** The small letters of messages and menu prompts. Source: `hu_font`;
  lumps `STCFN033` to `STCFN095`.

See also status bar face and fullscreen HUD under [Monster
behavior](#monster-behavior).

## Menus

* **Menu.** One page of items the player moves through. Source: `menu_t`.
* **Menu item.** One row of a menu, chosen or slid with a key. Source:
  `menuitem_t`.
* **Skull cursor.** The blinking skull beside the selected item. Source:
  `whichSkull`; lumps `M_SKULL1` and `M_SKULL2`.
* **Slider (thermometer).** The bar that shows a setting's value, such as the
  volume. Source: `M_DrawThermo`; lumps `M_THERML`,
  `M_THERMM`, `M_THERMR` and `M_THERMO`.
* **Prompt.** A question over the screen that waits for Y or N, or any key.
  Source: `messageToPrint`, `M_StartMessage`.
* **Skill.** The difficulty chosen for a new game, from "I'm Too Young To Die"
  to "Nightmare!". Source: `skill_t`, `NewDef`.
* **Episode.** A group of nine maps in Doom, chosen before the skill; in
  `UMAPINFO`, any map that the New Game menu can start on. Source:
  `gameepisode`, `EpiDef`.

## Sound

* **Listener.** The viewpoint used to calculate audible distance and stereo
  separation. Source: `S_AdjustSoundParams`.
* **Sound origin.** The position or object from which a sound plays.
  Source: `S_StartSound` and `S_StopSound`.
* **Sound priority.** Which sound keeps a channel when every channel is
  busy. Source: the `priority` of `sfxinfo_t` and `S_getChannel`.
* **Pitch.** The playback-rate adjustment of a sound effect. Source:
  `S_StartSound` and its pitch argument to `I_StartSound`.

* **Sound effect.** A sound triggered by a game or menu event. Doom uses
  the `DS` prefix for digital effects and `DP` for PC speaker effects. An
  actor's are its sight, attack, pain, death and active sounds. Do not call
  them cues.
  Source: `S_StartSound` and Chocolate Doom's `GetSfxLumpName`.
* **DMX sound.** A digital sound effect in the format used by the DMX
  sound library. Its header gives the sample rate and the length of the
  padded unsigned 8-bit mono data. Source: Chocolate Doom's
  [`CacheSFX`](https://github.com/chocolate-doom/chocolate-doom/blob/master/src/i_sdlsound.c).
* **MUS score.** Music stored as a MUS header, instrument patch list, and
  typed event stream. Source: [MUS Format](https://moddingwiki.shikadi.net/wiki/MUS_Format).
* **GENMIDI bank.** The 128 melodic and 47 percussion OPL instrument records
  and their names in the `GENMIDI` lump. Source: `genmidi_instr_t` and
  `genmidi_voice_t` in Chocolate Doom's `i_oplmusic.c`.

* **Standard MIDI File.** A MIDI score with a header and one or more tracks
  containing delta-timed events. Source: MIDI Association Standard MIDI Files
  specification. Code: `MidiScore`.

## Text

* **Source name.** The original's identifier for a game string, such as
  `GOTARMOR` or `NIGHTMARE`, under which a `LANGUAGE` lump overrides it.
  Source: `d_englsh.h`.
* **Game mission.** Which game an IWAD holds, as its strings and finales
  differ: Doom, Doom II, TNT or Plutonia. Source: `gamemission` (`doom`,
  `doom2`, `pack_tnt`, `pack_plut`).
* **Map title.** A map's name with its level prefix, as the automap shows
  it: `E1M1: Hangar`, or `level 1: entryway` in Doom II, TNT and Plutonia.
  Source: `HUSTR_*`, `THUSTR_*`, `PHUSTR_*` and `mapnames` in `hu_stuff.c`.
* **Finale text.** The story text typed out over a flat after an episode, or
  between Doom II's map groups. Source: `E1TEXT` to `E4TEXT`, `C1TEXT` to
  `C6TEXT`, `T1TEXT` to `T6TEXT`, `P1TEXT` to `P6TEXT`; `f_finale.c`.
* **Bunny scroll.** The end of Doom's third episode: the art scrolls
  sideways to a second picture, then "THE END" is spelled out. Source:
  `PFUB1`, `PFUB2`, `END0` to `END6`; `F_BunnyScroll`.
* **Cast call.** Doom II's closing roll of monsters, each named under its
  picture. Source: `CC_*`, `F_StartCast`.
* **DEMOLOOP.** ID24's lump that lists the pages of the title screen and the
  demos between them. Source: the ID24 specification. Code: `DemoLoopPage`.
* **Finale lump.** ID24's lump that defines an ending of a WAD's own: a
  picture, a bunny scroll or a cast call. `endfinale` in `UMAPINFO` names it.
  Source: the ID24 specification. Code: `FinaleDefinition`.
* **Interlevel lump.** ID24's lump that defines a page of the intermission: a background, a song and animations, each shown under its own conditions. `exitanim` in `UMAPINFO` names the one behind the tallies, `enteranim` the one behind the next location. Source: the ID24 specification. Code: `InterlevelDefinition`.
* **Weapon carousel.** The player's weapons side by side, which a status bar of a WAD shows while the player changes from one to another. Source: `carousel` in the `SBARDEF` specification.
* **Minimap.** A small automap that follows the player, in a status bar of a WAD. Source: `minimap` in the `SBARDEF` specification.
* **SBARDEF.** ID24's lump that defines status bars and fullscreen HUDs as
  trees of elements, such as pictures and numbers. Source: the ID24
  specification and the community's version 1.2.0 of the lump. Code:
  `StatusBars`.
* **Quit message.** The line the quit confirmation picks to plead with the
  player. Source: `endmsg` in `dstrings.c`; named `QUITMSG1` to `QUITMSG14`
  in the community `LANGUAGE` convention.
* **Quit sound.** The sound a confirmed quit plays, one of eight picked by the
  menu's tic count. Source: `quitsounds` and `quitsounds2` in `m_menu.c`.
* **Help screen.** A full-screen picture shown by the main menu's Read This
  item and by F1. Source: lumps `HELP`, `HELP1`, `HELP2`;
  `M_DrawReadThis1`.
* **Title screen.** The pages the game cycles through before a game starts,
  such as `TITLEPIC` and `CREDIT`; the original plays its demos between
  them. Any key opens the menu. Source: `GS_DEMOSCREEN`, `D_PageTicker`,
  `D_DoAdvanceDemo`.
* **Pillarbox.** The black bars beside a 320 by 200 page centred on a wide
  screen, as Helion draws full-screen pictures. Community term.
* **Detail level.** High or low detail, toggled by F5.
  Redlink reports the level but always draws at full detail. Source:
  `detailLevel`, `M_ChangeDetail`.

## Redlink terms

Redlink's own concepts, with no classic or community name. Each entry names
where it lives.

* **Actor arena.** The storage of a level's live actors: slots that a
  removed actor frees for a later one, with ids that carry a generation so an
  old id never names the new actor, and the blockmap blocks each actor is
  linked to. "Arena" is the usual Rust name for such storage. Code:
  `ActorArena`.
* **Compatibility profile.** The rules a map runs under: its game family,
  compatibility level and compatibility flags. Code: `CompatibilityProfile`.
* **Compatibility flag.** One switchable classic quirk, named for the quirk
  and documented in [Compatibility flags](compatibility/flags.md). Where Boom
  has a `comp_*` option for it, the entry names it.
* **Debug menu.** The in-game F12 menu of developer switches and
  compatibility flags. Code: `crates/ui/src/debug_menu.rs`.
* **Developer tools.** Tools for developing Redlink rather than for playing:
  reports, measurements and the view snapshot. They live only in
  `redlink-devtools`, behind the app's optional `devtools` feature.
* **Free-standing line.** A linedef in a group joined at its vertices that
  has no one-sided line and doesn't name the sector around it, as in fake
  force fields. Code: `FreeStandingLines`.
* **Free-flight camera.** A developer camera that flies through walls with
  no player body. Not the classic no clipping cheat.
* **IWAD profile.** Redlink's per-edition record of an identified IWAD: its
  game mission, map naming, title pages and missing weapons. Code:
  `IwadProfile`.
* **Language data.** The original strings by source name: one common file
  and one per game mission. A game finds only its mission's strings and the
  common ones.
* **Loose thing.** An item or a decoration of the map that a floor may carry,
  or an item that a patch lets act or end, so an actor stands for it from the
  start of the level. All others stay map things, which never move. Code:
  `RuntimeLevel::thing_is_loose`.
* **Map data.** A map's lumps decoded into plain records, listed in the
  order the lumps list them: what the engine builds a level from. Code:
  `MapData` in `redlink-definitions`.
* **Scene cluster.** A run of one material's scene triangles within one map
  cell, culled as a whole. Code: `SceneCluster`.
* **Seen sector.** The copy of a sector with deep water that the scene mesh
  draws in its place. Its plane heights, flats and light follow where the eye
  is in the water, while the sector itself stays as it is in play. Code:
  `DeepWater`.
* **View coverage.** Whether surfaces of the map cover every pixel of a world
  view. A developer tool reports the uncovered pixels, where the original
  shows a hall of mirrors. Code: `ViewCoverageRun`.
* **View snapshot.** One view of a map rendered without a window and written
  to a PNG, a developer tool.
