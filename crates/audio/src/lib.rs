//! Bounded, device-independent audio mixing for decoded Redlink resources.
//!
//! The mixer accepts owned shared [`DmxSound`] resources and writes interleaved
//! stereo floating-point frames into caller-provided buffers. Device setup and
//! gameplay sound selection remain with callers.
//!
//! ```
//! use std::num::{NonZeroU32, NonZeroUsize};
//! use redlink_audio::Mixer;
//! let mixer = Mixer::new(NonZeroU32::new(48_000).unwrap_or(NonZeroU32::MIN), NonZeroUsize::new(32).unwrap_or(NonZeroUsize::MIN));
//! assert_eq!(mixer.output_sample_rate(), 48_000);
//! ```

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links
)]

mod controller;
mod mixer;
mod opl;
mod output;
mod player;
mod score;
mod spatial;
#[cfg(test)]
mod tests;

pub use mixer::{ChannelId, Mixer, PlayError, SoundOrigin};
pub use opl::OplSynth;
pub use output::{AudioOutput, OutputError};
pub use player::MusicPlayer;
pub use redlink_resources::DmxSound;
pub use score::{MusicScore, MusicScoreError, ScheduledEvent};
pub use spatial::{spatial_gains, spatial_gains_for_level};
