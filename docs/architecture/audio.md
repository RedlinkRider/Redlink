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

This implementation provides offline effect mixing. Device output, music synthesis, gameplay
cues and persisted settings are separate integration steps. The app will coordinate their
lifetimes. The engine owns which game actions produce sound, while the resource layer owns
which mounted data those sounds use.

## Verification

Generated effects exercise PCM centering, stereo gains, resampling, channel exhaustion and
sound completion. These tests establish mixed sample values and playback progression. They
cannot establish device startup, audible quality or complete gameplay cue coverage.
