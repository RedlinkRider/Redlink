# Level exits, intermission and finale

This document records what happens from a level's exit to the start of the next one, and at the end of a game. What
requests an exit is in [Exits](line-specials.md#exits).

The app consumes player exit requests through Doom I and Doom II campaign routes, preserves player resources across
maps, and loads destinations from the already mounted resource stack. IWAD profiles declare whether their campaigns use
episode maps or numbered maps; Freedoom Phase 2 keeps its distinct profile while using the numbered-map layout. The
engine's `Intermission` runs the stats, next location and finale in tics and names the next map; the app draws the page
it shows. The 320×200 composition scales per axis to fill the viewport, including the original 50/320 left and right
margins. Pages use IWAD backgrounds, labels, fonts and number patches.

The stats page counts kills, items and secrets up by 2% a tic and the time and par time by three seconds a tic, pausing
a second before each, as `WI_updateStats` does; Attack or Use shows them in full, and a second press advances. Par times
come from the map's `UMAPINFO` entry, a patch or the definitions crate's `par_seconds`, in this order. The next-location page also advances after four seconds. In Doom's
first three episodes, the episode map animates behind both pages from the definitions crate's `episode_map` data. The
next-location page splats the finished levels, and the secret level once a secret exit was taken, and blinks the "you
are here" pointer at the level entered.

`MapExitRoute` holds where an exit leads. A `UMAPINFO` entry's `next` and `nextsecret` replace the original's maps. With
an entry but no `nextsecret`, the secret exit leads where the normal one does, even on `MAP15` or `E1M3`; the
specification asks for that, though Helion keeps the original's secret map. A `next` on the last map of a game or an
episode cancels the ending there: its story still shows, and then the map loads. Maps the original does not number, such
as `MAP00`, `MAP100` or `E5M1`, are followed by the next number if they have an entry.

The `exitpic` of a level's `UMAPINFO` entry replaces the picture behind its tallies, and the next level's `enterpic` the
one behind the page that names it; without an `enterpic` the last `exitpic` stays. Such a picture has no episode map
with animations and marks on it.

ID24's `exitanim` and `enteranim` go before these pictures, each for its own page. They name [interlevel lumps](resources.md#gameconf-and-json-lumps): a background with animations of the WAD's own instead of the episode map's. `InterlevelPage` in the engine decides once, when the intermission starts, which animations show, and runs their frames with random numbers of its own. A lump that cannot be used gives the original's background, not the picture of `exitpic` or `enterpic`; the specification rules that out. While a page shows, the song of its lump plays; the same song for both pages goes on without a restart, and without the lump of the song the usual one plays.

A level's title on these pages is the picture its `UMAPINFO` entry names (`levelpic`), or else the entry's `levelname`
with the `author` below it, in the small font. Such a title breaks into lines and shrinks, to half size at most, until it
leaves the tallies their place; what is still too long ends in `...`. Without either key the original's `WILV` and
`CWILV` pictures stand.

Use restarts the level for a dead player inside `World::advance`, which tells the app to reset its view. Dying clears
the secret exit, as the original's player rebirth does.

The finale types its story text over a tiled flat at three tics a character, from the definitions crate's `finale_text`
data and the original strings. In Doom the text stands 250 tics once typed, then wipes to the end picture, or after
episode 3 to the bunny scroll and its spelled-out end, as `F_Ticker` and `F_BunnyScroll` do. In Doom II, Attack or Use
after 50 tics moves on; after MAP30 it wipes to the cast call.

A story that does not fit its page, whichever WAD or patch it is from, shrinks, to half size at most. If that is not
enough, lines that are too long break between words and the page scrolls as it is typed. The original lets such a text
run off the page; all of its own stories fit and stay as they are.

A `UMAPINFO` entry tells its own story after either exit (`intertext`, `intertextsecret`) or takes the original's away
(`clear`), over the flat or, if no flat has the name, the picture of its `interbackdrop`, and with the song of its
`intermusic`, which plays on over an end picture. Without a backdrop it uses the original's flat after that map, or else
`FLOOR4_8`. The pictures decode with the level, so no page has to wait for them.

`MapExitRoute` also holds how the game ends. The original's endings come after `MAP30` (the cast call), `E3M8` (the
bunny) and the other `ExM8` maps (a picture). A `UMAPINFO` entry can ask for any of them after any map, or for a picture
of its own, with `endgame`, `endpic`, `endcast` and `endbunny`; the last of these keys counts, and `false` lets the game
go on. They only count for the normal exit, and the page that names a next map is left out. `nointermission` says
whether the tallies show before an ending; without it only the `ExM8` maps leave them out.

ID24's `endfinale` names a lump with [an ending of the WAD's own](resources.md#gameconf-and-json-lumps), which goes
before all of these; if the lump cannot be used, they count. Its cast call shows the frames that the lump lists for each
member over and over until a press shows those of its death. Its pictures and the bunny's page work like the original's,
with other pictures and sounds. If the lump sets `donextmap` and there is a next map, that follows: after a press on a
picture or the bunny's page, or once the last member of the cast has died.

The definitions crate's `CAST_CALL` data names each actor class in `castorder`'s order; each walks its `See` states,
attacks after twelve state changes, alternating melee and missile, and dies on Attack or Use, as `F_CastTicker` and
`F_CastResponder` do. The original restarts the cast when Attack or Use is pressed and kills on other keys; Redlink
kills on Attack or Use. Each frame is drawn front on over `BOSSBACK`, mirrored when its lump stores it as another
frame's mirror, with the name beneath.
