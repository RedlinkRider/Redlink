//! Renders a music score through its synthesizer, frame by frame.

use std::sync::Arc;

use redlink_resources::{GenmidiBank, MidiChannelMessage};

use crate::{MusicScore, OplSynth, ScheduledEvent};

#[derive(Debug)]
enum SynthBackend {
    Opl(Box<OplSynth>),
}

impl SynthBackend {
    fn handle(&mut self, channel: u8, message: MidiChannelMessage) {
        match self {
            Self::Opl(synth) => synth.handle(channel, message),
        }
    }

    fn render(&mut self, output: &mut [[f32; 2]]) {
        match self {
            Self::Opl(synth) => synth.render(output),
        }
    }

    fn all_notes_off(&mut self) {
        match self {
            Self::Opl(synth) => synth.all_notes_off(),
        }
    }

    fn reset(&mut self) {
        match self {
            Self::Opl(synth) => synth.reset(),
        }
    }
}

/// Plays a converted music timeline through a software synthesizer.
///
/// The player owns the event cursor and synth state. Rendering allocates no
/// memory and is independent of the caller's buffer partitioning.
#[derive(Debug)]
pub struct MusicPlayer {
    score: Arc<MusicScore>,
    backend: SynthBackend,
    event_index: usize,
    position_frames: u64,
    looping: bool,
    finished: bool,
    render_tail: bool,
}

impl MusicPlayer {
    /// Creates an OPL3 player for a converted score and decoded GENMIDI bank.
    ///
    /// The synthesizer uses the score's output rate. The bank is shared without
    /// copying its instrument data.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use std::sync::Arc;
    /// use redlink_audio::{MusicPlayer, MusicScore};
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// let score_id = store.find(Namespace::Global, LumpName::parse("D_E1M1")?)
    ///     .ok_or("missing level music")?;
    /// let bank_id = store.find(Namespace::Global, LumpName::parse("GENMIDI")?)
    ///     .ok_or("missing instrument bank")?;
    /// let score = Arc::new(MusicScore::from_mus(&store.decode_mus_score(score_id)?, 48_000)?);
    /// let bank = Arc::new(store.decode_genmidi(bank_id)?);
    /// let mut player = MusicPlayer::opl(score, bank, true);
    /// let mut frames = [[0.0; 2]; 512];
    /// player.render(&mut frames);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn opl(
        score: Arc<MusicScore>,
        bank: Arc<GenmidiBank>,
        looping: bool,
    ) -> Self {
        let synth = OplSynth::new(bank, score.nonzero_sample_rate());
        let empty = score.duration_frames() == 0;
        Self {
            score,
            backend: SynthBackend::Opl(Box::new(synth)),
            event_index: 0,
            position_frames: 0,
            looping,
            finished: empty,
            render_tail: false,
        }
    }

    /// Renders stereo floating-point frames, advancing events at their exact
    /// output frame. Ended non-looping scores continue rendering the release tail.
    /// See [`MusicPlayer::opl`] for an example.
    pub fn render(&mut self, output: &mut [[f32; 2]]) {
        if self.finished {
            if self.render_tail {
                self.backend.render(output);
            } else {
                output.fill([0.0; 2]);
            }
            return;
        }

        let duration = self.score.duration_frames();
        for frame in output {
            if self.finished {
                if self.render_tail {
                    self.backend.render(std::slice::from_mut(frame));
                } else {
                    *frame = [0.0; 2];
                }
                continue;
            }
            if self.position_frames >= duration {
                self.finish_iteration();
                if self.finished {
                    if self.render_tail {
                        self.backend.render(std::slice::from_mut(frame));
                    } else {
                        *frame = [0.0; 2];
                    }
                    continue;
                }
            }
            self.dispatch_events();
            self.backend.render(std::slice::from_mut(frame));
            self.position_frames += 1;
            if self.position_frames == duration {
                self.finish_iteration();
            }
        }
    }

    /// Restarts playback from frame zero and resets synthesizer state.
    /// See [`MusicPlayer::opl`] for an example.
    pub fn restart(&mut self) {
        self.backend.reset();
        self.event_index = 0;
        self.position_frames = 0;
        self.finished = self.score.duration_frames() == 0;
        self.render_tail = false;
    }

    /// Stops the timeline and releases active notes, allowing their tail to render.
    /// See [`MusicPlayer::opl`] for an example.
    pub fn stop(&mut self) {
        if !self.finished {
            self.event_index = self.score.events().len();
            self.backend.all_notes_off();
            self.finished = true;
            self.render_tail = true;
        }
    }

    /// Returns whether score events have ended or playback was stopped.
    /// The synthesizer may still be rendering its release tail.
    /// See [`MusicPlayer::opl`] for an example.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Returns the current score position in output frames.
    /// See [`MusicPlayer::opl`] for an example.
    #[must_use]
    pub const fn position_frames(&self) -> u64 {
        self.position_frames
    }

    /// Returns the output sample rate used to build the timeline and synthesizer.
    /// See [`MusicPlayer::opl`] for an example.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.score.sample_rate()
    }

    /// Enables or disables looping after the current score iteration.
    /// See [`MusicPlayer::opl`] for an example.
    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
    }

    fn dispatch_events(&mut self) {
        while let Some(event) = next_event(&self.score, self.event_index) {
            if event.frame > self.position_frames {
                break;
            }
            self.backend.handle(event.channel, event.message);
            self.event_index += 1;
        }
    }

    fn finish_iteration(&mut self) {
        if self.looping && self.score.duration_frames() > 0 {
            self.backend.reset();
            self.event_index = 0;
            self.position_frames = 0;
        } else {
            self.backend.all_notes_off();
            self.finished = true;
            self.render_tail = true;
        }
    }
}

fn next_event(score: &MusicScore, index: usize) -> Option<ScheduledEvent> {
    score.events().get(index).copied()
}

#[cfg(test)]
mod tests;
