# Actor architecture

This document describes how Redlink defines actors and how they behave: the monsters, barrels, missiles, effects and the
player's weapon. Terms follow the [glossary](../glossary.md). Sounds are checked in [Audio
parity](../audio-parity.md).

## Module ownership

What actors are and what they do are apart:

* The [actor records](../../crates/engine/src/level/runtime/actor/mod.rs) belong to the level: each actor's state, their
  storage, and how to find, add, move and remove them.
* The [actor rules](../../crates/engine/src/actors/mod.rs) hold the behavior: the action functions, movement, damage and
  the player's attacks, which share the combat helpers.

The rules change the level through its operations. An actor's position and radius are private to its record, because the
blockmap links must change with them. See the [order of the engine's modules](crates.md#order-of-the-engines-modules).

DeHackEd patches change the definitions before a level gets them, so these rules never see a patch. A future ZScript
integration can resolve actors through their IDs in the level and run scripts from the actor rules.

## Definitions

[`GameDefinitions`](../../crates/definitions/src/game_definitions/mod.rs) in `redlink-definitions` holds the original's
numbered tables; action function behavior lives in the engine. The tables are read from the files in
[`crates/definitions/data/`](../../crates/definitions/data/states.txt), whose origin has [a record of its
own](../licensing/original-tables.md). Every build holds them, because unpatched play has no other actors. DeHackEd
patches use the same numbers. The tables hold:

* **Properties** of each actor class: editor number (none for actors spawned only at runtime, such as missiles), health,
  radius, height, speed, mass, missile damage, pain chance, reaction time, drop item, sounds, the classic flags and the
  [MBF21 flags](../glossary.md#mod-formats-and-scripting), which hold the rules that the original keeps for one class.
* **States:** a sprite and frame, a duration in tics with `-1` lasting forever, brightness, an optional action function
  and the state that follows.
* **First states** of each class under the state labels `Spawn`, `See`, `Melee`, `Missile`, `Pain`, `Death`, `XDeath`,
  `Raise`, `Heal` (the arch-vile's pose while it raises a corpse) and `Crush` (the gibs). An absent label means the actor
  has no such behavior.
* **Weapons:** ammo type, ammo use and the first states under `Select`, `Deselect`, `Ready`, `Fire` and `Flash`. A flash
  ends in a state that turns its light off, `S_LIGHTDONE`. The `Spawn` state of a weapon's class is the pickup picture.

An actor or weapon is in a numbered state, and the state names the one that follows. Its class only says where each
label starts, so classes can share states. A state does not know its label. `GameDefinitions::label` searches for it,
for reports, tests and the weapon a dead player lowers. Rules that name one state, such as the gibs or the puff of a
punch, use the constants of `StateId`, as the original does. The pictures to load are found by following every state a
class can reach.

A level is started with its definitions, and every rule, actor and weapon looks things up in those, never in the
built-in ones. They are `&'static`: a patched set is built once at startup and stays until the program ends, so a state
can hand out names and sounds without copying them or counting references.

Action functions are the original ones, named as DEHACKED/BEX codepointers (`Look`, `Chase`, `PosAttack`, `TroopAttack`,
…). The engine implements them on shared routines (bullet attack, melee strike, missile launch), so their classic damage
and behavior stay exact. Those of MBF that a patch can give to any thing (`Spawn`, `Scratch`, `RandomJump`, …) read
their numbers from the state's `misc1` and `misc2`, and work under every compatibility level, as in Helion. A state that
a random jump reaches, or a thing that `Spawn` brings, counts among the class's own, so its pictures load with the
level. Those of MBF21 read theirs from the state's `StateArguments`, and share the same routines.

### Flags

`RuntimeActor::flags` are an actor's own, as `mobj->flags` in the original. The definition supplies the first ones when
the actor spawns, respawns or is raised, and rules and drawing read only the actor's. So a flag that changes in play
changes one actor, and aiming at a shadow follows the same flag as drawing one. A player's partial invisibility stays
the player's power. Whether an actor is solid is a flag too, but the code that spawns it chooses: effects never are.

## Actor identity and removal

An `ActorId` identifies one actor within the `RuntimeLevel` that created it. It pairs an arena
slot with a generation. Keep the whole ID when storing a target. Two actors can have the same
`ActorId::index()` at different times. Drop stored IDs when replacing the level, since another
level can issue the same slot and generation.

Removal takes effect immediately, even in the middle of an action. After removal, both
`RuntimeLevel::actor(id)` and `RuntimeLevel::remove_actor(id)` return `None`. Mutable lookup
also fails. The arena increments the generation before making the slot available again.
If the generation would overflow, the arena retires the slot.

For example, when a spawn shot arrives, `SpawnFly` removes the shot before spawning the
teleport fog and monster. The fog can occupy the shot's slot during that same call. A later
action in the same tic must look up its saved ID again and handle a missing actor. The old
shot ID cannot be used to change or remove the fog.

## Preparing for mod-defined behavior

These are design questions for future compatibility work. Definitions describe properties, states
and transitions. The engine executes actions and owns the lifetime of runtime actors.

DeHackEd, DECORATE and ZScript are all part of the
[long-term target](../compatibility/status.md#long-term-target). Keep whatever they can change, such as properties,
flags, states and action arguments, in definitions rather than in engine code that checks for a particular class.

* **DeHackEd** works this way already. The states are one numbered table that the classes point into, so a patch to a
  state that two actors share affects both, as in the original.
* **DECORATE:** resolve class names, inheritance, state labels and action names as definitions load.
  Exercise inheritance with a derived actor that overrides a property and redirects a state.
  Report an unresolved label with its source location. Execute resolved actions through the same
  engine routines as built-in actors.
* **Future ZScript:** any binding that stores an actor reference must respect
  [actor identity and removal](#actor-identity-and-removal). Resolve references on each use
  and invalidate them when the owning level ends.

### Fuzz and other flags on a single actor

Each actor has [its own flags](#flags), so one monster can be drawn as fuzz while others of its class are not. What is
still missing:

* The `skull_fly`, `ambush`, `dropped` and similar fields of `RuntimeActor` are the same kind of state and can join the
  flags when something needs to change them by name.
* Most pickups and decorations are map things without an actor, and `redlink-scene` always draws them plain. Fuzz alone
  does not justify an actor for every torch.

## Provenance

The numbered tables come from id Software's released source and PrBoom+; see [their
record](../licensing/original-tables.md). No code was copied; see [Source and asset
provenance](../engineering-standards.md#source-and-asset-provenance).

## Coverage

| Actor class | Editor number | Defined |
|---|---|---|
| `ZombieMan` | 3004 | Yes |
| `ShotgunGuy` | 9 | Yes |
| `ChaingunGuy` | 65 | Yes |
| `WolfensteinSS` | 84 | Yes |
| `DoomImp` | 3001 | Yes |
| `Demon` | 3002 | Yes |
| `Spectre` | 58 | Yes |
| `LostSoul` | 3006 | Yes |
| `Cacodemon` | 3005 | Yes |
| `PainElemental` | 71 | Yes |
| `HellKnight` | 69 | Yes |
| `BaronOfHell` | 3003 | Yes |
| `Revenant` | 66 | Yes |
| `Fatso` | 67 | Yes |
| `Arachnotron` | 68 | Yes |
| `Archvile` | 64 | Yes |
| `SpiderMastermind` | 7 | Yes |
| `Cyberdemon` | 16 | Yes |
| `CommanderKeen` | 72 | Yes |
| `BossBrain`, `BossSpit`, `BossTarget` | 88, 89, 87 | Yes |
| `ExplosiveBarrel` | 2035 | Yes |
| `DoomImpBall`, `CacodemonBall`, `BaronBall`, `Rocket`, `PlasmaBall`, `BfgBall`, `ArachnotronPlasma`, `FatShot`, `RevenantTracer`, `SpawnShot` | — | Yes |
| `BulletPuff`, `Blood`, `BfgExtra`, `RevenantTracerSmoke`, `ArchvileFire`, `BrainExplosion`, `SpawnFire`, `TeleportFog` | — | Yes |
| `Fist`, `Chainsaw`, `Pistol`, `Shotgun`, `SuperShotgun`, `Chaingun`, `RocketLauncher`, `PlasmaRifle`, `Bfg9000` | — | Yes |
| `DoomPlayer` (states for the cast call only) | — | Yes |

Pickups and decorations stay map things without a state, unless a floor may carry them; the table gives their pictures
and sizes. An item a monster drops is an actor with the states and size of its class.

A decoration is an actor like any other if its class is shootable, or if the states it spawns in run an action
function, end, or do not come back to the first (`GameDefinitions::is_static`). In the original's tables that is only
the dead lost soul, which vanishes after a few tics; a patch can make any decoration one. Killing an actor that has no
state to die in removes it, as in `P_KillMobj`.

An item that is shootable or has such states stays an item, but is a loose thing from the start of the level: its actor
goes through the states and gives what its current picture stands for, as in `P_TouchSpecialThing`. Dropped items do the
same. An item whose states end is gone.

What an item gives goes by its sprite, as in the original, unless a patch for ID24 gives it one of the fields
`Pickup item type`, `Pickup weapon type`, `Pickup ammo type` or `Pickup ammo category` (`ItemPickup`, `TouchedItem`). Then
the fields alone count, and an item can give several things at once. The message, sound and flash of `Pickup` fields
work for both. An item with `SPECIALSTAYSSINGLE` stays; a weapon or key that stays is taken only if the player lacks it.
Both rules follow Helion, as the specification leaves them open. So does the smaller amount for ammunition that a monster
dropped, whatever its category says.

How much ammunition there is comes from `AmmoDefinition`. What no patch sets follows from the clip by the original's
arithmetic: five clips in a box, two with a weapon, half of it if dropped.

Hitscan action functions name `BulletPuff` and `Blood` among the classes they spawn, so their pictures load with the
attacker or weapon. The engine spawns the actors of a map from these definitions.

## Runtime states

Each map-spawned monster with a definition holds its current state: the state's number and the tics left. On
spawn, a state with positive tics is shortened to `1 + random % tics` so monsters of one kind do not animate in step.
Every world tic, actors step before the sector movers, in the same fixed-step loop: tics count down, and at zero the
actor enters the state that follows. A state lasting forever (`-1`) holds; an actor that no state follows is removed.

When the level loads, the app resolves the rotations of every sprite frame shown by the states of each class present and
of the classes their action functions or the player's weapons spawn, such as missiles, bullet puffs and blood. It uses
the single rotation-0 picture where a frame has one, and matches lumps by name as `R_InitSpriteDefs` does, so the second
half of a name such as `SKELA2D8` gives frame D's rotation 8, mirrored. When WADs name the same rotation in different
lumps, the newest WAD's lump wins, and a frame that lacks a rotation shows another of its own. Each frame it draws every
live actor, including those spawned during play, with the frame of its current state. It picks the rotation from the
actor's current angle and position and lights it by its current sector, or at full brightness when the state is bright.
Things that lie still and have no actor turn the same way, by the angle their map gives them.
Positions are interpolated between the previous world tic and the current one, as sector planes are, so actors move
smoothly at any frame rate. Map pickups and decorations without actor states cycle the pictures of their spawn states in
the table, each bright as its state is in the original (`FF_FULLBRIGHT`), so lamps, torches, power-ups and the blinking
key frames glow in dark rooms.

On entering a state, the actor runs the state's action function; one that changes state runs the new state's action
function at once. A random jump that may fail can go back to a state without tics it already passed; one that always
goes there ends the run instead of never coming back. Every action function of these classes that acts on the world is
implemented. `Pain`, `Scream` and `XScream` only play a sound; `Metal`, `Hoof` and `BabyMetal` play a footstep and then
chase.

## Barrels

An explosive barrel is an actor, not a decoration, but no monster: it never wakes, does not count as a kill and stays on
the map without monsters. Bullets leave a puff on it instead of blood (`MF_NOBLOOD`). It bursts when its 20 health are
gone and deals the splash damage of `Explode` 12 to 15 tics later, which can set off other barrels. The blast counts as
the work of the attacker only if an earlier hit left the barrel standing, as in the original, where only a survivor
takes its attacker as its target. Monsters hurt by a barrel blown up in one hit, or crushed, turn on nobody, but are
still pushed.

## Waking

`Look` runs on each `Spawn` state a monster enters. It targets the live player when the monster has line of sight to it
and the player is in the front half of the monster's view, or behind it within melee range (64 units by the classic
approximate distance). It also targets the player when the monster's sector has heard the player attack, unless the
monster has the ambush flag (map thing flag 8) and no line of sight to the player. The monster then enters its `See`
state.

Starting an attack, as classic `P_FireWeapon` does, raises a noise alert (`P_NoiseAlert`). From the player's sector, the
noise floods through every two-sided line with an opening and marks each sector reached with the player as its sound
target. It crosses at most one line flagged to block sound. A sector's sound target lasts until the level restarts.

## Chasing

`Chase` runs on the `See` states. Each call counts the reaction time and the threshold down and turns the monster 45
degrees toward its move direction. Its target is the live player or another monster that can still be shot. Without a
live target the threshold clears and the monster looks all around for the player and, seeing nothing, returns to
`Spawn`. Otherwise the move count drops by one; while it stays non-negative the monster steps its speed in its move
direction (diagonal steps use the classic 47000/65536 factor). When the count runs out or the step fails, it picks a new
direction toward the target as classic `P_NewChaseDir` does: the diagonal, then each axis (either may come first at
random), then the old direction, then every other direction in a random order, and turning around last. A successful new
direction lasts 0 to 15 more steps.

A step fails on a blocking line, a line flagged to block monsters, another actor, a solid map thing, the player, too
little standing room, a step up of more than 24 units or, unless the monster may drop off or floats, a drop of more than
24 units. Walking monsters stand on the floor they reach. A floating monster rises or sinks 4 units per tic toward the
height of its target's middle once it is close enough, and by the same amount when a step too high or an opening too low
blocks its way.

## Opening doors

A step blocked at a door the monster may open stops the monster but counts as a successful move, as classic `P_Move`
does. Monsters open manual doors whose special allows them (classic special 1), on lines that are neither blocking nor
secret. The monster queues the touched lines on the level; the sector movers open those doors after the actors step, in
the same world tic. Monsters reopen a closing door and never close one. Classic locked manual doors (specials 32 to 34)
also count as used, though they stay shut, so a monster stalls against one instead of turning away; the trigger's
`monsters_stall` marks them.

## Crossing lines

Every move an actor makes through `try_move`, walking or sliding on momentum, checks the special lines it crossed, as
classic `P_TryMove` does. The actor crosses every line that its box touches where the move ends once its middle is on
the other side of the line's endless extension, though the middle may pass beside the line itself
(`line_trace::body_crossings`); the player crosses lines the same way. A teleporter line monsters may cross teleports
the actor at once when it crossed from the front; one-shot lines are used up from either side, but under Boom rules only
by a teleport. The actor lands on the floor at the teleport destination, takes the destination's angle and stops.
Teleport fog appears at both ends. Unlike the player it does not telefrag: a shootable actor or the player overlapping
the destination refuses the teleport. On MAP30 it does telefrag, as in the original, behind the
`monsters_telefrag_on_map30` compatibility flag; under the rules of MBF and MBF21 it never does, on any map. Boom's
silent teleports leave no fog and keep the actor's height and momentum; see [Teleports](line-specials.md#teleports).
Missiles move by their own path and never cross specials. The other walk-over specials monsters may trigger, door 4 and
lifts 10 and 88, are queued on the level; the sector movers run them after the actors step, in the same world tic,
through the player's walk-over path.

## Voodoo dolls

Every start of the player but the last leaves a voodoo doll when a game starts, at any skill and with monsters off, as
classic `P_SpawnMapThing` handles player starts before it looks at a thing's flags. The other players' starts leave none.
[`actors/voodoo.rs`](../../crates/engine/src/actors/voodoo.rs) spawns them: actors of the class `DoomPlayer`, moved like
any other actor and drawn with the player's sprites. They act for the player:

* they cross lines as the player, with the player's keys, so the lines and exits monsters may not use work;
* lines that block monsters let them through, and their teleport kills what stands at the destination; and
* against a wall they slide along one axis, as the last resort of classic `P_SlideMove`; its traces along slanted walls
  are left out.

Only a wall takes a doll's momentum, as in `P_HitSlideLine`. Against a body the doll goes on pushing, and moves on once
the body is gone.

A hit on a doll thrusts the doll, and the player takes its damage at the end of the same tic, through armor and god mode
as any other. The doll then shows pain, or dies with the player. It has no health of its own: in the original a doll
counts its own down as well, and a player whose health a doll had used up could stand on at 0%.

The player gets the items a doll touches, as classic `P_TouchSpecialThing` gives them to the player behind the touching
body. Two cases differ. The original also hands over what a refused move touched; Redlink counts only where a move ends.
And the original asks whether the doll is alive, not the player, so a live doll could still collect for a dead player;
here a dead player gets nothing.

A doll comes to rest by friction alone, and only on a floor it has landed on. The original's heights end at -32768, so
no actor lands on a floor there and none slows down; Redlink keeps this for every actor. Some maps, such as
*KDiKDiZD*'s, time events with dolls that glide at a constant speed over such floors and wait behind an object that a
crusher or an explosion removes. The original also ties that to the player's movement keys, which later ports
dropped.

## Attacking

Before walking, `Chase` decides whether to attack, as classic `A_Chase` does. A monster with a melee attack uses it when
the target is in sight and closer than melee range less 20 plus the target's radius. Otherwise a monster with a missile
attack considers it when its move count has run out (with fast monsters, always), its reaction time is over and the
target is in sight. It then holds fire with a chance out of 256 equal to the approximate distance less 64, less 128 more
without a melee attack, halved for `MISSILEMORE` classes (Spider Mastermind, Cyberdemon, Lost Soul) and capped at the
class's `MinMissileChance` (200, the Cyberdemon 160). The `Chase` after a missile attack picks a new direction instead
of attacking again, except with fast monsters. Reaction time starts at the class value (none on Nightmare).

`FaceTarget` turns the monster toward its target. `PosAttack` fires one bullet and `SPosAttack` three, each with its own
spread of up to about 22 degrees and 3 to 15 damage. Bullets start 8 units above the shooter's middle and aim at the
middle of the target's visible part, within the classic steepest aim. A bullet reaches 2048 units and stops at the first
wall, opening it passes above or below, living actor or the player, whatever it targets, leaving a bullet puff or blood
there as the player's bullets do. A monster it hits takes the damage at once. Damage to the player is queued on the
level and applied by the sector movers in the same world tic. Every special line a bullet reaches is queued too, and the
sector movers run the gun activation monsters may trigger: classic special 46, which opens a door.

`TroopAttack` claws a target in melee range for 3 to 24 damage and otherwise throws an imp fireball. Melee range adds
the target's radius.

## Damage

`RuntimeLevel::damage_actor` hurts actors as classic `P_DamageMobj` does. Only living shootable actors take damage. A
survivor enters its `Pain` state when a random byte falls below its pain chance, and is marked just hit: its next
missile range check attacks at once, even before its reaction time has run out. Damage clears the reaction time. The
actor then targets its attacker, the player or another monster, unless that is itself, an arch-vile, or its threshold is
still running. An arch-vile switches targets whatever its threshold. A new target sets the threshold to 100 `Chase`
calls (`BASETHRESHOLD`), and an actor still in its first `Spawn` state enters `See`. So monsters that hurt each other
fight (infighting), and a monster keeps fighting its new enemy for a while even when the player shoots it. Crushers deal
damage without an attacker.

Damage from an attacker thrusts the actor away from it by the damage times 12.5 over the actor's mass, in map units per
tic. A hit of under 40 that kills an actor standing more than 64 units above the attacker throws it toward the attacker
four times as hard instead, on half of such hits. Each world tic, before falling, an actor that is not a missile moves
by its horizontal momentum as classic `P_XYMovement` does: at most 30 units, in steps of at most 15 units in the
positive directions as the original splits them, with the same checks as a monster's step. Corpses may drop off ledges,
and under Boom rules momentum carries anything over them. Under Boom rules an actor that blocks nothing, such as a
corpse or an item, also passes through solid bodies, as in Boom's `PIT_CheckThing`. A blocked step stops the actor. On
the floor, friction keeps 0.90625 of the momentum each tic and stops it below 1/16 unit, except for a corpse still
sliding off a step. Boom's [ice and mud](line-specials.md#friction) keep more and less of it.

Monster hits on the player are queued with their damage and inflictor: the attacking monster, or its missile. The sector
movers push the player away from the inflictor by the same rule, with the player's mass of 100, before applying the
damage. The player's momentum then carries and slows it like any other. An arch-vile's attack also throws the player
upward.

Damage that takes the last of an actor's health kills it, as classic `P_KillMobj` does. The corpse shrinks to a quarter
of its height and enters its `XDeath` state when the hit exceeds its remaining health plus its spawn health, otherwise
its `Death` state. It can no longer be shot, may drop off ledges, and falls if it flew, as its flags for floating and
against gravity are cleared; a lost soul keeps the latter. The state's first tics are shortened by up to 3. The corpse
blocks until its `Fall` action runs; an actor without states stops blocking at once. Each death of a monster marked to
count adds a kill, whoever caused it, as single-player classic Doom does, including monsters spawned in play; the
intermission shows kills as a percentage of the counted map monsters, which can pass 100%. A monster with a drop item
leaves it on the floor beneath it, marked as dropped, so a clip or weapon holds half its ammo. The table names that item
by its thing number, so a patch may change its editor number.

## Missiles

A missile spawns 32 units above its shooter's feet, flying at its speed toward the target with the vertical momentum
that reaches the target's feet in the whole tics the flight takes. It starts half a move ahead, even into a wall, with
its first state shortened by up to 3 tics; one blocked there explodes in front of its shooter. The spawn check uses
the actual player body for player hits even when the shooter aims at a monster. Each world tic a missile
moves horizontally, split as other actors' moves are, then vertically, before its state counts down. It passes its
shooter and lines flagged as blocking, and stops at one-sided lines, openings it does not fit, any step up, solid
bodies, the floor and the ceiling. The original lets a missile climb a step of up to 24 units and explode on its upper
edge; Redlink stops it at the lower wall, as Helion does. Hitting the player or another monster deals 1 to 8 times the
missile's damage, from its shooter; a monster of the shooter's own kind takes none, as in classic `PIT_CheckThing`. A
stopped missile enters its `Death` state, shortened by up to 3 tics, and is removed when its states end; one blocked
under a sky ceiling vanishes instead. A no-clip missile, the boss brain's spawn shot, passes through everything and is
held at the floor or ceiling it reaches, as in classic `P_ZMovement`. One without `NOGRAVITY`, as a patch can make it,
falls in flight, and so does its explosion.

Things with MBF's `BOUNCES` flag turn around at floors and ceilings (`P_ZMovement`). Under gravity they fall faster the
heavier they are and keep less than half of their speed at the floor, floaters more, until they come to rest. Walls turn
them around too, except missiles, which explode there.
[Which WADs can use it](game-content.md#keeping-feature-sets-apart) depends on their level.

Things with MBF's `TOUCHY` flag, such as mines, die when a solid thing of another kind moves into them
(`PIT_CheckThing`), and when a moving floor or ceiling squeezes them. One with a `See` state is always ready; any other
arms itself when it first comes to rest, and from then on also dies when it falls to the floor. The player is another
kind to everything; a pain elemental and its lost souls are one kind. Moves look for touched things only while the
level holds one with the flag.

Things with MBF's `FRIEND` flag, from a patch or from the map (thing flag 128), fight for the player. In place of the
player, `look_for_target` finds a friend a monster of the other side: first in the blocks around it, then among some of
all others (`P_LookForMonsters`). With none in sight it follows the player and keeps 128 units away. It holds its fire
while a friend is in the way, passes lines that block monsters, and does not count as a kill. Other monsters attack the
friends they see. What a friend spits, spawns or raises is a friend, too. The player's aim finds a friend only when there
is nobody else to hit. Nobody looks for the other side while the level holds no friend. Two rules differ from MBF: as in
Helion, a friend never turns on the player or on another friend that hits it.

From Boom on, a monster that turns on another remembers its earlier enemy, the player before others
(`remember_enemy`), and goes back to it when it finds nobody else. `changes_target` holds MBF's further thoughts in
`Chase`: every 100 calls a monster that does not see its target looks for another. MBF21 turns that off for all but
friends. Helion has neither rule.

`careful_step` wraps each step of MBF's monsters. One that gets below a moving ceiling turns back, always if it sinks
and mostly if it rises, and one that shares a lift with its target mostly stays on it. The movers tell the level at the
start of a tic what moves (`MovingSectors`).

A monster that a push left hanging over a ledge is stuck there in Doom and Boom; MBF's steps back (`away_from_ledge`).
In MBF21 only conveyors, wind and currents still move monsters over ledges, no other push. MBF's dogs jump down up to
128 units to a friend, and a WAD's `OPTIONS` can let monsters use steep stairs, back away from enemies that fight with
their hands, and ignore ice and mud, and set how near friends come.

What has no will of its own, such as a corpse, a barrel or a dropped item, tips over a ledge under MBF's rules when its
middle is past the edge (`tip_over_ledge`). Its pull grows with the distance and halves with every try, so that one
that is stuck comes to rest. It is only looked at after it or the floor below it has moved (`Balance::unsettled`), so
bodies at rest cost nothing, and what the map places over a ledge stays until something pushes it. Items and decorations
that are no [loose things](#coverage) never tip, nor does the dead player.

MBF21 mends four more things, each with an entry in `OPTIONS`: a monster that came into the level in play respawns where
it died, a charging lost soul bounces off ceilings, slow conveyors carry voodoo dolls at their full speed, and a WAD can
have what `Spawn` places keep the side of its class.

## Special attacks and behavior

Each follows the action function of the same name, with its classic numbers:

* **Lost soul** (`SkullAttack`): charges at 20 units per tic, rams the first body for 1 to 8 times its damage and stops
  at walls.
* **Pain elemental** (`PainAttack`, `PainDie`): spits a lost soul at its target and three when it dies, but none while
  more than 20 are on the map. One without room to stand dies at once.
* **Revenant** (`SkelFist`, `SkelMissile`, `Tracer`): punches, or fires a missile that every fourth tic steers toward
  the live target by up to 16.875 degrees.
* **Mancubus** (`FatAttack1` to `FatAttack3`): three volleys of two shots, spread by 11.25 degrees.
* **Arch-vile** (`VileChase`, `VileTarget`, `VileAttack`): raises corpses that fit where they lie, and lights a fire
  before its victim that hurts for 20, throws it upward and explodes for 70 splash damage while the victim stays in
  sight. A corpse raised from gibs becomes a ghost monster, as in the original, unless the [compatibility
  flag](../compatibility/flags.md) for it is off.
* **Boss brain** (`BrainAwake`, `BrainSpit`, `SpawnFly`, `BrainDie`): the eye spits cubes at the boss targets in turn;
  each brings a random monster, which telefrags what stands there. The brain's death fills the room with explosions and
  ends the level.
* **Splash damage** (`Explode`): 128 at the centre, less with distance, to every shootable body in sight. What has
  the `NORADIUSDMG` or `BOSS` flag, such as cyberdemons, takes none.
* **Boss death** (`BossDeath`, `KeenDie`): when no other actor of the class lives, starts what the map expects of its
  boss flags, such as lowering the floor tagged 666. The definitions crate holds the list by map. A `UMAPINFO` entry's
  boss actions replace it: they name the class themselves and do what a line of their special and tag does.
* **MBF21 groups** (`ThingGroups`): things of one group do not turn on each other, hurt each other with missiles or hurt
  each other with splash damage. A projectile group takes the place of the species.
* **Self damage factor**, from ID24: the part of a missile's splash damage that hurts who fired it.
* **Rippers** (`rip_bodies`): a missile with the `RIP` flag hurts every body it passes through after each move, without
  pushing it, and ends only at walls and at what it cannot hurt.
* **Nightmare respawn**: a counted monster's corpse that has lain 12 seconds gets a 5 in 256 chance every 32 tics to
  rise at its map spot, with teleport fog, unless the spot is blocked. `--respawn` turns it on at any skill. A patch for
  ID24 can change the wait and the chance of a class, or keep it dead (`Respawning`).
* **Fast monsters**: on Nightmare or with `--fast`, states marked fast last half as long and some missiles fly faster.

## Player weapon

The player carries one weapon sprite and a flash sprite, stepped once per world tic before monsters, as classic
`P_MovePsprites` does. A weapon starts lowered and rises 6 units per tic (`Raise`) to its `Ready` state. `WeaponReady`
fires while attack is held and the ammo suffices; a press shorter than a tic still fires. Weapons with `NOAUTOFIRE`,
the rocket launcher and BFG9000, wait for a new press. While ready, the weapon sways with the player's bob.

`ReFire` fires again while attack is held; only the first pistol or chaingun shot of such a run is accurate. A number
key, a new weapon or running out of ammo makes another weapon pending: the one in hand lowers and the new one rises. A
dead player's weapon lowers out of view and stays there.

What the original does for single weapons is a flag of the weapon in [`weapons.txt`](../../crates/definitions/data/weapons.txt),
by MBF21's names: `NOTHRUST`, `SILENT`, `NOAUTOFIRE`, `FLEEMELEE`, `AUTOSWITCHFROM` and `NOAUTOSWITCHTO`. The last two
count only under MBF21's rules, where new ammunition changes to the last weapon by number that lacked it and can now fire.
A number key goes down the weapons of its slot by priority and starts again at the top (`WeaponChoice`). A weapon without
ammunition changes to the one with the highest switch priority that can fire. The same table says which weapons bar
another: the chainsaw bars the fist, unless the player is berserk. ID24 lets patches change all of it. Its numbers for
the original's weapons give the original's order. What picking something up changes to ignores the bars, as berserk does
in the original. A weapon that a patch adds is a `WeaponType::Added` with its place among the added ones, and so is its
ammunition; saved games keep these places, which stay the same as long as the same WADs are loaded.
While the player holds the chainsaw, or another weapon with `NOTHRUST`, nothing the player hurts is pushed, not even by a
rocket fired before.

The world tic resolves each attack the weapon reports (`WeaponAttack`): bullets of the pistol, shotgun and chaingun
through `RuntimeLevel::fire_player_bullets`, the super shotgun's 20 wide pellets, the punch, the chainsaw's cut, or a
missile. Autoaim (`P_BulletSlope`) traces 1024 units straight ahead, then 5.625 degrees to the left and to the right,
for the first shootable actor whose height the crossed lines' openings leave visible; the slope to the middle of its
visible part becomes the shot's slope. When none is found the shot follows the view's pitch, as Helion does with free
look; the original fires level. Missiles (`P_SpawnPlayerMissile`) aim the same way. The bullet (`P_GunShot`) draws 5, 10
or 15 damage and, unless accurate, a spread of up to about 5.6 degrees, then travels 2048 units from 8 units above the
player's middle. It damages the first shootable actor before a wall. Every special line it reaches is queued, and the
world tic runs their gun activation. The fist and chainsaw reach 64 and 65 units, deal 2 to 20 damage, ten times that
for a berserk fist, and turn the player toward what they hit. The BFG9000's ball sends out 40 tracers when it explodes.
Shots and autoaim miss a thing whose centre lies in a blockmap block they never cross, as the original's
`P_PathTraverse` does, behind the `blockmap_hitscan_miss` compatibility flag.

A bullet stops at a wall, or at the floor or ceiling it crosses first unless the `shots_pass_through_planes`
compatibility flag is on. It leaves a bullet puff 4 units before it, as classic `P_SpawnPuff` does, unless it flies
above a sky ceiling, meets a sky ceiling or hits a wall between two sky ceilings. One that hits an actor leaves blood 10
units before it (`P_SpawnBlood`), spawned before the damage. Both appear up to 4 units above or below the bullet's
height with their first state shortened by up to 3 tics. Blood starts at its second state for 9 to 12 damage and at its
third below 9. Puffs rise 1 unit per tic; blood starts rising 2 units per tic and falls back to the floor under classic
gravity (`P_ZMovement`), which also moves every other actor that is not a missile while it has vertical momentum or
stands above the floor. Blood a crusher draws starts at the middle of the body and flies off in a random direction
instead (`PIT_ChangeSector`). An actor stops on the highest floor and below the lowest ceiling its radius reaches.
Puffs, blood and other effects outside the blockmap use the floor and ceiling of the sector under their centre, as
`P_SpawnMobj` sets them: a puff on a step's lower texture stays where it hit. A bullet's wall puff keeps those of the
sector the bullet came through, because the sector under a grazing hit may be the far side of the wall.

The app draws the weapon and its flash over the scene where classic `R_DrawPSprite` does on a 320 by 200 view: the
picture origin sits 1 unit right of the view's left edge and at the weapon's height relative to the view's middle, so it
is 16 units higher above the status bar than in full screen. Wide screens center it. The status bar is drawn over it. A
reduced view scales the weapon by its size about the view's middle and clips it to the view, as the original's smaller
views do.

## Line of sight

`RuntimeLevel::check_sight` decides whether a looker sees a target as classic `P_CheckSight` does. A set REJECT bit for
the two sectors means no sight. Otherwise a trace runs from the looker's eye, three quarters up its height, toward the
target's full height. Each crossed line narrows the window of visible slopes by its opening: a one-sided line, a line
without the two-sided flag or a closed opening blocks, and sight fails once the window closes. Lines whose two sectors
share floor and ceiling heights are skipped. A missing or short REJECT lump rejects nothing.
