# Player feel audit against the original source

This audit compares the functions that shape how the player moves, looks and
fights with Redlink, as of the classic tic movement work (plan phase B). The
reference is linuxdoom 1.10. room4doom is noted where it helps as a second
reading. Each row is one behaviour: **match**, **deviation** (with the
planned fix or the reason to keep it) or **decided** (an owner decision to
differ).

## `G_BuildTiccmd`

| Behaviour | Redlink | Status |
|---|---|---|
| Walk and run forward move 25 and 50, side move 24 and 40 | `tic_command.rs` | match |
| Slow turn of 320 for the first 5 tics a turn key is held, then 640 or 1280 | `TicCommandBuilder` | match |
| The strafe key turns the turn keys into side moves | `TicCommandBuilder` | match |
| Forward and side moves clamped to 50, so straferunning reaches 50 | `clamp_move` | match |
| Mouse turning in the tic command | mouse yaw goes straight to the view | decided (Helion model) |
| Vertical mouse movement moves forward | free look uses it for pitch | decided |
| Mouse movement strafes while the strafe key is held | mouse always turns | deviation, parked in the TODO |
| Double-clicking a mouse button uses | not supported | deviation, parked in the TODO |

## `P_PlayerThink` and `P_MovePlayer`

| Behaviour | Redlink | Status |
|---|---|---|
| Turn by the command, then thrust along the new angle | `tic_move` | match |
| Thrust only on the ground, `move * 2048` per tic | `thrust_by_command` | match |
| During the teleport pause, only the command is skipped; momentum, height and bob still run | the whole tic is skipped | deviation, to fix |
| A chainsaw hit makes the next command a straight lunge of forward move 100 (`MF_JUSTATTACKED`); room4doom has it | missing | deviation, to fix |
| Use acts on the press, not while held | the app sends one use per press | match |
| Number keys toggle fist and chainsaw, shotgun and super shotgun | `select_slot` | match |

## `P_CalcHeight`

| Behaviour | Redlink | Status |
|---|---|---|
| Bob from the momentum after thrust, quartered and capped at 16 | `tic_move` | match |
| View bob on a 20-tic cycle of level time, only on the ground | `move_vertically` | match |
| View height recovery toward 41, at least 20.5 | `settle_view_height` | match |
| The eye stays 4 below the ceiling on the ground | `move_vertically` | match |
| In the air the ceiling clamp is overwritten, so the eye can pass it | always clamped | deviation, kept: an original bug not worth the clipping |
| The view height is drawn from the height before the tic's vertical move | after the move, and drawn between tics | deviation, kept: interpolation hides it |

## `P_DeathThink`

| Behaviour | Redlink | Status |
|---|---|---|
| View height falls 1 per tic to 6 | `death_think` | match |
| Turn 5° per tic toward the killer, the red fades once facing it | `death_think` | match |
| Tracks the killer's live position | the position where it last hurt the player | deviation, kept until actors can be referenced |
| The body keeps sliding and the view keeps bobbing | `tic_move` | match |
| Use restarts the level at once | `controls.rs` | match |

## `P_XYMovement`

| Behaviour | Redlink | Status |
|---|---|---|
| Momentum capped at 30 per axis | `tic_move` | match |
| Moves split into steps that cannot skip a line | 0.5-unit substeps | match in effect |
| No friction in the air | `grounded` after the horizontal move | match |
| The stop test runs on the momentum before friction; otherwise friction applies | friction first, then the stop test, so the player stops a tic early | deviation, to fix |
| A blocked player slides by `P_SlideMove` | Redlink's own slide along each constraint (see below) | deviation, owner decision |
| A corpse over a ledge keeps its momentum | friction applies | deviation, minor, parked |

## `P_ZMovement`

| Behaviour | Redlink | Status |
|---|---|---|
| Step-up smoothing: the view height drops by the rise | `move_vertically` | match |
| Gravity 1 per tic, 2 in the first tic of a fall | `move_vertically` | match |
| A landing faster than 8 squats the view by an eighth of the speed | `move_vertically` | match |
| The `oof` sound on a hard landing | no sound yet | parked with sound |
| The body stops at the ceiling and loses upward momentum | `move_vertically` | match |

## `P_CheckPosition`, `PIT_CheckLine` and `PIT_CheckThing`

| Behaviour | Redlink | Status |
|---|---|---|
| Lines touch the body's square box (`P_BoxOnLineSide`); room4doom does the same | a circle of radius 16 | deviation, to fix |
| Things touch when both axis distances are below the summed radii | `overlapping_solid_thing`, `query_position` | match |
| Things are infinitely tall for anything but missiles | heights must overlap | deviation, to fix behind a compatibility flag |
| One-sided lines, the blocking flag and closed openings block | `line_opening` | match |
| The opening comes from every touched line | `check_position` | match |

## `P_TryMove`

| Behaviour | Redlink | Status |
|---|---|---|
| A step up of more than 24 is refused | `can_enter` | match |
| The body must fit under the ceiling from its feet and from the new floor | `can_enter` | match |
| Players may walk off any ledge (`MF_DROPOFF`) | no drop-off test for players | match |
| Walk-over specials fire when the centre changes side | the crossing observer | match |

## `P_SlideMove` and `P_HitSlideLine`

The original traces from the three leading corners of the box, finds the
nearest line, moves up to it and keeps 31/32 of the rest along it. When
nothing can be found it tries moving along one axis, then the other
("stairstep"). Corners therefore catch the box and slow it along walls.

Redlink projects the move and the momentum onto each constraint in turn.
That is smoother around corners and keeps the full speed along a wall.
room4doom has a faithful port. Reproducing it needs corner traces through
the blockmap; whether to do it is the owner's decision after the feel test.

## `P_UseLines`

| Behaviour | Redlink | Status |
|---|---|---|
| Trace 64 units from the centre along the view | `find_use_target` | match |
| A line without a special stops the trace if it has no opening | `find_use_target` | match |
| The first special line ends the trace; its back side does nothing | `activate_use` | match |

## `p_pspr.c`

| Behaviour | Redlink | Status |
|---|---|---|
| Raise and lower 6 per tic | `RAISE_SPEED` | match |
| The weapon lowers at once on death (`P_DropWeapon`) | `weapon.rs` | match |
| Weapon bob on a 64-tic cycle, sideways and downward | `weapon_ready` | match |
| Holding attack fires again from `A_ReFire`; the first bullet is accurate | `refire` | match |
| The rocket launcher and BFG fire from the ready state only on a new press (`attackdown`) | they fire while held | deviation, to fix |
| Punch and chainsaw hits turn the player toward the target | `player_punch`, `player_saw` | match |
