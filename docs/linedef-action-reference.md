# Linedef and sector action reference

This document is Redlink's long-term reference manual for linedef and sector
actions. Over time, it will cover the full corpus of action variants in the
supported numbering schemes and compatibility generations. Its descriptions
must match the factual behavior of those actions, including trigger conditions,
parameters, and compatibility differences. Each entry should distinguish
documented behavior from Redlink's implementation status and known deviations.
The manual is an independent account, not a reproduction of another site's
action table.

## Reference sources and provenance

Use the released [id Software Doom source](https://github.com/id-Software/DOOM/tree/a77dfb96cb91780ca334d0d4cfd86957558007e0/linuxdoom-1.10)
as the primary behavior reference for classic Doom specials. The local sibling
checkout is at commit `a77dfb96cb91780ca334d0d4cfd86957558007e0`. The dispatch
logic is mainly in `p_spec.c`; door, floor, ceiling, and lighting behavior is
implemented in their corresponding `p_*` modules. The 1999 source release is
licensed under GPL-2.0 and names no later version, so it is a behavior
reference only; its code and tables are not copied.

Use [PrBoom+](https://github.com/coelckers/prboom-plus) to check Boom
generalized specials and compatibility behavior. Its generalized-special
decoding is in `p_genlin.c` and `p_spec.h`. Check each file's license notice
before considering code reuse.

Use the [MBF21 developer specification](https://github.com/dsda-org/mbf21/blob/master/docs/developer_spec.md)
to establish the intended MBF21 additions, then cross-check behavior against
an implementation. Record additional specifications and source revisions here
as the corpus grows.

Translate verified behavior into Redlink's own action model and prose. Keep
source links with each entry and distinguish specified behavior, observed
implementation behavior, and Redlink's implementation status where they differ.

## Redlink implementation index

The translators are the source of truth for mapping raw action numbers or
bit-fields into typed semantics. Runtime lines and sectors store the
translated values, and gameplay systems consume those values.

| Scope | Decoder catalog | Semantic result | Current boundary |
|---|---|---|---|
| Classic Doom linedef specials | [`doom.rs`](../crates/engine/src/specials/doom.rs) | Typed door, plane, crusher, stair, donut, lighting, scrolling, teleport, and exit actions | All 139 defined numbers translate and run. [Known deviations](#redlink-runtime-coverage) are listed below. |
| Boom generalized linedef specials | [`boom.rs`](../crates/engine/src/specials/boom.rs) | Trigger and decoded door, floor, ceiling, crusher, lift or stair parameters | All run when used, crossed or shot, by players and by the monsters they admit. |
| Boom numbered linedef specials | [`boom.rs`](../crates/engine/src/specials/boom.rs) | Mostly Doom's actions with another trigger | The numbers [listed below](#boom-numbered-linedefs) run. The others do nothing yet. |
| Classic Doom sector types | [`doom.rs`](../crates/engine/src/specials/doom.rs) | Light, damage, secret, timed door, or unrecognized marker | Types 1–17 are decoded, with unused values remaining unrecognized. All their effects run. |
| Boom generalized sector types | [`boom.rs`](../crates/engine/src/specials/boom.rs) | Decoded light, damage, secret, friction, and pusher flags | All of it runs. |

[`decode.rs`](../crates/engine/src/specials/decode.rs) selects a catalog using map format and compatibility
profile. The public helpers are `decode_line_special` and
`decode_sector_special`. The typed definitions are in
[`action.rs`](../crates/engine/src/specials/action.rs), and level construction stores
the result on each `RuntimeLine` or `RuntimeSector` in
[`runtime/mod.rs`](../crates/engine/src/level/runtime/mod.rs).

## Classic Doom linedef inventory

This inventory describes the classic Doom 1.10 (Doom 1.9 generation) linedef
namespace. A linedef's special is an action number; its tag, flags, sides and
neighboring geometry supply additional parameters. `0` means no action. The
defined action numbers in 1–141 are every number except 78 and 85: 139 values
in total. They divide into 72 crossing actions, 63 use actions, three gun
actions, and the continuous effect 48. Doom 1.2 profiles omit 99–141; Doom
1.666 and later profiles include them.

The trigger abbreviations below describe the activation and repeat behavior.

| Trigger | Meaning |
|---|---|
| `W1` | Cross once. The line's action is consumed after the crossing attempt. |
| `WR` | Cross repeatedly. The line remains active after use. |
| `S1` | Use a switch once. A switch texture on the front side changes when the action starts. |
| `SR` | Use a switch repeatedly. A switch texture on the front side acts as a timed button and returns. |
| `G1` | Shoot once. An eligible hitscan impact consumes the special and changes a switch texture on the front side. |
| `GR` | Shoot repeatedly. An eligible hitscan impact presses a switch texture on the front side as a timed button. |
| `D1` | Manual use once; no switch texture. |
| `DR` | Manual use repeatedly; no switch texture. |

A line whose front side shows no switch texture still acts, but makes no switch
sound. Only the exit switches 11 and 51 sound either way.

Walk exits 52 and 124 request a transition without clearing the special.
An eligible walk-once action generally clears even when no effect starts.
Walking, using and shooting are separate activations. Use actions are normally
accepted from the linedef's front side. A manual door acts on the line's back
sector; tagged actions select sectors with the line's tag (including tag zero
under vanilla rules). Doors need a usable neighboring ceiling and an idle
target sector. Floor, ceiling, lift, stair and lighting actions need matching
tagged sectors and may have no effect when their geometry or active mover
state does not satisfy the requested operation. Teleports need a matching
destination marker and a valid arrival position. Monster permissions are
action-specific: ordinary crossing actors are filtered, only selected walk
specials can be fired by monsters, only special 46 is accepted from a
monster's attack, and the manual-use path admits only its small vanilla set.
Specials 125 and 126 explicitly refuse players and are for monsters.

### Redlink runtime coverage

All 139 classic numbers run, from the player and, where the original allows
it, from monsters. Hitscan attacks activate 24, 46 and 47. Exits lead through
the intermission to the next map. Switches and movers play their sounds; see
[Audio parity](audio-parity.md) for what is checked.

No deviation that would be a defect is known. A few small differences are
deliberate, such as an open-and-stay door that restarts instead of getting a
second mover. See [Line and sector
specials](architecture/line-specials.md).

### Crossing actions

| Behavior | Trigger | Numbers |
|---|---|---|
| Open, close, raise-and-close, or close then reopen tagged doors | `W1` | 2 open-and-stay; 3 close-and-stay; 4 raise, wait, close; 16 close, wait 30 seconds, reopen; 108–110 blazing raise, open, close |
| Floor moves and floor/texture changes | `W1` | 5 raise toward the lowest adjacent ceiling; 19 lower toward the highest adjacent floor; 22 raise a platform to the next floor and copy its texture; 30 raise to the shortest adjacent texture height; 36 turbo-lower; 37 lower-and-change; 38 lower to the lowest neighboring floor; 56 raise-and-crush; 58 raise 24; 59 raise 24 and change; 119 raise to the next floor; 130 turbo-raise |
| Lift and platform actions | `W1` | 10 down, wait, up, stay; 53 perpetual raise; 54 stop platforms; 121 blazing down, wait, up, stay |
| Ceiling and composite plane actions | `W1` | 6 fast crush-and-raise; 25 crush-and-raise; 40 raise ceiling to highest and lower floor to lowest; 44 lower to eight units above the floor without damage; 57 stop ceiling movers; 141 silent crush-and-raise |
| Build stairs | `W1` | 8 normal stairs; 100 turbo stairs |
| Set or animate light | `W1` | 12 brightest neighboring light; 13 full light (255); 17 start strobing; 35 set to 35; 104 set tagged sectors to their darkest adjacent light |
| Teleport | `W1` | 39 any eligible actor; 125 monster-only |
| Close, raise, open or blaze a tagged door | `WR` | 75 close; 76 close then reopen; 86 open-and-stay; 90 raise, wait, close; 105–107 blazing raise, open, close |
| Floor moves and floor/texture changes | `WR` | 82 lower to lowest neighboring floor; 83 lower toward the highest adjacent floor; 84 lower-and-change; 91 raise toward the lowest adjacent ceiling; 92 raise 24; 93 raise 24 and change; 94 raise-and-crush; 95 raise a platform to next floor and change; 96 raise to texture height; 98 turbo-lower; 128 raise to next floor; 129 turbo-raise |
| Lift and platform actions | `WR` | 87 perpetual raise; 88 down, wait, up, stay; 89 stop platforms; 120 blazing down, wait, up, stay |
| Ceiling actions | `WR` | 72 lower to eight units above the floor without damage; 73 crush-and-raise; 74 stop ceiling movers; 77 fast crush-and-raise |
| Set light | `WR` | 79 set to 35; 80 brightest neighboring light; 81 full light (255) |
| Teleport | `WR` | 97 any eligible actor; 126 monster-only |
| Exit | `WR` | 52 finish the level; 124 take the secret exit |

The normal door wait is 150 Doom tics. Blazing doors move four times as fast
as ordinary doors. Special 40 tries the ceiling operation first and the floor operation second.
A ceiling mover started by the first operation occupies the classic sector
slot, so the floor attempt skips that sector. A linedef's tag selects sectors, while each operation
chooses its destination from adjacent sector heights, textures or tags as
specified above.

### Use actions

| Behavior | Trigger | Numbers |
|---|---|---|
| Manual, back-sector doors | `DR` | 1 raise, wait, close; 26–28 the same with blue, yellow, or red key; 117 blazing raise |
| Manual, back-sector doors | `D1` | 31 open-and-stay; 32–34 open-and-stay with blue, red, or yellow key; 118 blazing open-and-stay |
| Tagged doors | `S1` | 29 raise, wait, close; 50 close-and-stay; 103 open-and-stay; 111–113 blazing raise, open, close; 133, 135, 137 blazing open with blue, red, or yellow key |
| Tagged doors | `SR` | 42 close-and-stay; 61 open-and-stay; 63 raise, wait, close; 99, 134, 136 blazing open with blue, red, or yellow key; 114–116 blazing raise, open, close |
| Floors and platforms | `S1` | 14 raise platform 32 and change; 15 raise platform 24 and change; 18 raise floor to next neighboring floor; 20 raise platform to next floor and change; 23 lower to lowest neighboring floor; 55 raise-and-crush; 71 turbo-lower; 101 raise toward the lowest adjacent ceiling; 102 lower toward the highest adjacent floor; 131 turbo-raise; 140 raise 512 units |
| Floors and platforms | `SR` | 45 lower toward the highest adjacent floor; 60 lower to lowest neighboring floor; 64 raise toward the lowest adjacent ceiling; 65 raise-and-crush; 66–67 raise platform 24 or 32 and change; 68 raise platform to next floor and change; 69 raise floor to next neighboring floor; 70 turbo-lower; 132 turbo-raise |
| Lifts and stairs | `S1` | 7 build stairs; 21 down, wait, up, stay; 122 blazing down, wait, up, stay; 127 turbo stairs |
| Lifts | `SR` | 62 down, wait, up, stay; 123 blazing down, wait, up, stay |
| Ceiling actions | `S1` | 41 lower ceiling to floor; 49 crush-and-raise |
| Ceiling actions | `SR` | 43 lower ceiling to floor |
| Donut | `S1` | 9 raise the donut ring and change its floor to the surrounding ring's |
| Light | `SR` | 138 full light (255); 139 set to 35 |
| Exit | `S1` | 11 finish the level; 51 take the secret exit |

Manual lines use their back sector and do not exchange switch textures. Key
doors accept either the matching card or skull. Switch doors and other tagged
actions use the line's tag. Door, platform, floor and ceiling switches request texture changes only when
their action starts. Light switches 138 and 139 request feedback even when
no sector matches. Repeatable buttons restore their textures after 35 tics.

### Gun actions and continuous effect

| Behavior | Trigger | Numbers |
|---|---|---|
| Raise a tagged floor toward the lowest adjacent ceiling | `G1` | 24 |
| Open a tagged door and stay open | `GR` | 46 |
| Raise a tagged platform to the next floor and change its texture | `G1` | 47 |
| Advance the first sidedef’s horizontal texture offset by one texel each tic | Effect | 48 |

The attack specials request switch feedback even when no mover starts. Doom's
monster-attack exception is special 46. Special 48 is not activated by
crossing, use or attack; it scrolls continuously while its line effect is
present.

### Source audit and cross-checks

The primary authority is the pinned Doom 1.10 source checkout named above:
[`P_CrossSpecialLine`, `P_ShootSpecialLine`, and sector setup in `p_spec.c`](https://github.com/id-Software/DOOM/blob/a77dfb96cb91780ca334d0d4cfd86957558007e0/linuxdoom-1.10/p_spec.c),
[`P_UseSpecialLine` in `p_switch.c`](https://github.com/id-Software/DOOM/blob/a77dfb96cb91780ca334d0d4cfd86957558007e0/linuxdoom-1.10/p_switch.c),
and the door speed, waits and key behavior in
[`p_doors.c`](https://github.com/id-Software/DOOM/blob/a77dfb96cb91780ca334d0d4cfd86957558007e0/linuxdoom-1.10/p_doors.c).
The floor, ceiling, platform, stairs, teleport and light handlers in their
`p_floor.c`, `p_ceilng.c`, `p_plats.c`, `p_telept.c` and `p_lights.c` modules
confirm the operation names and geometric prerequisites. These links support
observed Doom 1.10 behavior; they do not imply that every behavior is
implemented by Redlink.

Cross-checks used the Doom-derived [`room` revision][room-revision] at commit
`ef803d00f3dd5b2aad93648f65efbaa625f303a9`. Its [`p_spec.c`][room-p-spec-c]
and Rust [`p_spec.rs`][room-p-spec-rs] and [`p_switch.rs`][room-p-switch-rs]
preserve the same action IDs and trigger split. The independent `room4doom`
checkout at
`5a07fcb8d30e429fabe0bd699748418b5a1e19fc`, particularly
`tools/rbsp/src/special_encode.rs` and `gameplay/src/env/activate.rs`, was used
to cross-check once/repeatable, switch/manual, monster-only teleport and key
door distinctions. These are corroborating implementations, not the source
of the inventory; discrepancies are resolved against the pinned Doom source.

[room-revision]: https://github.com/sunsided/room/tree/ef803d00f3dd5b2aad93648f65efbaa625f303a9
[room-p-spec-c]: https://github.com/sunsided/room/blob/ef803d00f3dd5b2aad93648f65efbaa625f303a9/vendor/doomgeneric/p_spec.c
[room-p-spec-rs]: https://github.com/sunsided/room/blob/ef803d00f3dd5b2aad93648f65efbaa625f303a9/room/src/doom/p_spec.rs
[room-p-switch-rs]: https://github.com/sunsided/room/blob/ef803d00f3dd5b2aad93648f65efbaa625f303a9/room/src/doom/p_switch.rs

## Boom numbered linedefs

These numbers exist under Boom rules and later ones. Boom gave most of Doom's actions the triggers they lacked, so each
row names Doom's number for the same action. Players alone set them off, except for the [teleports](#boom-teleports).

| Same action as | `W1` | `WR` | `S1` | `SR` |
|---|---|---|---|---|
| 140 raise floor 512 | 142 | 147 | | 178 |
| 58 raise floor 24 | | | 161 | 180 |
| 59 raise floor 24 and change | | | 160 | 179 |
| 30 raise floor by shortest lower texture | | | 158 | 176 |
| 37 lower floor to lowest and change | | | 159 | 177 |
| 15 raise platform 24 and change | 143 | 148 | | |
| 14 raise platform 32 and change | 144 | 149 | | |
| 53 perpetual lift | | | 162 | 181 |
| 54 stop lifts | | | 163 | 182 |
| 9 donut | 146 | 155 | | 191 |
| 7 build stairs | | 256 | | 258 |
| 100 turbo stairs | | 257 | | 259 |
| 41 lower ceiling to floor | 145 | 152 | | |
| 44 lower ceiling to 8 above floor | | | 167 | 187 |
| 6 fast crusher | | | 164 | 183 |
| 25 crusher | | | | 184 |
| 141 silent crusher | | 150 | 165 | 185 |
| 57 stop ceilings | | | 168 | 188 |
| 16 close door, open after 30 seconds | | | 175 | 196 |
| 12 brightest neighboring light | | | 169 | 192 |
| 13 full light | | | 171 | |
| 35 light 35 | | | 170 | |
| 17 start strobing | | 156 | 172 | 193 |
| 104 darkest neighboring light | | 157 | 173 | 194 |

These have no counterpart in Doom:

| Action | `W1` | `WR` | `S1` | `SR` |
|---|---|---|---|---|
| Lower floor to the next lower neighboring floor | 219 | 220 | 221 | 222 |
| Lower ceiling to the lowest neighboring ceiling | 199 | 201 | 203 | 205 |
| Lower ceiling to the highest neighboring floor | 200 | 202 | 204 | 206 |
| Copy the flat and special of the sector in front of the line to the floor | 153 | 154 | 189 | 190 |
| Copy the flat and special of a neighbor level with the floor | 239 | 240 | 241 | 78 |
| Toggle floor between its height and the ceiling at once | | 212 | | 211 |
| Elevator up to the next higher neighboring floor | 227 | 228 | 229 | 230 |
| Elevator down to the next lower neighboring floor | 231 | 232 | 233 | 234 |
| Elevator to the floor in front of the line | 235 | 236 | 237 | 238 |
| Raise ceiling to the highest and lower floor to the lowest | | 151 | 166 | 186 |

The copying lines move nothing. Without a level neighbor, 78 and 239 to 241 leave the sector alone, but still press
their switch.

Two of Doom's own combinations differ here. Special 40 only raises the ceiling, as its floor half never worked. Switches
166 and 186 lower the floor only when no ceiling could start, although Boom's reference says they do both.

### Boom teleports

Monsters may use these, too. Those for monsters alone refuse players.

| Action | `W1` | `WR` | `S1` | `SR` |
|---|---|---|---|---|
| Same action as 39, teleport | | | 174 | 195 |
| Teleport silently to a destination | 207 | 208 | 209 | 210 |
| Teleport monsters alone silently to a destination | 268 | 269 | | |
| Teleport silently to a line's front | 243 | 244 | | |
| Teleport silently to a line's back | 262 | 263 | | |
| Teleport monsters alone silently to a line's front | 266 | 267 | | |
| Teleport monsters alone silently to a line's back | 264 | 265 | | |

The lines that teleport to a line pair with the first other two-sided line that has their tag, and need one. Without a
tag, the others and Doom's own four find the destination in the first untagged sector that holds one. Boom refuses that
to 268 and 269.

### Boom light transfer

These work from the start of the level, on the sectors with the line's tag.
[Light transfer](architecture/line-specials.md#light-transfer) says how bodies are lit there.

| Line | Lights by the sector in front of the line |
|---|---|
| 213 | The floor |
| 261 | The ceiling |

### Boom translucency

Line 260 draws the middle texture of the two-sided lines with its tag translucent, from the start of the level; with tag
0, its own. See [Translucent lines](architecture/line-specials.md#translucent-lines).

### MBF sky transfer

These work from the start of the level, on the sectors with the line's tag. The sky is the upper texture of the line's
front side; see [Sky transfer](architecture/line-specials.md#sky-transfer).

| Line | Draws the texture |
|---|---|
| 271 | As it is |
| 272 | Mirrored, as Doom draws its own skies |

### Boom deep water

Line 242 gives the sectors with its tag a second floor and ceiling, those of the sector in front of the line, from the
start of the level. See [Deep water](architecture/line-specials.md#deep-water).

### Boom friction

Line 223 gives the sectors with its tag a friction by the line's length, from the start of the level: ice above 100 map
units, mud below, and a normal floor at 100. It works only while the sector's type has the friction bit (256).
[Friction](architecture/line-specials.md#friction) says how bodies move on both.

### Boom wind, currents and points

These work from the start of the level, in the sectors with the line's tag whose type has the pusher bit (512). The
longer the line, the harder they push.
[Wind, currents and points](architecture/line-specials.md#wind-currents-and-points) has the numbers.

| Line | Pushes |
|---|---|
| 224 | Wind in the line's direction, half as hard on the floor as in the air |
| 225 | A current in the line's direction, on the floor alone |
| 226 | Away from thing 5001 or toward thing 5002 in the sector, less with the distance |

### Boom scrollers

These work from the start of the level, like Doom's 48. The line points where things scroll, a 32nd of its length each
tic. The control sector is the one in front of the line: a displacement scroller moves only while that sector's floor or
ceiling does, and an accelerative one gains speed from it.

| Scrolls | Constant | Displacement | Accelerative |
|---|---|---|---|
| Ceilings of the tagged sectors | 250 | 245 | 214 |
| Floors of the tagged sectors | 251 | 246 | 215 |
| What stands on the floors of the tagged sectors | 252 | 247 | 216 |
| Floors of the tagged sectors and what stands on them | 253 | 248 | 217 |
| Front walls of the other lines with the tag | 254 | 249 | 218 |
| Front wall of this line, one texel to the right | 85 | | |
| Front wall of this line, by its texture offsets | 255 | | |

### Boom exits

| Action | `G1` |
|---|---|
| Same action as 11, finish the level | 197 |
| Same action as 51, take the secret exit | 198 |

Only the player's shots trigger them. They click as any switch does, and only with a switch texture.

### Sources

`P_CrossSpecialLine` and `P_ShootSpecialLine` in `p_spec.c` and `P_UseSpecialLine` in `p_switch.c` of
[PrBoom+](https://github.com/coelckers/prboom-plus), checked against Team TNT's
[BOOMREF.TXT](https://github.com/fragglet/boomref/blob/trunk/boomref.txt).

## Verification

Translation tests in
[`decode.rs`](../crates/engine/src/specials/decode/tests.rs) check
classic number coverage, generation availability, triggers, monster
permissions, door parameters, sector effects, and generalized decoding. The
sector-mover architecture document records implemented behavior, measured
map results, and exclusions. Update those records when support changes.
