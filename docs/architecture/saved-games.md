# Saved games

This is the design for saving and loading. So far the engine can save a `World` and go on from it, with `World::save`
and `World::restore`, and the app can write and read quicksave files and start from one with `--load-game`; the keys are planned. Quicksave and quickload come first. The Load Game and Save Game
menus wait for a design of their own.

## What a save holds

A save holds what play can change in one `World`, and what it takes to load the same map again:

| Part | Saved | Rebuilt or kept |
|---|---|---|
| Game | map name and checksum, WADs, time saved, skill and level options, secret exit taken | player settings, compatibility flags |
| Lines | which specials are used up | geometry, flags, tags, sides |
| Sectors | heights, floor flat, light, special, sound target | tags, bounding boxes, starting state |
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

An actor's state is saved as its class, state label and position in the sequence, and looked up again when loading.

The file starts with a format number. A save with another number is refused with a message, as `G_DoLoadGame` refuses
one from another version of the game. Any change to the saved types needs a new number, and a test holding a sample save
shows when. A damaged save, or one that does not fit the loaded map, leaves the running game as it is and says so in a
message.

## The map and the WADs

Sectors, lines and actors are saved by number, so a save only fits the map it was made on. It records:

* the MD5 checksum of the map's things, lines, sides, sectors and the vertices its lines use, from
  `DecodedMap::checksum`. The node lumps and the vertices node builders add are left out: building the nodes again does
  not change what the numbers mean.
* the name and MD5 checksum of each mounted WAD.

If the map differs, Redlink lists the expected WADs and asks "Are you sure?". If the map matches but the WADs differ, as
with an added music WAD, the save loads with a notice.

## Quicksave and quickload

F6 saves to the next quicksave slot and F9 loads the newest quicksave. There are five slots by default, and
`redlink_quicksave_slots` sets their number, from 1 to 99. F6 takes a free
slot first and then replaces the oldest quicksave. By default both keys ask Y/N first, as in the original; a setting
makes them act at once. With fewer slots than before, the files above the new number stay, and F9 still finds them.

The files are in the folder `--save-dir` names, or in `saves` beside the configuration file. As in the original, saving
works only in a level, and a dead player may save too. Each file is written under another name and then renamed, so a
failed write never costs an older save. Browser builds have no folder, so the keys do nothing there.

## Order of work

1. Definitions that can be named in a save.
2. Actors and random numbers.
3. Sectors, line specials and sector movers.
4. The player, then the whole `World`, with the test above.
5. Checksums of the map and the mounted WADs.
6. The file: format number, folder, slots and safe writing.
7. Loading through the campaign loader, and `--load-game`.
8. F6 and F9, with their prompts and messages.
