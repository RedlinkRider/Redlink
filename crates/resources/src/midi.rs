//! Decodes Standard MIDI Files.

use crate::{ResourceError, ResourceId, ResourceStore};

/// MIDI file organization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MidiFormat {
    /// One track.
    SingleTrack,
    /// Simultaneous tracks.
    Parallel,
    /// Sequential tracks.
    Sequential,
}

/// MIDI tick clock declared by the file header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MidiTiming {
    /// Ticks per quarter note.
    Metrical {
        /// Ticks per quarter note.
        ticks_per_beat: u16,
    },
    /// SMPTE frame clock.
    Timecode {
        /// SMPTE frame rate.
        frames_per_second: MidiFramesPerSecond,
        /// Ticks per frame.
        ticks_per_frame: u8,
    },
}

/// SMPTE frame-rate code from MIDI timing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MidiFramesPerSecond {
    /// 24 frames per second.
    Fps24,
    /// 25 frames per second.
    Fps25,
    /// 29.97 frames per second (30 / 1.001).
    Fps29_97,
    /// 30 frames per second.
    Fps30,
}

/// One MIDI channel message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MidiChannelMessage {
    /// Stops a note.
    NoteOff {
        /// Key number.
        key: u8,
        /// Release velocity.
        velocity: u8,
    },
    /// Starts a note.
    NoteOn {
        /// Key number.
        key: u8,
        /// Attack velocity.
        velocity: u8,
    },
    /// Changes the pressure of one note.
    Aftertouch {
        /// Key number.
        key: u8,
        /// Pressure value.
        velocity: u8,
    },
    /// Sets a controller value.
    Controller {
        /// Controller number.
        controller: u8,
        /// Controller value.
        value: u8,
    },
    /// Selects an instrument program.
    ProgramChange {
        /// Instrument program number.
        program: u8,
    },
    /// Changes channel pressure.
    ChannelAftertouch {
        /// Channel pressure value.
        velocity: u8,
    },
    /// Changes pitch bend, centered at 8192.
    PitchBend {
        /// Raw 14-bit value, centered at 8192.
        value: u16,
    },
}

/// One MIDI event kind, with variable data owned by this value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MidiEventKind {
    /// A channel message.
    Channel {
        /// MIDI channel number.
        channel: u8,
        /// Channel message payload.
        message: MidiChannelMessage,
    },
    /// Tempo in microseconds per quarter note.
    Tempo {
        /// Microseconds per quarter note.
        microseconds_per_beat: u32,
    },
    /// End of track.
    EndOfTrack,
    /// System exclusive or escape data.
    SystemExclusive {
        /// True for SMF escape events and false for system exclusive events.
        escape: bool,
        /// Owned event payload.
        data: Vec<u8>,
    },
    /// Metadata other than tempo and end-of-track, with its SMF type byte.
    Meta {
        /// SMF metadata type byte.
        kind: u8,
        /// Owned metadata payload.
        data: Vec<u8>,
    },
}

/// A MIDI event and its delta time from the previous event in its track.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MidiEvent {
    /// Delta time in ticks.
    pub delta_ticks: u32,
    /// Event content.
    pub kind: MidiEventKind,
}

/// An owned Standard MIDI File score, preserving track boundaries and timing.
/// See [`ResourceStore::decode_midi_score`] for a caller example.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MidiScore {
    format: MidiFormat,
    timing: MidiTiming,
    tracks: Vec<Vec<MidiEvent>>,
}

impl MidiScore {
    fn decode(bytes: &[u8]) -> Result<Self, midly::Error> {
        use midly::{Format, MetaMessage, MidiMessage, Timing, TrackEventKind};
        let smf = midly::Smf::parse(bytes)?;
        let format = match smf.header.format {
            Format::SingleTrack => MidiFormat::SingleTrack,
            Format::Parallel => MidiFormat::Parallel,
            Format::Sequential => MidiFormat::Sequential,
        };
        let timing = match smf.header.timing {
            Timing::Metrical(ticks_per_beat) => {
                MidiTiming::Metrical { ticks_per_beat: ticks_per_beat.as_int() }
            }
            Timing::Timecode(fps, ticks_per_frame) => MidiTiming::Timecode {
                frames_per_second: match fps {
                    midly::Fps::Fps24 => MidiFramesPerSecond::Fps24,
                    midly::Fps::Fps25 => MidiFramesPerSecond::Fps25,
                    midly::Fps::Fps29 => MidiFramesPerSecond::Fps29_97,
                    midly::Fps::Fps30 => MidiFramesPerSecond::Fps30,
                },
                ticks_per_frame,
            },
        };
        let tracks = smf
            .tracks
            .iter()
            .map(|track| {
                track
                    .iter()
                    .map(|event| {
                        let kind = match event.kind {
                            TrackEventKind::Midi { channel, message } => {
                                let message = match message {
                                    MidiMessage::NoteOff { key, vel } => {
                                        MidiChannelMessage::NoteOff {
                                            key: key.as_int(),
                                            velocity: vel.as_int(),
                                        }
                                    }
                                    MidiMessage::NoteOn { key, vel } => {
                                        MidiChannelMessage::NoteOn {
                                            key: key.as_int(),
                                            velocity: vel.as_int(),
                                        }
                                    }
                                    MidiMessage::Aftertouch { key, vel } => {
                                        MidiChannelMessage::Aftertouch {
                                            key: key.as_int(),
                                            velocity: vel.as_int(),
                                        }
                                    }
                                    MidiMessage::Controller {
                                        controller,
                                        value,
                                    } => MidiChannelMessage::Controller {
                                        controller: controller.as_int(),
                                        value: value.as_int(),
                                    },
                                    MidiMessage::ProgramChange { program } => {
                                        MidiChannelMessage::ProgramChange {
                                            program: program.as_int(),
                                        }
                                    }
                                    MidiMessage::ChannelAftertouch { vel } => {
                                        MidiChannelMessage::ChannelAftertouch {
                                            velocity: vel.as_int(),
                                        }
                                    }
                                    MidiMessage::PitchBend { bend } => {
                                        MidiChannelMessage::PitchBend {
                                            value: (bend.as_int() + 8192)
                                                as u16,
                                        }
                                    }
                                };
                                MidiEventKind::Channel {
                                    channel: channel.as_int(),
                                    message,
                                }
                            }
                            TrackEventKind::SysEx(data) => {
                                MidiEventKind::SystemExclusive {
                                    escape: false,
                                    data: data.to_vec(),
                                }
                            }
                            TrackEventKind::Escape(data) => {
                                MidiEventKind::SystemExclusive {
                                    escape: true,
                                    data: data.to_vec(),
                                }
                            }
                            TrackEventKind::Meta(MetaMessage::Tempo(value)) => {
                                MidiEventKind::Tempo {
                                    microseconds_per_beat: value.as_int(),
                                }
                            }
                            TrackEventKind::Meta(MetaMessage::EndOfTrack) => {
                                MidiEventKind::EndOfTrack
                            }
                            TrackEventKind::Meta(meta) => meta_event(meta),
                        };
                        MidiEvent { delta_ticks: event.delta.as_int(), kind }
                    })
                    .collect()
            })
            .collect();
        Ok(Self { format, timing, tracks })
    }

