# Resource and WAD architecture

This document describes the architecture for loading Doom content. It applies to WAD parsing, future archive formats,
lump lookup and the boundary between external data and engine-owned runtime objects.

The design is intentionally incremental. Classic WAD support comes first, but its implementation must not make PK3
resources, UDMF or additional game families require a replacement resource system.

## Decision

Redlink separates resource resolution from container and content parsing.

The dependency direction is:

```text
redlink-scene, redlink-render, redlink-ui
                    |
                    v
            redlink-resources
                    |
                    v
               crustywad
```

`redlink-resources` is the engine-facing policy layer. `crustywad` is the implementation for validated WAD parsing and
reusable Doom-format decoding. Redlink should not create a second low-level WAD parser without a demonstrated
requirement that cannot reasonably be met by contributing to, configuring or wrapping `crustywad`.

This choice does not make `crustywad` responsible for Redlink's runtime architecture. The dependency remains behind the
resource boundary so that mount policy, stable identifiers, diagnostics and engine-specific conversion remain under
Redlink's control.

Redlink uses the released `crustywad` 0.9.6 crate with default features disabled and no optional features enabled. Its
Rust 1.94 minimum supported version is within Redlink's Rust 1.100 baseline. It is available under either MIT or
Apache-2.0. Both options are compatible with Redlink's GPL-3.0-or-later license. A path or Git dependency is appropriate
only for temporary coordinated development and must follow the dependency requirements in [Engineering
standards](../engineering-standards.md).

## Current implementation

`crates/resources` reads WADs only. It accepts a WAD from a path or owned bytes and retains
the internally parsed WAD as the source of raw lump bytes. Parser-specific types do not appear in its public API.

`ResourceStore` is an append-only ordered collection of mounts. It assigns a `MountId` at mount time and identifies an
entry with a `ResourceId` containing both that mount and its directory index. Handles remain valid for the store's
lifetime because mounts are not removed or reordered.

The store currently:

* accepts both IWADs and PWADs; it reports their kind but does not yet enforce a complete game load order;
* classifies canonical `S`, `F`, `P`, `C`, and `TX` marker ranges, including the `SS`, `FF`, `PP`, and `CC` marker
  variants;
* keeps such a range open across the numbered ranges IWADs nest inside it, for example `F1_START`..`F1_END` within
  `F_START`..`F_END`;
* resolves a `(Namespace, LumpName)` to the latest matching non-marker entry, where later directory entries win within a
  WAD and later mounted WADs win across mounts;
* retains original directory spelling and exposes every entry, including markers, in original directory order; and
* returns parser-validated bytes and source-labelled errors.

For digital sound effects, resolve the `DS*` name in the global namespace and pass the selected
`ResourceId` to [`ResourceStore::decode_dmx_sound`](../../crates/resources/src/audio.rs).
An invalid override reports the selected WAD and entry. The caller can still decode an earlier
entry by its own ID. The decoder uses `crustywad` in strict mode and rejects a zero sample rate.
Following Chocolate Doom's [`CacheSFX`](https://github.com/chocolate-doom/chocolate-doom/blob/master/src/i_sdlsound.c),
the declared body must exceed 48 bytes and fit in the lump. The sample slice excludes the first
and last 16 bytes of that body and any bytes beyond it. The decoded sound owns its data and
exposes unsigned 8-bit mono samples at the recorded rate. Mixing and resampling belong to playback.

For MUS music, resolve the selected lump by name in the global namespace and call
[`ResourceStore::decode_mus_score`](../../crates/resources/src/audio.rs). The result owns the score
header, instrument list and typed event stream, including channel and delay fields. Parsing is strict
for malformed headers and events. The 16-byte MUS header ends with a reserved
word after the instrument count, and the instrument list begins at byte 16. The adapter reads the list from that offset because
the current `crustywad` projection starts it two bytes early; malformed or truncated tables produce
an empty instrument list. Score-length overruns are accepted. MUS-to-MIDI conversion and playback
belong to later audio layers.

