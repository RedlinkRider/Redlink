# Audio architecture

Audio resource decoding belongs to `redlink-resources`. It resolves mounted WAD entries before
parsing DMX effects, MUS scores, Standard MIDI Files and GENMIDI instrument banks. See
[Resource and WAD architecture](resources.md) for format validation and override behavior.

`redlink-audio` owns playback calculations independently of gameplay, presentation and windows.
Its initial stereo mixer consumes shared decoded effects and fills caller-provided frames. It
resamples mono unsigned 8-bit PCM to the output rate with linear interpolation. Gains apply per
stereo channel, and the final summed output is clamped to the floating-point audio range.

The caller chooses the output rate and channel capacity at construction. Playback uses a fixed
set of voice slots. Starting a sound can fail when the slots are occupied, without growing the
voice storage. Rendering advances every active voice, including a voice whose gain is zero.
No audio operation advances or pauses the world simulation.

Channel gain and pitch can change during playback without restarting the sound. Pitch ratios
from 0.25 through 4 are supported. Invalid controls leave the channel unchanged. Positional
mixing uses Doom's approximate two-dimensional distance, full volume up to 160 map units,
and attenuation to silence at 1200. Equal-power stereo panning follows the listener's facing.
Coincident sources stay centered. These calculations do not implement gameplay noise alerts
or audible wall occlusion. Distance thresholds follow the original's `S_AdjustSoundParams`.
On map 8, the level-aware helper retains a minimum distant gain of 15/127.

A caller-owned sound origin identifies an emitting object. Each origin has one active sound,
which a subsequent start replaces. Origin-based controls update that sound without restarting
it. Lower numeric priorities are more important, as in Doom. At capacity, an originated start
can replace the oldest sound with the worst eligible priority. A rejected start changes nothing.
Anonymous starts preserve their non-stealing capacity behavior.
The app plays each effect at the priority of its `SoundPriority` group in `redlink-definitions`:
interface sounds first, then the player's own sounds, then monster and world events, then moving
floors, ceilings and lifts. These groups are Redlink's own, not the classic per-sound numbers.

The native application owns an audio manager beside the window session. It selects music for
levels, title screens, intermissions and finales, and applies valid mounted `IDMUS` selections.
It decodes MUS or MIDI and constructs OPL players on the window thread, sharing the mounted
GENMIDI bank. Matching resource and store identities avoid restarting the current track.
Device failures report a warning and retry after five seconds without affecting simulation. Only an
error that ends the stream counts as a failure: a lost device or host, or an invalidated stream.
Underruns and the transient ALSA I/O error that PipeWire can report just after a stream opens
leave the stream playing.
`--no-sound` suppresses output, `--no-music` suppresses music, and `--no-sfx` mutes the effects
bus. The simulation emits weapon sound effects when it executes the attack and
keeps those sounds separate from monster hearing. Weapon state changes also emit
BFG charge, super shotgun reload, and chainsaw raise and idle sounds. The native app resolves digital
effects from the mounted resources and sends them to the mixer. Monster wake,
pain, and death sounds use the actor position at emission and the current player
pose. The native app recomputes each positional sound's gains once per frame while the world
advances, from the source's current position (an actor, or a sector's bounds center) and the
listener's pose. A sound whose actor is gone keeps the last position it had, unless the `sounds_cut_on_removal` compatibility flag is on; then it stops at once, as classic `P_RemoveMobj` does. A sound past 1200 map
units is stopped and dropped, and a sound is dropped when its decoded length has elapsed. Menus and
the screen melt leave the gains as they were.
Successful item, key, weapon, and power-up pickups play centered sounds with no origin. A blocked Use on an ordinary closed line plays the no-way sound. Switch presses and resets play at their
linedef midpoint. Door motion sounds play at the center of the sector bounds
when opening or closing starts. Floor and ceiling movement, platform starts
and stops, and silent crusher reversals also play at the sector bounds center,
from that sector as their origin.
Moving stone sounds use Doom's eight-tic cadence. Boss Brain actions play their classic awake, pain, death, spit, and spawn-cube sounds. Active monsters occasionally play their class sound, and teleport fogs emit sounds at both ends of a successful teleport or monster respawn. Projectiles play their class's launch sound after spawn and their impact sound at explosion; sky removal stays silent. Menu navigation, intermission tallies, and cast-member sight, attack, and death
sounds play centered through the effects bus. Native playback uses saved master, music, and effects volumes.

Every queued sound has a sound origin, `SoundOrigin` in `redlink-engine`, following `S_StartSound`: a
later sound from the same origin replaces the one still playing, and a sound with no origin replaces
nothing. The four origins are an actor (its monster, missile, or fog sounds), a sector (moving floors,
ceilings, doors, and lifts), the player (grunt, no-way, weapon, punch, saw, and the player's pain and
death sounds), and anonymous (centered pickups, boss Brain sounds, full-volume boss sight and death sounds,
and switch sounds at the line midpoint). The app maps them to mixer keys in `crates/app/src/audio.rs`
(`mixer_origin`): bit 63 marks an actor, bit 62 marks a sector (plus its index), key 1 is the player,
and keys from 2 up to bit 62 are handed out to anonymous sounds, so they never replace each other.
Presentation sounds such as menu clicks carry no origin. Up to four queue per frame, so a menu sound and an intermission sound in one frame both play. Quitting plays a mission quit sound from `redlink-definitions` and keeps the window open for 105 tics (3 seconds) before it closes; without effects it closes at once.
Open Sound Volume from Options or press F4 to adjust them.

