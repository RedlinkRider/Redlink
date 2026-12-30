# Original game strings

Redlink's language data (`crates/definitions/language/`) holds the original game's text strings verbatim under their
source names. No engine code is included. The original's
numbered tables of states and things have [a record of their own](original-tables.md).

- **Source:** id Software's `linuxdoom-1.10/d_englsh.h`, from the released Doom source
  (https://github.com/id-Software/DOOM).
- **Extraction:** each `#define` with a string value, its macro concatenations resolved, such as `PRESSYN` inside
  `NIGHTMARE`. The text is otherwise unchanged.
- **Quit messages:** the Doom and Doom II lines of `endmsg` in `dstrings.c`, which have no source names, are named
  `QUITMSG1` to `QUITMSG7` and `QUITMSG8` to `QUITMSG14` as in the community `LANGUAGE` convention. The release's list
  lacks the comma between the last Doom line and the first Doom II line, which joins them; they are kept apart as the
  executables show them. The unused Final Doom and debug lines are not included.
- **Finale pictures:** the flats behind the finale texts and the picture behind the cast call are literals in
  `f_finale.c`. They have the names Boom gave them, `BGFLATE1` to `BGFLAT31` and `BGCASTCALL`, as patches use those.
- **Licence as found:** the release's README says "Licensed under the GNU General Public License 2.0" and ships the GPL
  v2 text. The file headers still carry the older DOOM Source Code License notice.
- **Owner decision (2026-12-09):** the strings are taken as GPL-2.0-or-later, which Redlink's GPL-3.0-only may include,
  as other GPL-3 Doom ports include them.
- **Open point:** the release states no explicit "or any later version" grant. Confirm that reading before a public
  release.
- **Files:** `common.txt` holds what every game shares. `doom.txt`, `doom2.txt`, `tnt.txt` and `plutonia.txt` hold each
  game's own strings. An IWAD profile names its game mission, which looks up its own files, then the common one; TNT
  and Plutonia also read `doom2.txt` for the quit messages and cast names. No game finds another game's strings.
  `boom.txt` holds messages that Boom added for every game, which have [another
  source](../third-party-notices.md#room4doom-gameplay-message-text). `id24.txt` holds the twelve strings of the [ID24
  specification](https://github.com/doom-cross-port-collab/id24) 0.99.2, whose own code is under the GPL version 2 or later.
- **Overrides:** a `DEHACKED` lump or a file of `--deh` replaces strings by name or by their text; a mounted
  `LANGUAGE` lump will do so later. IWAD text is never bundled.
