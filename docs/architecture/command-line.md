# Command-line architecture

This document establishes the initial command-line design for Redlink. The interface should be familiar to Doom players
without making historical argument parsing conventions part of the engine architecture.

## Decision

The `redlink` executable uses `clap` for typed argument parsing, generated help and input validation. `clap` is used
under its MIT license option. Its default features are disabled; Redlink enables only the features required for derives,
help, usage and useful parse errors.

Command-line parsing belongs to the application boundary. Parser-owned values are converted into a Redlink-owned launch
request before engine initialization. Engine, resource and rendering crates must not depend on `clap` or inspect process
arguments.

The current command-line dependency direction is:

```text
redlink application
        |
        v
redlink-resources
        |
        v
   crustywad
```

The application may coordinate resource mounting and present resource diagnostics. Resource and parser crates must not
depend on the application or own command-line presentation policy.

Redlink uses conventional long options such as `--iwad` as the canonical spelling. A small compatibility layer
normalizes recognized, established Doom spellings such as `-iwad`, `-file`, `-warp` and `-skill`. Unknown options remain
errors. This provides familiar launch commands without copying another port's parser or accepting an unbounded
compatibility language.

## Initial option surface

The initial parser reserves these launch concepts:

* base data selection with `--iwad`;
* ordered add-on loading with `--file`;
* initial map and skill selection with `--warp` and `--skill`;
* configuration and save locations with `--config` and `--save-dir`;
* audio controls with `--no-sound`, `--no-sfx` and `--no-music`;
* diagnostic verbosity with `--verbose`;
* DeHackEd patches with `--deh`;
* response files with `--response`;
* save loading with `--load-game`;
* gameplay modifiers with `--no-monsters`, `--respawn` and `--fast`; and
* renderer selection with `--renderer`.

Without `--warp` or `--skill`, the game opens at the title screen, as the original does; either one starts a game at
once. `redlink dev frame-stats` also starts a game, since it measures a map.

`--skill` selects the classic Doom skill number when loading the initial map. The New Game menu offers the five classic
labels and starts the first map of the chosen episode, or of the game without episodes, at the chosen skill. A `UMAPINFO`
lump can add episodes to the menu, for any game, or replace them. The skill
selects map things by their easy, medium, or hard spawn flag. `--no-monsters` leaves out lost souls and
everything that counts as a kill, as in `P_SpawnMapThing`, and remains active across new-game restarts and campaign map
transitions. `--fast` enables fast monsters and `--respawn` enables Nightmare respawn independently of the chosen skill.
Both remain active across new games and map transitions.

`--config FILE` keeps the settings in `FILE` instead of `redlink.cfg` in the platform's configuration folder:
`$XDG_CONFIG_HOME/redlink` or `~/.config/redlink` on Linux, `%APPDATA%\redlink` on Windows and
`~/Library/Application Support/redlink` on macOS. The file holds one `name value` pair a line, as the original's
`default.cfg` does, and is written whenever a setting changes. Names follow the original (`mouse_sensitivity`,
`show_messages`, `screenblocks`, `usegamma`), Boom-family ports (`autorun`) or carry a `redlink_` or `compat_` prefix.
Lines starting with `#` are comments, which are not kept when the file is rewritten. Unknown names and unreadable values
are skipped with a warning. `redlink dev frame-stats` neither reads nor writes the file, so measurements run with the
defaults. The browser build keeps settings for the session only. [`redlink.cfg.example`](../redlink.cfg.example) lists
every setting at its default.

`--renderer` selects the native wgpu backend. It accepts `auto` (the default, which honors `WGPU_BACKEND`), `vulkan`,
`gl`, `dx12` or `metal`. Explicit selection restricts adapter discovery to that backend; the chosen window surface must
still support it.

### Developer switches and tools

The `--dev-*` switches and the `redlink dev` tools belong to the developer tools; their reference is in
[Developer tools](../developer-tools/README.md): the [switches](../developer-tools/switches.md) and the
[tools](../developer-tools/tools.md). The game options and the `--dev-*` switches work both before and after `dev`.