Standard MIDI lumps use [`ResourceStore::decode_midi_score`](../../crates/resources/src/midi.rs).
The decoder uses `midly` in strict mode and retains header timing (metrical or SMPTE), track
boundaries, delta ticks, channel messages, tempo, end-of-track events and owned metadata or
system-exclusive data. It does not synthesize or play the score.

The parser is midly 0.5.3 with strict validation and optional parallel parsing disabled. Its
Unlicense is GPL-compatible according to [GNU license guidance](https://www.gnu.org/licenses/license-list.html#Unlicense).
The owner approved a version-specific cargo-deny exception. The crate adds no transitive dependencies
with these features. Its manifest declares no minimum Rust version, and Redlink checks it on Rust 1.100.
Decoded zero tempo or clock values remain available to callers, which must validate them before scheduling.

`GENMIDI` is decoded with [`ResourceStore::decode_genmidi`](../../crates/resources/src/genmidi.rs).
Strict parsing requires the OPL signature and complete bank extent, then exposes Redlink-owned
melodic and percussion records with raw operator register values and aligned names. OPL programming
and synthesis belong to the playback layer.

Classic music identifiers are owned by `redlink-definitions`, separate from WAD lookup. Level
selection prefers the `music` of the map's `UMAPINFO` entry, then the map-specific `D_<map>` lump in the global namespace, then uses the classic
identifier fallback for that game edition. The fallback can reuse an earlier episode's track for
original E4 music. A direct `D_E4M1` lump takes precedence when present, as in Freedoom Phase 1.
`ResourceStore::find_music(name, opl_intro)` resolves the supplied lump name in the global
namespace. When OPL music is selected and the requested name is `D_INTRO`, it prefers
`D_INTROA`, falling back to `D_INTRO` if the alternate is absent. This is classic
identifier and lump lookup only. It does not implement `MAPINFO` music metadata, and the lookup
is used by application screen and level transitions.

The `IDMUS` mapping follows the original numeric music identifiers while rejecting invalid
selections safely. Commercial identifiers `01` through `35` select the corresponding Doom II
music, including `33` `READ_M`, `34` `DM2TTL` and `35` `DM2INT`; `00` is invalid. Episodic
identifiers `11` through `39` use the original episode/map arithmetic. The original also maps
`41` through `45` to `INTER`, `INTRO`, `BUNNY`, `VICTOR` and `INTROA`, respectively. `00`, `10`
and other out-of-range values are rejected. Sources are Linux Doom 1.10 `sounds.c`, `s_sound.c`
and `st_stuff.c`; only identifier metadata is represented, with no external instrument or music
tables copied into Redlink.
The resource crate also strictly decodes resolved classic graphics entries into Redlink-owned, renderer-neutral records.
`PLAYPAL` becomes an ordered palette set, pictures and sprites become indexed images with signed draw offsets and
coverage bytes, and flats become opaque 64×64 indexed images. Indexed images can be expanded to RGBA8 without depending
on wgpu. This conversion deliberately accepts a resolved `ResourceId`, so normal cross-mount override policy is applied
before `crustywad` decodes the selected bytes.

Standard PNG decoding is kept in a separate, container- and lump-neutral resource module. It normalizes bounded PNG
pixel data to RGBA8 so future PNG resource types can reuse the decoder. Callers provide the palette context when PNG
pictures are converted into Redlink's indexed renderer format: every pixel gets the closest color of the palette. A
PNG with other colors than those of the palette keeps its own beside them, and so does a wall that such a patch is part
of. The offsets that ZDoom's `grAb` chunk gives a PNG count. Palette sets decode from a specific `PLAYPAL` resource
ID, so projects with multiple mounted games or distinct palette contexts can choose independently. Classic Doom picture
lumps already contain palette indices and need no palette during decoding.

Classic `PNAMES` plus `TEXTURE1`/`TEXTURE2` definitions are composed into a mount-aware wall-texture catalog. Later
definitions replace earlier definitions with the same name, while patch pictures resolve through the final mounted
namespace. This permits a PWAD texture to reuse or override an IWAD patch without synthesizing a merged WAD. A picture
between ZDoom's markers `HI_START` and `HI_END` is a larger version of the picture of its name: a wall texture, flat, sprite or screen picture. `ResourceStore::decode_high_resolution` finds it for that one, unless a WAD mounted later brings a new picture, which it does not stand for. [It is drawn](classic-rendering.md#high-resolution-pictures) at the size and with the offsets of the ordinary picture. As a patch it is only used where nothing else has the name. A mount's
latest `PNAMES` table applies to its texture definitions; a mount without one inherits the last earlier table. The
catalog validates every definition, bounds composites by `crustywad`'s configured pixel limit, and resolves every
referenced patch. Patch pictures decode in parallel across the available cores. A malformed definition or unresolved
patch remains an error; an individual picture that cannot be decoded produces a contextual warning and an opaque
magenta-and-black checker instead. Composite textures keep their declared dimensions, and standalone patch textures use
bounded dimensions from the picture header or a 64×64 fallback when the header is unreadable. The checker is composed
only when its texture is requested, so an unused broken picture does not allocate a full texture image. This keeps the
wall material present and avoids holes in the rendered map. A texture's pixels are composed the first time it is
requested and then cached, because a map uses only some of the textures its WADs define. For the selected map, a
referenced wall name without a `TEXTUREx` definition may resolve directly to a same-named patch picture; normal texture
definitions retain precedence. A lump of 64 KiB that Boom's line 260 names there, or `TRANMAP`, is a table of mixed
colors and counts as no texture; `ResourceStore::translucency` measures how much of the front and of the back color it
shows, as Redlink mixes true colors. So do a colormap that line 242 or one of ID24's 2075 to 2081 names, and a song that one of ID24's music lines names. The catalog returns Redlink-owned indexed
images rather than parser or GPU objects.

Picture decoding preserves the classic absolute post offsets for images up to 255 rows high. Taller pictures resolve a
post's top delta relative to the previous resolved post when the raw delta is at or below it; empty posts still advance
that offset. A resolved post extending beyond the declared image height fails with its resource and column identified.
This conversion stays in `redlink-resources`; `crustywad` retains the validated post records, and wall texture patches
and standalone pictures use the same decoder.

Resolved flat entries also form a separate mount-aware catalog. Map snapshots expose sector flat names plus
renderer-neutral linedef, seg, subsector and BSP-node snapshots, while keeping the parser graph private. The renderer
reconstructs plane polygons from the BSP path plus the explicit seg half-planes, resolving rounded segs to their unique
authored linedef when supported. It does not assume a subsector's seg run includes every partition edge or forms a
closed polygon. Leaves that remain unbounded are skipped rather than extended to an arbitrary render boundary. See [BSP
partition and SEG rounding](classic-rendering.md#bsp-partition-and-seg-rounding) for the geometry policy.

`DecodedMap` subsector indices and seg ranges are the canonical order after BSP normalization: original leaves keep
their indices, and synthetic repair leaves are appended. Segs inside each range retain source order. The shared
`resolve_base_subsector_sector` rule skips minisegs and segs without a usable line side, selects the first resolvable
sector, and reports whether later resolvable segs disagree. Runtime point lookup and rendered planes use this same base
sector. The renderer can still choose a different sector for a self-referencing leaf's planes; surface ownership remains
the original subsector.

Classic BSP normalization also repairs the one-unit trim case seen in Eternal Doom MAP04. Leaf 377 has two opposing segs
and a child bounding box that covers the authored trim at X 112–240, but its BSP path allows the 128-unit-high floor to
extend across the starting walkway. Redlink inserts the missing end partitions when the box agrees with both segs and
the authored end walls separate the trim from the same exterior sector. The outside pieces use that exterior sector.
Gameplay and rendering both consume the repaired BSP, and the intended raised trim remains in place.

`ResourceStore::palette_translation` gives the [palette translation](../glossary.md) of a name: that of an ID24
`translation` lump, or one of the eight built-in tables that the specification names. The first four of these follow the
original's `R_InitTranslationTables`; the others spread the 16 greens over the ranges the specification gives. A lump
name holds eight letters, so its `T_MAGENTA` is kept as `T_MAGENT`. Boom's text colors, such as `CRGOLD`, are built in
too. A lump of 256 bytes, as Boom's own, is a table without any more ado.
`player_translation` names the table for each player's colors, from `GAMECONF` if that has any. A table changes palette
indices only: pictures keep their true colors.

Zero-length organizational labels and other non-4096-byte entries inside flat marker ranges do not enter the classic
flat catalog.

Classic `PLAYPAL` support is intentionally strict at this stage. A lump must be non-empty and contain an exact whole
number of 768-byte palettes; every decoded palette remains available in source order. The app prepares colours for all
14 of the original's palettes, which the [view
palette](classic-rendering.md#decision-palette-indices-and-the-colormap-on-the-gpu) switches between. Lenient salvage of
malformed palettes and Doom 64's different graphics family are not implemented by this path. Successful decoding alone
does not guarantee that every game-specific palette animation or effect has a runtime implementation.

This is not yet a complete virtual filesystem. PK3s, directories, decoded-resource caches and loading data-driven game
definitions are intentionally deferred. Wall texture composition does not yet cover modern `TX` textures or namespace
mixing rules from advanced ports. Although `crustywad` can expose more typed decoding and optional archive support,
Redlink has not enabled or integrated those features yet.

## IWAD identity

[IWAD adapters](../../crates/resources/src/iwad/) keep each edition's identity metadata and matching rules in a
dedicated Rust module. They return the shared [`IwadProfile`](../../crates/definitions/src/lib.rs) type from
`redlink-definitions`. They are matched by checksum, then file name, then contents; [IWAD
identification](iwad-identification.md) describes the order and each edition's rules.

Doom shareware and Freedoom Phase 2 are the owner's reference IWADs. Ultimate Doom, Freedoom Phase 1, TNT and Plutonia
also have adapters. An adapter allows startup to select the edition without implying verification of every map. Game
startup requires a single matching adapter. Inspection can report an unknown profile, and DEBUG logging distinguishes
absent and ambiguous matches. Adapters also declare edition-specific episode title pictures used by the menu, so the app
does not request known-absent art from another IWAD. Gameplay compatibility remains a separate decision.

### Map entries

`ResourceStore::game_definitions` reads the `UMAPINFO` lump of every WAD and keeps what each says about a map as a
`MapEntry` of the game's definitions, so the app and the engine find it there. It follows [revision
3.0](https://github.com/doom-cross-port-collab/umapinfo) of the specification, at every compatibility level.

An entry replaces the one an earlier WAD has for the same map as a whole, as in PrBoom+ and dsda-doom. Reading never
fails: a mistake costs its own key and is logged with its line, and keys of other ports (`port_key`) are skipped. Where a
key may be left out or cleared, `MapEntry` keeps the two apart, as only the first means the original's value.

The New Game menu's episodes are an exception: they add up over all WADs in an `EpisodeList`, until an entry clears it.
An episode whose map no WAD has is left out and logged.

### GAMECONF and JSON lumps

`GameConf::read` reads a WAD's `GAMECONF` lump as [ID24](https://github.com/doom-cross-port-collab/id24) 0.99.2
describes it, and `GameConf::add` puts those of several WADs together: later WADs replace texts and the main game, while
WADs and options add up, and the greatest feature set counts. As with `UMAPINFO`, a mistake costs its own field and is
logged with its line. A field that is `null` says nothing, whatever its name. The colors of players and WADs are kept,
but nothing uses them yet.

`ResourceStore::mount_game` follows the lumps of the WADs the player names.
[`LoadList`](../../crates/resources/src/load_list.rs) decides what is mounted:

1. `id24res.wad` with ID24's own pictures and sounds, or else Freedoom's free `fd24res.wad`, if the feature set is ID24.
   It lies below the main game, so that everything else can replace its lumps.
2. The main game a lump names, if it is found and Redlink knows it, or else the player's. As in Helion, the player's
   stays if it has the same file name.
3. The player's other WADs in their order, each behind the ones its lump names. The lumps of those are not followed.

Files are looked for beside the WAD that names them, then beside the player's main game, in upper or lower case. What is
missing is logged, and the game starts without it.

The feature set and the options also decide [the rules of the maps](line-specials.md#compatibility-profiles).

`ResourceStore::sky_definitions` reads the last `SKYDEFS` lump: how skies are placed, which have fire or a second layer,
and the flats that show one. A bad sky or flat is left out and logged with its line; the others count.
The engine learns the flats from the `GameDefinitions`, as shots vanish in every sky.

`ResourceStore::finale` reads an ending from a lump that is named by whoever wants it: a picture, the bunny's page or a cast
call, as a `FinaleDefinition`. A mistake in one member of the cast costs that member; any other costs the ending. The
specification calls the list of members `castmembers`, but released WADs have `castanims`, so both are read.

`ResourceStore::interlevel` reads the animated pages between maps that the entries of `UMAPINFO` name, all at once on first use. An animation needs all its frames, their pictures and all its conditions, or else it is left out and logged with its line; a layer needs its conditions and one animation. Without its background or the name of a song the whole page is left out.

`ResourceStore::demo_loop` reads the title pages of the last `DEMOLOOP` lump, with their times, songs and melts. Demos in
it are left out, as Redlink plays none, and so are pages without a picture. Without a usable page the title screen shows
the main game's.

`ResourceStore::status_bars` reads the last `SBARDEF` lump, which counts as a whole: the fonts and the bars, each a tree
of elements. A bad element is left out and logged with its line, together with the elements within it; the others count.
Each field without a meaning is logged once for every kind of element.

All of ID24's JSON lumps share a frame of `type`, `version` and `data`, which `json_lump.rs` checks. A lump of another
type or a newer version is ignored as a whole, as the specification asks. Unlike there, a missing `metadata` or an extra
field beside the four is no error, since the game does not need to know.

### Map display titles

`ResourceStore::map_title` takes the `levelname` of the map's `UMAPINFO` entry, behind its `label` or else the map's
lump name, unless a later WAD's `MAPINFO` names the map. Otherwise it checks the resolved `MAPINFO` lump for a direct
title or lookup key. It uses that key or the edition's classic key (`HUSTR_*`, TNT's `THUSTR_*` or Plutonia's
`PHUSTR_*`, from the profile's `map_title_prefix`) to check `LANGUAGE` and then a matching text lump in the global
namespace. The [language data](../../crates/definitions/language/) supplies the original titles when mounted text is
absent, verbatim with their level prefix, such as `E1M1: Hangar` and `level 1: entryway`, as the automap shows them.
Classic title graphics such as `WILV00` are pictures. Title lookup reads text and leaves picture rendering to its
consumers.

## Responsibilities

### `crustywad`

The parsing library may own:

* WAD header and directory validation.
* Bounds-checked access to raw lump bytes.
* Marker-delimited section and map-group discovery.
* Reusable typed decoders for maps, graphics, audio and metadata.
* Strict or compatibility-oriented parsing options and resource limits.
* Container-specific PK3 support when its behavior fits Redlink's requirements.

Parser types are representations of external data. They are not engine state and must not acquire rendering, audio
playback or gameplay responsibilities.

### `redlink-resources`

The Redlink resource crate owns:

* Mounting an IWAD and ordered add-on resources.
* The lumps every scene needs, found by name: `PLAYPAL`, `COLORMAP`, and Boom's `ANIMATED` and `SWITCHES`.
* Precedence rules: later mounted resources override earlier resources.
* Duplicate-name behavior while preserving original directory order.
* Classic marker namespaces such as sprites, flats, patches and colormaps, and ZDoom's for textures and high-resolution
  pictures.
* Archive-independent, stable resource identifiers.
* Source-aware errors and warnings identifying the mount, entry and operation.
* Lookup indexes and decoded-resource caches justified by actual consumers.
* A future common mounting interface for WADs, PK3s and directories.

Convenience lookup on a single parsed WAD must not define engine-wide override semantics. The resource layer constructs
its own ordered index across all mounted sources. `ResourceStore::mount_entries` exposes every entry in directory order,
including duplicates and markers, where Doom formats attach meaning to position.

`redlink_resources::dehacked` reads a DeHackEd patch and applies it to a copy of the game's definitions. It lists what it
cannot read or apply with the line. `ResourceStore::game_definitions` gives the result: the `DEHACKED` lumps of all WADs
in mount order, then the files of `--deh`. It logs each kind of problem once per patch, with its first line. What the
[compatibility status](../compatibility/status.md#boom-and-mbf-features) lists as missing is reported as not supported
yet.

### Engine consumers

Engine, renderer and audio code own conversion into runtime objects, including gameplay map state, render geometry, GPU
textures and audio-device buffers. They consume resolved resources or reusable decoded records; they do not parse WAD
directories or decide mount precedence.

Presentation and platform crates must not mutate resource policy or gameplay state.

## Core data rules

Classic lump names use the `LumpName` domain type, defined in `redlink-definitions` and re-exported here: at most eight
ASCII bytes, normalized to uppercase for case-insensitive lookup. The normalized name is intentionally distinct from the
original parser-provided spelling; `ResourceStore::original_name` and `ResourceId::entry` preserve the latter for
diagnostics and compatibility behavior.

Raw resources remain checked views into `crustywad`'s owned backing buffer. Redlink does not enable memory mapping or
copy every resource lump. Map decoding is an intentional exception: `DecodedMap` copies the selected map marker and its
complete data-lump group so its source fields remain available after the `ResourceStore` is released. Parsed or decoded
data may be cached when reuse or conversion cost justifies it.

All arithmetic involving file offsets, counts and sizes must be checked. External content is untrusted: malformed input,
unsupported formats and missing resources return contextual errors rather than panicking. Compatibility recovery must be
explicit and must retain warnings; silently accepting corruption is not a compatibility strategy.

Resource identifiers must not be bare vector indexes exposed as globally stable values. They should identify both the
mounted source and its entry, or use an equivalent generation-safe representation, so adding mounts and rebuilding
indexes cannot accidentally retarget existing handles.

## Loading sequence

The implemented WAD loading flow is:

1. The application turns CLI arguments into a launch request containing the selected IWAD, ordered add-on WADs,
   requested map and skill.
2. `ResourceStore::mount_game` mounts and validates the IWAD first, identifies its game profile, refuses add-ons with a
   shareware IWAD, then mounts add-ons in request order. Later sources override earlier resource lookups; mounted map
   groups are replaced as complete units.
3. Startup selects a map marker from the mounted sources. `decode_map` resolves the complete marker group from its
   owning WAD and assembles it with `crustywad`; it never combines map lumps across sources.
4. `DecodedMap` owns the normalized parser graph, Redlink's shared classic BSP view, and copies of the original marker
   and map-group lump bytes. The raw bytes preserve format fields that a normalized parser projection or a current
   Redlink adapter does not expose yet.
5. The app uses `ResourceStore::load_map_with_status` for progress reports. Tools and samples use
   `ResourceStore::load_map`. Both decode the map,
   its `MapData` and its wall textures with the game palette, and choose the compatibility level of the map's WAD. The
   engine’s `RuntimeLevel::start` constructs `RuntimeLevel` from the map's `MapData` under the resulting compatibility
   profile and starts the new game.
   The app decodes the palettes and flats it draws with. The level derives mutable gameplay geometry and things, and
   copies the few original facts it reads later (the map format, each sector's ceiling flat, each line's front sidedef)
   onto its own state instead of keeping the `DecodedMap`.
6. The app builds renderer-neutral `MapScene` geometry from the same decoded map and the runtime level's moving-sector
   state. It then resolves materials, colormaps, HUD/menu pictures and world-thing sprites into owned scene assets.
7. `StartupScene` packages the scene, render assets, `RuntimeLevel`, player body, palette, pictures, episode data and
   world sprites. `Session::new` moves those values into app-owned session state, constructs the runtime controller, and
   uploads scene/material data to `redlink-render`.
8. The window session owns presentation and the live runtime controller; engine state changes remain in
   `redlink-engine`, and the renderer owns GPU copies only. Nothing keeps the decoded map once startup has built the
   scene and the level; a later feature that needs original map data keeps it where it needs it.

On native startup, the app creates the window and renderer before starting resource selection and map decoding on a
worker thread. The event loop skips the loading screen for quick loads. The worker reports its current stage and eventually
hands over `StartupScene`. A new-game load uses the same worker/status path. The experimental browser path has different
startup timing and is not covered by this native loading-screen guarantee.

Classic palette, colormap, picture, flat and composite wall-texture decoding is implemented as an explicit step after
lookup. The wall-texture and flat catalogs also keep definition order, because classic texture animations name a range
of consecutive textures or flats by its first and last member. Boom's `ANIMATED` and `SWITCHES` definition lumps decode
strictly into plain records, at most 4096 each so the per-record work they cause stays bounded; whether they apply is
the engine's decision. Conversion into engine materials and GPU textures remains a separate later stage.

Map discovery and strict assembly are also implemented at this boundary. A malformed optional `BLOCKMAP` is the narrow
exception: Redlink retries lenient assembly only for that failure and accepts it only when every recovery warning is
blockmap-specific. A map marker resolves to the complete group from the latest mounted WAD containing that map;
individual map data lumps are never merged across mounts. The public decoded-map wrapper keeps parser types private
while exposing stable metadata, wall texture names and offsets, linedef flags, and normalized geometry records needed
for incremental engine conversion. It is validated content, not gameplay state or render geometry. The record types
(`MapVertex`, `MapLinedef` and the others) and the shared `resolve_base_subsector_sector` rule live in
`redlink-definitions`; resources re-exports them. `DecodedMap::map_data` lists them as one `MapData`, in the same order,
with the `REJECT` bytes and the `BLOCKMAP` origin: what the engine builds a level from. Classic binary line and sector
tags are both exposed as the unsigned 16-bit field value, so a tag above 32767 selects the sectors that store the same
bits, as it does in classic engines. Original map-lump bytes remain alongside those normalized records so the runtime
can retain fields that do not yet have a structured Redlink API.

Loading should produce structured diagnostics suitable for a CLI, log or future launcher UI. An error must contain
enough context to identify the source and resource without requiring the parser to know about presentation.

New malformed-map discoveries, parser limitations and map-geometry interpretation failures must also be recorded in the
[map compatibility log](../compatibility/map-log.md). Runtime recovery must emit a contextual warning or error so a
tolerated defect still leaves an execution trace.

## Alternatives considered

### Parse WADs directly in `redlink-engine`

This is initially small, but it couples external-format handling to gameplay and makes tools, headless validation and
future resource containers harder to reuse. It is rejected as the default architecture.

### Implement a new `redlink-wad` parser

A dedicated parser crate is a sound boundary in isolation, but it would duplicate an existing safe Rust implementation
and its malformed-input, format and corpus work. This remains an option only if concrete Redlink requirements cannot be
satisfied cleanly by `crustywad`.

### Put all Doom data handling in one WAD crate

Combining mounting, parsing, game detection, runtime map construction and rendering assets creates an increasingly broad
dependency hub. It is rejected. Container parsing, resource policy, reusable content decoding and runtime conversion
remain distinct responsibilities even when early implementations are small.

### Generalize every container behind traits immediately

A fully abstract virtual filesystem before a second container exists would be speculative. Start with concrete WAD
mounting behind the `redlink-resources` public boundary. Introduce traits or additional backends when PK3 or directory
mounting provides real requirements for the abstraction.

## Map encoding and action rules

See the [game content model](game-content.md) for the canonical distinction between archive identity, game edition, map
encoding, and action rules.

`MapFormat` names the decoded map's record encoding: Doom binary, Hexen binary, UDMF, Doom 64, or an unknown encoding.
It does not name an IWAD or campaign. Each decoded map also retains its UDMF namespace when one is present. Map groups
can come from an IWAD or a PWAD, so encoding and action rules must be selected for the map itself rather than inferred
solely from the base IWAD.

The engine combines the encoding with an explicit game and compatibility profile to interpret line and sector action
fields. Doom II, TNT, Plutonia, Ultimate Doom, shareware Doom, and Freedoom campaigns can use the same Doom binary
encoding. Their campaign identity does not create a new encoding. Hexen binary and UDMF action namespaces require
distinct decoders and action tables. Until those parameters are implemented, runtime conversion returns an error naming
the map and unsupported encoding or game family. It must not silently convert unsupported actions to empty actions.

## Verification expectations

Resource work should include generated, minimal fixtures for valid and malformed boundaries, duplicate names, zero-sized
markers, namespace markers and multi-WAD precedence. Fuzzing should target parser inputs where practical. Freely
licensed WAD corpora may supplement these tests; commercial IWADs remain optional contributor-supplied integration
inputs as required by [Engineering standards](../engineering-standards.md).

Compatibility claims must distinguish container acceptance, correct resource resolution and correct decoded/runtime
behavior. Passing one layer does not establish the others.

### Generated-input coverage

[`generated_input.rs`](../../crates/resources/tests/generated_input.rs) checks these guarantees with generated
property-test input:

| Input | Verified behavior |
| --- | --- |
| Arbitrary bytes, alone or behind a `PWAD`/`IWAD` header with any lump count and directory offset | Mounting succeeds or fails with an error naming the WAD, without panicking |
| DMX sounds with independently varied body size, declared length and nonzero sample rate | The decoded rate and sample slice match the declared span, or an invalid length produces an error naming the WAD |
| Arbitrary picture lumps, including dimensions up to 65,535 | Decoding fails with an error naming the WAD, or yields pixel and coverage buffers of exactly width × height |
| Valid pictures up to 320 rows and 5 columns, posts up to 24 rows | Every post row is opaque with its palette index, every other row transparent, and offsets are kept; posts past row 254 use tall-patch relative tops |
| Every truncation of those pictures | Decoding fails with an error naming the WAD |
| Arbitrary flat lumps of 0 to 8,191 bytes, and exactly 4,096 | Same result shape as pictures |
| A map whose eight record lumps hold arbitrary bytes, of whole records or not, plus arbitrary `REJECT` and `BLOCKMAP` | Decoding succeeds or fails with an error naming the WAD |

When the tall-patch relative top rule was broken on purpose (relative tops read as absolute, or the boundary case
`top_delta == previous` excluded), the valid-picture property failed. When a property fails, proptest saves the
minimized case next to the test as a `.proptest-regressions` file; commit it, or turn it into a deterministic test
beside the decoder.
