# Doom audio parity checklist

Use the local `../DOOM/linuxdoom-1.10` checkout as the classic reference.
Compare overlapping behavior in `../Helion`. File names and line numbers below
refer to those checkouts. This checklist tracks triggers separately from
native playback. An implemented trigger needs evidence that its event reaches
the mixer with the expected sound, position, and timing.

| Trigger and reference | Redlink status | Reproduction |
|---|---|---|
| BFG windup and super shotgun reload, Doom `p_pspr.c` and `info.c:175` | Engine tests cover charge before launch and open, load, close order. | Fire with enough ammo to complete the sequence. |
| Chainsaw raise, ready, hit and miss, Doom `p_pspr.c:146,299,520` | Implemented in `player/weapon.rs` and `specials/world_tic.rs`. Independent capture pending. | Equip the saw, wait, then hit and miss. |
| Player landing, Doom `p_mobj.c:307` | Engine regression checks one grunt at a hard landing and silence at a soft landing. | Compare short and tall drops. |
| Player pain and death, Doom `info.c` player states and `p_enemy.c` player scream | Every damage source queues the player's pain cue, which plays on each damaging tic, including monster hits, damaging floors and crushers. Pain plays on survivable damage at once; the classic roll against `painchance` 255 is not drawn, and the cue does not wait for the second pain state. Lethal damage plays DSPLDETH 10 tics after the blow, DSPDIEHI in commercial games below -50 health, and DSSLOP 5 tics after a gib (below -100 health); the death tics are not shortened by the classic `P_Random()&3` draw, since Redlink has no death state tics. Chaingun refire frames with no ammo play DSPISTOL, as `A_FireCGun` does. Focused engine tests cover each. Implemented in `player/damage.rs`, `specials/world_tic.rs` and `player/weapon.rs`. | Compare a hit, floor damage, a crusher, lethal damage, a gib and an empty chaingun refire. |
| Pickups, Doom `p_inter.c:194,660` | Pickup events exist in `player/interactions.rs`. Verify ordinary, weapon, power, and key selection. | Collect each kind, then attempt a rejected pickup. |
| Item respawn, Doom `p_mobj.c:610` | Check mode support before adding a cue. | Respawn an item in the deathmatch mode that permits it. |
| Player spawn fog, Doom `g_game.c:886` | Audit rebirth separately from Redlink's level restart. | Compare initial spawn with a player rebirth that creates fog. |
| Monster sight, pain, death and active, Doom `p_enemy.c:640-665,1530-1570` and `info.c` | Gunners pick one of DSPOSIT1 to DSPOSIT3 (sight) or DSPODTH1 to DSPODTH3 (death) with one gameplay random draw; the Imp picks DSBGSIT1 or DSBGSIT2 and DSBGDTH1 or DSBGDTH2; other classes draw nothing. The Spider Mastermind and Cyberdemon sight and death cues play centered at full volume. The cast uses the `info.c` lump, as `f_finale.c` does. Implemented in `actors/actions.rs` and `actors/chase.rs`. Focused engine tests cover the variants and the full-volume bosses. | Wake and kill a zombieman, shotgun guy, imp, Spider Mastermind and Cyberdemon, then observe an active chase. |
| Monster attack cues, Doom `p_enemy.c:802–862,913–996,1419–1432` and `info.c` `attacksound` | Demon and Spectre play DSSGTATK on melee entry, and the Demon bite is silent. Imp and Baron claws play DSCLAW only in melee range. PosAttack and CPosAttack play DSPISTOL and DSSHOTGN, and SPosAttack plays DSSHOTGN, each after the target check. Lost soul charge plays DSSKLATK. Revenant has no melee-entry cue in `info.c`. Focused engine tests cover each. | Melee a demon, then an imp at range and in melee. Fire each gunner with and without a target. Charge a lost soul. |
| Heavy monster footsteps, Doom `p_enemy.c:1761–1774`, Helion `EntityActionFunctions.cs:493,1421,1638` | Hoof, Metal and BabyMetal emit DSHOOF, DSMETAL and DSBSPWLK at actor position before chase. Focused engine test verifies all three. | Enter each walk action with a live chase target and verify its positional event. |
| Revenant swing, punch and tracer launch, Doom `p_enemy.c:1002,1093,1101`, `p_mobj.c:902`, `info.c:1264–1279` | `SkelWhoosh` requires a target, `SkelFist` emits DSSKEPCH only in melee range, and tracer spawn emits its DSSKEATK seesound. Focused engine tests cover target and range gating plus the launch lump. | Swing at a target, compare in-range and out-of-range punches, then fire a tracer. |
| Arch-vile fire start, crackle and corpse raise, Doom `p_enemy.c:1210,1247,1253` | Windup and fire actions emit their cues, and the blast cue requires sight. A raised corpse plays DSSLOP at its position. Classic fog creation skips the initial StartFire action. | Start an attack, watch the fire persist, then break sight. Raise a corpse. |
| Mancubus raise, Doom `p_enemy.c:1351–1355` | `FatRaise` faces the target and emits DSMANATK. | Enter the windup before the first volley. |
| Explosive barrel death, Doom `info.c` `MT_BARREL` `deathsound` | Its death `Scream` plays DSBAREXP at its position. Focused engine test covers the cue. | Shoot a barrel and watch the explosion's tail. |
| Missile launch and collision, Doom `p_mobj.c:104,903,976` | Engine tests cover selected launches and immediate impacts. Audit all classes and sky removal. | Compare flight, immediate obstruction, actor hit, and sky disappearance. |
| Boss Brain and spawn cube, Doom `p_enemy.c:1839–1951`, `p_mobj.c:902` | Awake, pain, death and spit cues exist. The cube plays DSBOSCUB at its own position each `A_SpawnSound` tic, and its arrival plays DSTELEPT at the fog. Each spawn shot plays DSBOSPIT at its position on launch, and its explosion plays DSFIRXPL. Focused engine tests cover the cube, fog and launch cues. | Run a MAP30 encounter with a valid target and compare a completed cube trip with a failed spawn. |
| Blocked Use and locked doors, Doom `p_map.c:1104`, `p_doors.c:228,379` | Engine tests cover DSNOWAY for blocked ordinary Use and centered DSOOF for locked doors. | Use a wall, then a locked door with and without the key. |
| Door and plane movement, Doom `p_doors.c`, `p_floor.c`, `p_ceilng.c`, `p_plats.c` | Events and selected regressions exist. Audit direction changes, stop and start ordering, and same-origin replacement. | Block a closing door, reverse a platform and run a silent crusher cycle. |
| Teleport and monster respawn, Doom `p_telept.c:112,118` and `p_mobj.c:379,386` | Engine tests check fog positions. | Compare both fogs on a valid teleport or respawn with a blocked attempt. |
| Menu, intermission and finale, Doom `m_menu.c`, `wi_stuff.c`, `f_finale.c` | Menu, tally and cast paths exist. Verify mouse selection, tally skip, cast death and attacks, and the bunny scroll cue. | Navigate with mouse and keyboard, skip tally, then exercise the finales. |
| Music and volume | Native E1M1 signal and zero master volume were measured. Live effects and F4 remain open. | Use a temporary config and capture samples at full and zero gain, with only one bus playing. |

For each missing trigger, assert the event at the gameplay or presentation
entry point. Check positive and suppressed cases, then check lump resolution
and nonzero PCM with one bus enabled. Record whether tests exercise the engine,
resource resolver, mixer, or running application. Use manual input for the
live F4 and effects pass.
