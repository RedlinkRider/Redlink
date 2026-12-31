# Original tables

The files in `crates/definitions/data/` hold the original game's numbered tables, which DeHackEd patches address. They
hold facts and numbers only: no engine code, and none of the original's tables of random numbers or angles.

| File | Holds | Rows of Doom | Rows of Boom and MBF |
|---|---|---|---|
| `states.txt` | sprite, frame, tics, action function and next state | 0 to 966, `states` in `info.c` | 967 to 1075 |
| `things.txt` | properties, first states, sounds and flags | 1 to 137, `mobjinfo` in `info.c` | 138 to 144 |
| `sprites.txt` | sprite names | 0 to 137, `sprnames` in `info.c` | 138 to 143 |
| `sounds.txt` | sound names | 1 to 108, `S_sfx` in `sounds.c` | 109 to 113 |
| `music.txt` | song names | 1 to 67, `S_music` in `sounds.c` | none |
| `cheats.txt` | codes, and their names in patches | 17 in `st_stuff.c` and `am_map.c` | none |
| `weapons.txt` | ammunition, first states and how they are chosen | 0 to 8, `weaponinfo` in `d_items.c` | none |
| `ammunition.txt` | the most to carry, what a clip gives and what the player starts with | 0 to 3, `maxammo` and `clipammo` in `p_inter.c`, `G_PlayerReborn` | none |

- **Source of the rows of Doom:** id Software's `linuxdoom-1.10`, from the [released Doom
  source](https://github.com/id-Software/DOOM). Its README says "Licensed under the GNU General Public License 2.0". Its
  file headers still carry the older DOOM Source Code License notice. The rows rest on the same reading as "GPL 2 or
  later", and the same open point, as the [original strings](original-strings.md).
- **Source of the rows of Boom and MBF:** `prboom2/src/info.c` and `sounds.c` of
  [PrBoom+](https://github.com/coelckers/prboom-plus), as of 2026-12-27, whose headers grant the GPL version 2 or any
  later version. It carries on Boom's and MBF's own tables. Its copyright holders are id Software, Chi Hoang, Lee
  Killough, Jim Flynn, Rand Phares and Ty Halderman; Jess Haas, Nicolas Kalkhof, Colin Phipps and Florian Schulze; and
  Neil Stevens and Andrey Budko.
- **Extraction:** a script read the tables and wrote them in Redlink's own format on 2026-12-27. C names became numbers,
  and frame numbers became letters with a mark for full brightness.
- **From code instead of tables:** the `fast` mark is on the states `G_InitNew` halves on Nightmare. The ammunition per
  shot comes from `P_CheckAmmo`, `A_FireShotgun2` and `BFGCELLS`. What a monster leaves on dying comes from
  `P_KillMobj`, the fast speed of missiles from `G_InitNew`, and the limits on when a monster fires from
  `P_CheckMissileRange`.
- **Class names** are those Redlink already had, and for the other things the ones the Doom community uses, in the order
  [Helion](https://github.com/Helion-Engine/Helion) lists them.
- **How weapons are chosen** comes from the values that the ID24 specification lists for the original's weapons. They
  put `P_PlayerThink` and `P_CheckAmmo` into numbers. That the chainsaw bars the fist unless berserk comes from
  `P_PlayerThink` itself.
- **Left out:** the two unused numbers of a state, which are 0 in every row, the volume priorities and links of sounds,
  and Boom's `TRANSLUCENT` flag on 17 things.

## Tables of ID24

The files in `crates/definitions/data/id24/` hold what the ID24 standard adds, under the negative numbers that patches use
for it.

| File | Holds | Rows |
|---|---|---|
| `states.txt` | as above, and the numbers that action functions take | 465 |
| `things.txt` | as above, and groups, respawning and what items give | 61 |
| `sprites.txt` | sprite names | 44 |
| `sounds.txt` | sound names | 37 |
| `weapons.txt` | as above | 2 |
| `ammunition.txt` | as above | 1 |

- **Source:** `source_code_reference/id24data.cpp` of the [ID24
  specification](https://github.com/doom-cross-port-collab/id24), "ID24 data tables and supporting code 0.99.1".
  Copyright id Software; its header grants the GPL version 2 or any later version.
- **Extraction:** a script read the tables and wrote them in the format above on 2026-12-30. A second script, which
  goes by the order of the C fields instead of their comments, found no row that differs.
- **Changed numbers:** the C tables count the original's own projectile and splash groups first, so theirs are higher by 2
  and by 1 than the numbers a patch gives. The tables here have the numbers of patches.
- **Names:** ID24 gives its states none. Those of things are the titles in its source in one word, except for
  `ID24Fuel` and `ID24CalamityBlade`, which are Helion's.
- **Left out:** fields with the same value in every row, such as the melee range, and the unused fields of sounds.
- **Weapons:** the first states, ammunition per shot and flags of both are those of the same source. How much fuel there
  is to carry and to find is Helion's, as neither the specification nor its source says it.

## Comparison

The text colors in `crates/resources/src/translations/mod.rs` are ranges of the palette, such as "160 to 167". They were
read on 2026-12-31 off the lumps `CRBRICK` to `CRWHITE`, which Boom brings and Woof still has; the lumps themselves were
not copied.

On 2026-12-27 a script compared every row with two other projects:

- **PrBoom+** has the same 967 states, 137 things, 138 sprites and 108 sounds as id's source, but for `TRANSLUCENT`.
- **[DoomTools](https://github.com/MTrop/DoomTools)** (MIT) has the same 1,076 states and 144 things, but for the rows
  below. Its marks for MBF21's `SKILL5FAST` are on the same 13 states as `fast`. Nothing was copied from it.

| Row | Here, as in PrBoom+ | DoomTools |
|---|---|---|
| State 967, `TNT1` | next state 967 | next state 0 |
| State 968, `GRENADE` | frame A, next state 968 | frame B, next state 965 |
| Things 138 and 139, `PUSH` and `PULL` | radius and height 8, less than a map unit | 0 |
| Thing 140, `DOGS` | radius 12, as in Helion | 11 |