Diagnostics go to standard error. The default level is WARN. Use `--verbose` for INFO, twice for DEBUG, or three times
for TRACE, which nothing uses yet. Nothing is logged on every tic.

| Level | Adds |
| --- | --- |
| WARN | Files, lumps and settings that are skipped or replaced, and failures the game plays on after. |
| INFO | Mounted WADs in order, the recognized base game, the compatibility rules a WAD chose, loading stages, level starts with their size, restarts and exits, and the graphics and audio devices. |
| DEBUG | Unknown and ambiguous IWADs, things left out of a level, special and editor numbers with no effect and how often the map has them, and each changed setting with its old and new value. |

Normal startup
requires a base IWAD recognized by a supported adapter. `redlink dev iwad` can inspect a readable WAD even when startup
would reject it. It reports the detected profile on standard output and can be combined with verbosity flags.

`--iwad`, ordered `--file` mounts, `--warp`, `--skill`, `--no-monsters`, `--fast`, `--respawn`, `--config`, `--save-dir`
and `--renderer` are active. `--warp` accepts an `E#M#` or `MAP##` name, a commercial-style numeric map, or separate
episode and map numbers. With `--skill` alone, Redlink prefers `E1M1` when present and otherwise selects `MAP01`. The
shareware IWAD refuses `--file`, as the original does.

A WAD's `GAMECONF` lump can [bring another main game and more WADs](resources.md#gameconf-and-json-lumps) than those
named. **`--iwad` is then ignored**: if the lump names another main game, and that file lies beside the WAD or beside the
IWAD given, Redlink starts it instead and logs `using the main game that GAMECONF names`. Even `freedoom2.wad` gives way
to a `doom2.wad` in the same folder. If the file is missing or no known main game, `--iwad` counts and a warning is
logged. No option turns this off.

`--no-sound` suppresses audio device output, `--no-sfx`
suppresses sound effects, and `--no-music` suppresses music. The Doom spellings `-nosound`, `-nosfx` and `-nomusic` are
accepted. `--load-game FILE` goes on from a [saved game](saved-games.md) on the map it names, before `--warp` and
`--skill`. The original's `-loadgame` takes a slot number instead. `--deh` applies one or more DeHackEd patches in the
order given, after the `DEHACKED` lumps of the WADs; the original's `-deh` is accepted. A patch file that cannot be read
ends the launch, as with `--file`, while a mistake in a patch is logged with its line and left out. `--response` is a
placeholder that only logs a warning. Supplying a placeholder must produce an explicit diagnostic rather than silently
pretending that its behavior exists. Each option should be activated only with the subsystem implementation and tests
that establish its semantics.

Ordered resource arguments must retain user-supplied order because later mounts can override earlier mounts. Paths are
represented with `PathBuf`; they must not be forced through UTF-8 conversion.

## Compatibility guidance

The common `-iwad`, `-file`, `-warp` and `-skill` vocabulary is documented and used across established ports including
Chocolate Doom, DSDA-Doom and the ZDoom family. Redlink follows those recognizable concepts, but its internal types and
validation remain independently designed.

Do not introduce GZDoom-style `+command` processing until a real console or configuration-variable system defines its
ownership and semantics. Do not silently ignore unknown arguments. Response-file expansion, IWAD search paths and
automatic game detection require separate designs because they involve filesystem policy rather than only syntax.

## Alternatives considered

Hand-written parsing would make single-dash compatibility easy, but would duplicate help generation, validation and
error reporting. It is rejected.

Exposing only historical single-dash options would preserve familiar spelling at the cost of surprising modern CLI
behavior. Redlink instead documents double-dash options and accepts a finite set of legacy aliases.

Adding a `run` subcommand would organize future tooling, but it diverges from the direct launch shape expected of Doom
source ports. The game executable therefore has no required subcommand. Developer tools share one `dev` subcommand,
which sits right after `redlink` as `commit` does in `git commit`, so a tool's name never hides at the end of a long
launch line.