    /// Returns the file's track organization.
    /// See the [example](crate::ResourceStore::decode_midi_score).
    #[must_use]
    pub const fn format(&self) -> MidiFormat {
        self.format
    }
    /// Returns the declared tick clock.
    /// See the [example](crate::ResourceStore::decode_midi_score).
    #[must_use]
    pub const fn timing(&self) -> MidiTiming {
        self.timing
    }
    /// Returns tracks in file order, each with its original event delta times.
    /// See the [example](crate::ResourceStore::decode_midi_score).
    #[must_use]
    pub fn tracks(&self) -> &[Vec<MidiEvent>] {
        &self.tracks
    }
}

fn meta_event(meta: midly::MetaMessage<'_>) -> MidiEventKind {
    use midly::MetaMessage as M;
    let (kind, data): (u8, Vec<u8>) = match meta {
        M::TrackNumber(v) => {
            (0x00, v.map_or_else(Vec::new, |n| n.to_be_bytes().to_vec()))
        }
        M::Text(v) => (0x01, v.to_vec()),
        M::Copyright(v) => (0x02, v.to_vec()),
        M::TrackName(v) => (0x03, v.to_vec()),
        M::InstrumentName(v) => (0x04, v.to_vec()),
        M::Lyric(v) => (0x05, v.to_vec()),
        M::Marker(v) => (0x06, v.to_vec()),
        M::CuePoint(v) => (0x07, v.to_vec()),
        M::ProgramName(v) => (0x08, v.to_vec()),
        M::DeviceName(v) => (0x09, v.to_vec()),
        M::MidiChannel(v) => (0x20, vec![v.as_int()]),
        M::MidiPort(v) => (0x21, vec![v.as_int()]),
        M::SmpteOffset(v) => {
            let fps_code = match v.fps() {
                midly::Fps::Fps24 => 0,
                midly::Fps::Fps25 => 1,
                midly::Fps::Fps29 => 2,
                midly::Fps::Fps30 => 3,
            };
            (
                0x54,
                vec![
                    v.hour() | (fps_code << 5),
                    v.minute(),
                    v.second(),
                    v.frame(),
                    v.subframe(),
                ],
            )
        }
        M::TimeSignature(a, b, c, d) => (0x58, vec![a, b, c, d]),
        M::KeySignature(a, b) => (0x59, vec![a as u8, u8::from(b)]),
        M::SequencerSpecific(v) => (0x7f, v.to_vec()),
        M::Unknown(k, v) => (k, v.to_vec()),
        M::Tempo(v) => {
            (0x51, v.as_int().to_be_bytes().into_iter().skip(1).collect())
        }
        M::EndOfTrack => (0x2f, Vec::new()),
    };
    MidiEventKind::Meta { kind, data }
}

impl ResourceStore {
    /// Strictly decodes a Standard MIDI File resource, retaining track boundaries,
    /// per-event delta ticks, channel messages, tempo, end markers, and metadata.
    /// Decoding owns variable event data; tracks of type 0, 1, and 2 remain separate.
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] when the ID cannot be
    /// resolved in this store, or [`ResourceError::AudioDecode`] for malformed MIDI.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("freedoom2.wad")?;
    /// let name = LumpName::parse("D_RUNNIN")?;
    /// if let Some(id) = store.find(Namespace::Global, name) {
    ///     let midi = store.decode_midi_score(id)?;
    ///     println!("{:?}, {:?}", midi.format(), midi.timing());
    ///     println!("{} tracks", midi.tracks().len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn decode_midi_score(
        &self,
        id: ResourceId,
    ) -> Result<MidiScore, ResourceError> {
        MidiScore::decode(self.bytes(id)?)
            .map_err(|error| self.audio_error(id, "Standard MIDI", error))
    }
}