Native device output uses CPAL 0.18.2 with default features disabled. CPAL is Apache-2.0 and
requires Rust 1.85. Linux builds require `pkg-config` and the ALSA development files (the
README lists the package names) even when runtime audio is provided through the default ALSA
route, because CPAL's ALSA backend links against `libasound`. The bounded command queue uses `rtrb` 0.4.1, licensed
MIT OR Apache-2.0, with Rust 1.38 minimum. The application thread sends playback commands to
the output callback through this single-producer, single-consumer queue.

Playback commands carry shared decoded sound data. The output device retains a pinned cache of
all sounds sent to its stream, so processing or retiring a command cannot release the final
`Arc` on the real-time callback. Cache entries remain alive until the stream stops. The callback
mixes into CPAL's supplied buffer and reports stream errors through an atomic flag for handling
outside the callback. The complete output module compiles for Linux x86_64 GNU and Windows
x86_64 GNU. On 2026-12-18, the Linux default stream started and ran without a reported stream
error outside the sandbox. Windows device startup and audible playback remain unverified.

Music players are sent to the callback as boxed values through the bounded command queue. The
callback renders music and effects into separate preallocated frames, applies independent bus
gains and then master gain, and adds the buses for output. When a player is replaced or stopped,
the callback transfers its box to a second bounded queue. The application drains that queue and
drops retired players outside the callback, keeping synth destruction and deallocation off the
real-time thread. On 2026-12-18, the Linux default device at 48000 Hz accepted and retired an OPL
music player, rejected a mismatched-rate player, and reported no stream error. Master gain was
zero for this smoke test. Audible output quality and callback latency remain unmeasured.

## Verification

Generated effects exercise PCM centering, stereo gains, resampling, channel exhaustion and
sound completion. These tests establish mixed sample values and playback progression. They
cannot establish device startup, audible quality or complete gameplay sound coverage.

## Music scheduling

MUS and MIDI decoding remains in the resource layer. Playback converts those records into an
owned timeline measured in frames at the selected output sample rate. Scheduled events carry
MIDI channel messages, and retain stable ordering when events share a frame.

MUS uses 140 ticks per second. Its percussion channel maps to MIDI channel 9, and melodic
channels skip that channel. An omitted note velocity uses the channel's previous velocity.
MIDI tracks merge by absolute tick with track order breaking ties. Tempo events change future
metrical tick durations. SMPTE timing uses its frame clock, including the 30000/1001 rate.
Sequential MIDI files contain separate songs and are rejected by the single-song converter.
Zero clocks or tempos and arithmetic overflow produce explicit errors.

The timeline does not own an audio device or advance the game simulation. It drives the
music synthesizers independently of the world's 35 Hz tic.

Classic level and cheat music identifiers are defined separately from playback. Resource lookup
takes the `music` of the map's `UMAPINFO` entry if that lump is there. Otherwise it checks the
map's direct `D_<map>` lump before applying edition-specific classic fallback names.
It also resolves `D_INTRO` to `D_INTROA` for OPL playback when that lump exists. These rules do not
read `MAPINFO`. Application level and screen changes use these lookups. Every track loops except
the title music and `D_BUNNY`, which play once, as `S_StartMusic` plays them; the title music
starts over each time the title picture comes round in the page cycle. A WAD's own title pages and
endings name their songs and whether they loop. The bunny scroll fires a
pistol for each letter of "THE END" after the first.

`MusicPlayer` consumes this frame-based timeline and sends events to the OPL synthesizer while
rendering stereo frames. Looping restarts the score at its beginning. Non-looping playback keeps
rendering after the final event until the synth's release tails finish, then produces silence.
A score with no duration produces silence. Rendering in different buffer partitions produces
the same samples and playback state. These player behaviors have unit coverage. A warmed-up
allocation guard covers looping player and effect mixer rendering. Device integration wraps and
retires players outside the callback. The native smoke test is described above.

## OPL synthesis

The OPL synthesizer uses `opal_nrp` 0.3.0, a safe Rust OPL3 emulator licensed MIT with Rust 1.100
support. No optional crate features are enabled. The synthesizer accepts the decoded GENMIDI bank
and scheduled channel events, then renders stereo samples offline. It uses OPL3's 18 channels and
programs melodic and percussion GENMIDI patches as ordinary two-operator voices. Double-voice
patches use both GENMIDI voices. Fixed-note patches use their fixed note without applying the
voice base-note offset. The second voice applies the instrument's fractional fine-tuning value.

Pitch and attenuation values are calculated mathematically. Note 69 uses 880 Hz as in DMX.
The carrier follows note gain alone. An additive modulator retains the quieter of its patch
level and the note level. No external frequency or attenuation
tables are embedded, and no GENMIDI or sound assets are bundled. These calculations are not yet
claimed to reproduce the original DMX frequency quantization or voice allocation order. Synthetic
waveform checks cover note lifecycle and controller behavior. On 2026-12-18, three-second renders
of D_E1M1 in Doom shareware and Freedoom Phase 1, and D_RUNNIN in Doom II and Freedoom Phase 2,
produced finite, nonzero stereo output. This does not establish perceptual fidelity. The OPL
synthesizer can now be sent through native device output.
