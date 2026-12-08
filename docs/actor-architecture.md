# Actor architecture

Actors are monsters and the projectiles they launch. This document describes
how Redlink defines them and which behavior is implemented. It grows with each
implemented behavior; anything not listed here is not implemented.

## Definitions

Actor data lives in [`redlink-definitions`](../crates/definitions/src/actors.rs);
behavior lives in the engine. A definition holds the actor's attributes and its
animation sequences:

* **Attributes:** editor number, health, collision radius and height, chase
  step speed, mass, pain chance out of 256, reaction tics, whether it counts as
  a kill, flies or is drawn fuzzy, and the item it drops.
* **Sequences:** idle, chase, melee, ranged, pain, death and gib. Absent melee
  or ranged sequences mean the actor has no such attack; absent pain or gib
  sequences mean it never flinches or never gibs.

A sequence is a list of frame strips and an ending. A strip is a run of frames
sharing a sprite, a duration in 35 Hz tics, brightness and an action; each
letter in the strip is one sprite frame. After the last frame a sequence loops
to a frame index, returns to the chase sequence, holds its last frame forever
(corpses) or removes the actor.

Actions name behavior and carry its parameters, so the engine has one
implementation per kind of behavior rather than one per monster. For example,
the zombieman and shotgun guy both use a hitscan action with different pellet
counts, and the imp uses a melee-or-missile action naming its fireball.
Damage is expressed as a roll: a uniform `1..=sides` times a multiplier.

Projectiles have their own definition: size, speed per tic, direct damage roll,
optional splash damage, and flight and burst sequences.

The model is Redlink's own. It deliberately has no global numbered state
table: sequences belong to the actor that plays them.

## Provenance

The values are compatibility facts about classic Doom, written in Redlink's own
model and cross-checked against id Software's released source
(linuxdoom-1.10, GPL-2.0) as a behavior reference. No code or tables were
copied; see [Source and asset provenance](engineering-standards.md#source-and-asset-provenance).

## Coverage

| Actor | Editor number | Defined |
|---|---|---|
| Zombieman | 3004 | Yes |
| Shotgun guy | 9 | Yes |
| Imp (and fireball) | 3001 | Yes |

Runtime behavior is not implemented yet: monsters spawn and stand in their
idle frame.
