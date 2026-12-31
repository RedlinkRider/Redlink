# Saved games

Quicksave with F6, quickload with F9, and `--load-game` go through the design below. The engine saves a `World` and goes
on from it with `World::save` and `World::restore`; the app keeps the files. The Load Game and Save Game menus wait for
a design of their own.

## What a save holds

A save holds what play can change in one `World`, and what it takes to load the same map again:

| Part | Saved | Rebuilt or kept |
|---|---|---|
| Game | map name and checksum, WADs, time saved, skill and level options, secret exit taken, maps finished | player settings, compatibility flags |
| Lines | which specials are used up | geometry, flags, tags, sides |
| Sectors | heights, flats, light, special, sound target | tags, bounding boxes, starting state |
| Actors | every record, with the slot and generation of its ID | blockmap links |
| Movers | doors, floors, platforms, ceilings, lights, switches, tics played | the part of a tic already elapsed |
| Things | which are picked up, keys still there | positions, types, flags |
| Player | body, inventory, keys, weapon, mouse clicks counted | sounds not played yet, weapons the game lacks |
| Automap | lines already shown | marks, zoom |
| View | how far the player looks up or down | free-flight camera |
| Random numbers | position in the sequence and count drawn | |

Loading starts the map as a new game does, through the campaign's background loader, and then puts the saved state over
it, still in the background. The save stays small, the lookup grids are always right, and no second way of starting a
level is needed.

A save that does not fit ends the load there, as with any map that cannot be loaded, so the running game goes on.
`--load-game` has no running game to keep: Redlink ends with the error. It logs a warning when the WADs differ.

A save is taken between tics. Hits, line uses and boss deaths are queued and taken within one tic, so none of them has
to be saved. Actor IDs keep their slot and generation, because targets, missiles and the boss brain refer to them.

The test for all of this: a level played on after loading must match, tic by tic, the same level played on without.

## Format

The state types derive Serde's traits, and the file is JSON.

* **Against separate records for the file.** They would keep the engine's types out of the format, at the price of a
  second copy of about 30 types. A field added to one and forgotten in the other would be lost without an error.
* **Against a compact binary format.** Those usually store an enum by its position, so a new actor class would silently
  change the meaning of old saves. JSON stores names, and a save can be read when something goes wrong. JSON cannot hold
  infinite numbers; the saved state has none.

An actor's [flags](actors.md#flags) are saved as one number, with the original's bits. Its state is saved as its class,
the [number of its state](actors.md#definitions) and the tics left in it. A state has no other name, and the numbers are
the original's, so they never change. On loading, the number is looked up in the [level's
definitions](actors.md#definitions); a save with a state they do not have is refused as damaged.

The file starts with a format number. A save with another number is refused with a message, as `G_DoLoadGame` refuses
one from another version of the game. A change to the saved types normally needs a new number, and a test holding a sample
save shows when; until others play Redlink, the number stays. A damaged save, or one that does not fit the loaded map, leaves the running game as it is and says so in a
message.

## The map and the WADs

Sectors, lines and actors are saved by number, so a save only fits the map it was made on. It records:

* the MD5 checksum of the map's things, lines, sides, sectors and the vertices its lines use, from
  `DecodedMap::checksum`. The node lumps and the vertices node builders add are left out: building the nodes again does
  not change what the numbers mean.
* the name and MD5 checksum of each mounted WAD and each `--deh` file.

If the map differs, Redlink lists the expected WADs and asks "Are you sure?". If the map matches but the WADs differ, as
with an added music WAD, the save loads with a notice.

## Quicksave and quickload

F6 saves to the next quicksave slot and F9 loads the newest quicksave. There are five slots by default, and
`redlink_quicksave_slots` sets their number, from 1 to 99. F6 takes a free slot first and then replaces the oldest
quicksave. Both keys ask Y/N first, as in the original; with Options > General Settings > Confirm Quicksave off
(`redlink_confirm_quicksave 0`) they act at once. With fewer slots than before, the files above the new number stay, and
F9 still finds them.

The question before a save names the quicksave it replaces, by map and age. F9 reads the file before it asks, so a
changed map brings one question, not two. While a saved game loads, the running one goes on, as with `IDCLEV`; if the
load fails, a message says why over the running game.

A save is small and quick: a level with 4,301 actors makes a file of 4.3 MB, written in about 10 ms. Recognizing the
map takes longer on the largest ones, about 35 ms there.

The files are in the folder `--save-dir` names, or in `saves` beside the configuration file. As in the original, saving
works only in a level, and a dead player may save too. Each file is written under another name and then renamed, so a
failed write never costs an older save. Browser builds have no folder, so the keys do nothing there.
