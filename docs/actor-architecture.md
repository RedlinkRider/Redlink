# Actor architecture

This document describes how Redlink defines actors and which actor behavior is
implemented. It grows with each implemented behavior; anything not listed
here is not implemented. Terms follow the [glossary](glossary.md).

## Definitions

Actor definitions live in [`redlink-definitions`](../crates/definitions/src/actors.rs);
codepointer behavior lives in the engine. A definition holds:

* **Properties:** actor class, editor number (none for actors spawned only at
  runtime, such as missiles), health, radius, height, speed, mass, missile
  damage, pain chance, reaction time and drop item.
* **Flags:** the classic flags these actors use, named as in DECORATE.
* **States** under the state labels `Spawn`, `See`, `Melee`, `Missile`,
  `Pain`, `Death` and `XDeath`. An absent label means the actor has no such
  behavior.

States are written like DECORATE state lines: a sprite, frame letters (one
state each), a duration in tics with `-1` lasting forever, brightness and an
optional codepointer. Each sequence ends with DECORATE flow control: `Loop`,
`Goto` a label with an optional offset, or `Stop`.

Codepointers are the original ones, named as in DEHACKED/BEX (`Look`,
`Chase`, `PosAttack`, `TroopAttack`, …). The engine implements them on shared
routines (bullet attack, melee strike, missile launch), so their classic
damage and behavior stay exact. Parameterized MBF21 codepointers can later be
added as further codepointers on the same routines.

States belong to the actor class that plays them; there is no global
numbered state table.

## Provenance

The values are compatibility facts about classic Doom, written in Redlink's own
definitions and cross-checked against id Software's released source
(linuxdoom-1.10, GPL-2.0) as a behavior reference. No code or tables were
copied; see [Source and asset provenance](engineering-standards.md#source-and-asset-provenance).

## Coverage

| Actor class | Editor number | Defined |
|---|---|---|
| `ZombieMan` | 3004 | Yes |
| `ShotgunGuy` | 9 | Yes |
| `DoomImp` | 3001 | Yes |
| `Demon` | 3002 | Yes |
| `Spectre` | 58 | Yes |
| `Cacodemon` | 3005 | Yes |
| `BaronOfHell` | 3003 | Yes |
| `LostSoul` | 3006 | Yes |
| `SpiderMastermind` | 7 | Yes |
| `Cyberdemon` | 16 | Yes |
| `DoomImpBall`, `CacodemonBall`, `BaronBall`, `Rocket` | — | Yes |

The engine spawns Doom monsters from these definitions. Doom II monsters keep
only their spawn data in the engine until their definitions are added.

## Runtime states

Each map-spawned monster with a definition holds its current state: label,
state within the sequence and tics left. On spawn, a state with positive tics
is shortened to `1 + random % tics` so monsters of one kind do not animate in
step. Every world tic, actors step before the sector movers, in the same
fixed-step loop: tics count down, and at zero the actor enters the next
state or follows the sequence's flow control. A state lasting forever (`-1`)
holds; `Stop` removes the actor.

The app resolves the rotations of every sprite frame a monster's states
show when the level loads, using the single rotation-0 picture where a frame
has one, and draws the frame of the current state. Doom II monsters without
definitions keep their first spawn frame.

On entering a state, the actor runs the state's codepointer; a codepointer
that changes state runs the new state's codepointer at once. Only `Look` is
implemented; the others do nothing yet, so woken monsters play their `See`
animation in place.

## Waking

`Look` runs on each `Spawn` state a monster enters. It targets the live
player when the monster has line of sight to it and the player is in the front
half of the monster's view, or behind it within melee range (64 units by the
classic approximate distance). The monster then enters its `See` state.
Monsters do not hear sounds yet, so the ambush flag has no effect.

## Line of sight

`RuntimeLevel::check_sight` decides whether a looker sees a target as classic
`P_CheckSight` does. A set REJECT bit for the two sectors means no sight.
Otherwise a trace runs from the looker's eye, three quarters up its height,
toward the target's full height. Each crossed line narrows the window of visible slopes
by its opening: a one-sided line, a line without the two-sided flag or a
closed opening blocks, and sight fails once the window closes. Lines whose
two sectors share floor and ceiling heights are skipped. A missing or short
REJECT lump rejects nothing.
