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
The original's map 8 distance exception is not applied by this map-independent helper.

A caller-owned sound origin identifies an emitting object. Each origin has one active sound,
which a subsequent start replaces. Origin-based controls update that sound without restarting
it. Lower numeric priorities are more important, as in Doom. At capacity, an originated start
can replace the oldest sound with the worst eligible priority. A rejected start changes nothing.
Anonymous starts preserve their non-stealing capacity behavior.

This implementation provides offline effect mixing. Device output, music synthesis, gameplay
cues and persisted settings are separate integration steps. The app will coordinate their
lifetimes. The engine owns which game actions produce sound, while the resource layer owns
which mounted data those sounds use.

## Verification

Generated effects exercise PCM centering, stereo gains, resampling, channel exhaustion and
sound completion. These tests establish mixed sample values and playback progression. They
cannot establish device startup, audible quality or complete gameplay cue coverage.
