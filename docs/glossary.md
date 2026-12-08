# Glossary

Redlink names concepts with the terms of the original Doom source or of the
Doom community (the Doom Wiki, ZDoom's DECORATE and ZScript, DEHACKED/BEX and
MBF21), so code, documentation and mods share one vocabulary. Do not invent
Redlink-specific terms for concepts that already have a name. Each entry
gives the source identifier or community usage it follows; where the two
differ, both are listed.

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
* **Flags.** Boolean actor properties such as `SOLID`, `SHOOTABLE`,
  `COUNTKILL`, `FLOAT`, `NOGRAVITY`, `SHADOW` and `MISSILE`. Source: `MF_*`;
  DECORATE uses the same names without the prefix.

## States and animation

* **Tic.** One step of the game simulation, 1/35 second. Source: `TICRATE`.
* **Sprite.** A four-character sprite name such as `POSS`, whose lumps hold
  the frames. Source: `spritenum_t` (`SPR_POSS`).
* **Frame.** One letter of a sprite (`POSSA`), optionally with rotations
  (`POSSA1`). DEHACKED also calls states "frames"; Redlink reserves frame for
  the sprite frame.
* **State.** One step of an actor's animation: sprite, frame, duration in tics
  (`-1` lasts forever), full brightness and an optional codepointer, and the
  next state. Source: `state_t`; DECORATE: state.
* **State label.** The entry point of one state sequence: `Spawn`, `See`,
  `Melee`, `Missile`, `Pain`, `Death`, `XDeath` (and `Raise` in Doom II).
  Source: `spawnstate`, `seestate`, …; DECORATE: the same labels.
* **Flow control.** What follows a sequence's last state: `Loop`, `Goto`
  (optionally `Label+offset`) or `Stop`. DECORATE usage.
* **Codepointer (action function).** Behavior a state runs on entry, such as
  `A_Look`, `A_Chase` or `A_TroopAttack`. DEHACKED/BEX: codepointer, named
  without the `A_` prefix; ZDoom: action function. MBF21 adds parameterized
  codepointers such as `A_MonsterBulletAttack`.

## Monster behavior

* **Hitscan.** An attack that hits instantly along a line, such as bullets.
  Doom Wiki usage.
* **Missile (projectile).** An actor that flies and damages what it hits.
  Source: `MF_MISSILE`; DECORATE uses `Missile` for both the flag and the
  attack state label.
* **Pain chance.** Chance out of 256 that damage sends an actor to its `Pain`
  state. Source: `painchance`; DECORATE: `PainChance`.
* **Reaction time.** Tics a woken monster waits before it may attack. Source:
  `reactiontime`; DECORATE: `ReactionTime`.
* **XDeath (gib).** The death used when damage takes health far below zero.
  Source: `xdeathstate`; DECORATE: `XDeath`; community: gibbing.
* **Drop item.** The pickup a monster leaves when killed. DECORATE: `DropItem`.
* **Boss death.** The level special triggered when every boss of a kind is
  dead, such as the E1M8 barons lowering a floor. Source: `A_BossDeath`.
