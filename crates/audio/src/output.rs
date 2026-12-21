use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use rtrb::{Consumer, Producer, PushError, RingBuffer};

use crate::{DmxSound, Mixer, MusicPlayer, PlayError, SoundOrigin};

const COMMAND_CAPACITY: usize = 256;

/// Failure while opening or sending a command to the audio output.
#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    /// No default output device is available.
    #[error("no default audio output device is available")]
    NoDevice,
    /// The default device configuration could not be queried.
    #[error("could not query the default audio configuration: {0}")]
    Configuration(#[source] cpal::Error),
    /// The device reported an unusable configuration.
    #[error("invalid audio device configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// The device reports an unsupported stream sample format.
    #[error("unsupported audio output sample format: {0:?}")]
    UnsupportedFormat(SampleFormat),
    /// The output stream could not be created or started.
    #[error("could not build audio output stream: {0}")]
    BuildStream(#[source] cpal::Error),
    /// The output stream could not be started.
    #[error("could not start audio output stream: {0}")]
    PlayStream(#[source] cpal::Error),
    /// The bounded command queue is full.
    #[error("audio command queue is full")]
    QueueFull,
    /// A control value is invalid.
    #[error(transparent)]
    InvalidControl(#[from] PlayError),
    /// A music player was built for a different output rate.
    #[error(
        "music player rate {player} Hz does not match output rate {output} Hz"
    )]
    SampleRateMismatch {
        /// Sample rate of the output stream.
        output: u32,
        /// Sample rate requested by the music player.
        player: u32,
    },
}

enum Command {
    Play {
        sound: Arc<DmxSound>,
        gain: [f32; 2],
        origin: SoundOrigin,
        priority: u16,
        pitch: f64,
    },
    SetGain {
        origin: SoundOrigin,
        gain: [f32; 2],
    },
    SetPitch {
        origin: SoundOrigin,
        ratio: f64,
    },
    Stop(SoundOrigin),
    StopAll,
    MasterGain(f32),
    StartMusic(Box<MusicPlayer>),
    StopMusic,
    MusicGain(f32),
    EffectsGain(f32),
}

struct Runtime {
    mixer: Mixer,
    commands: Consumer<Command>,
    retired: Producer<Box<MusicPlayer>>,
    channels: usize,
    master_gain: f32,
    effects_gain: f32,
    music_gain: f32,
    music: Option<Box<MusicPlayer>>,
    pending_retirement: Option<Box<MusicPlayer>>,
}

impl Runtime {
    fn new(
        sample_rate: std::num::NonZeroU32,
        channels: u16,
        max_channels: NonZeroUsize,
        commands: Consumer<Command>,
        retired: Producer<Box<MusicPlayer>>,
    ) -> Self {
        Self {
            mixer: Mixer::new(sample_rate, max_channels),
            commands,
            retired,
            channels: usize::from(channels).max(1),
            master_gain: 1.0,
            effects_gain: 1.0,
            music_gain: 1.0,
            music: None,
            pending_retirement: None,
        }
    }

    fn apply_commands(&mut self) {
        self.flush_retirement();
        for _ in 0..COMMAND_CAPACITY {
            let replaces_music = matches!(
                self.commands.peek(),
                Ok(Command::StartMusic(_) | Command::StopMusic)
            );
            // Dropping a player frees memory, which the audio callback must
            // not do. The command waits until the old player can be retired.
            if replaces_music
                && self.music.is_some()
                && (self.pending_retirement.is_some()
                    || self.retired.slots() == 0)
            {
                break;
            }
            let Ok(command) = self.commands.pop() else { break };
            match command {
                Command::Play { sound, gain, origin, priority, pitch } => {
                    if let Ok(id) =
                        self.mixer.play_from(sound, gain, origin, priority)
                    {
                        let _ = self.mixer.set_pitch(id, pitch);
                    }
                }
                Command::SetGain { origin, gain } => {
                    let _ = self.mixer.set_origin_gain(origin, gain);
                }
                Command::SetPitch { origin, ratio } => {
                    let _ = self.mixer.set_origin_pitch(origin, ratio);
                }
                Command::Stop(origin) => {
                    self.mixer.stop_origin(origin);
                }
                Command::StopAll => self.mixer.stop_all(),
                Command::MasterGain(gain) => self.master_gain = gain,
                Command::StartMusic(player) => self.replace_music(Some(player)),
                Command::StopMusic => self.replace_music(None),
                Command::MusicGain(gain) => self.music_gain = gain,
                Command::EffectsGain(gain) => self.effects_gain = gain,
            }
        }
    }

    fn replace_music(&mut self, player: Option<Box<MusicPlayer>>) {
        if let Some(old) = std::mem::replace(&mut self.music, player)
            && let Err(PushError::Full(old)) = self.retired.push(old)
        {
            self.pending_retirement = Some(old);
        }
    }

    fn flush_retirement(&mut self) {
        let Some(old) = self.pending_retirement.take() else { return };
        if let Err(PushError::Full(old)) = self.retired.push(old) {
            self.pending_retirement = Some(old);
        }
    }

    fn render<T>(&mut self, data: &mut [T])
    where
        T: SizedSample + FromSample<f32>,
    {
        self.apply_commands();
        let mut effects = [[0.0f32; 2]];
        let mut music = [[0.0f32; 2]];
        for output_frame in data.chunks_exact_mut(self.channels) {
            self.mixer.render(&mut effects);
            if let Some(player) = self.music.as_mut() {
                player.render(&mut music);
            } else {
                music = [[0.0; 2]];
            }
            let [[effect_left, effect_right]] = effects;
            let [[music_left, music_right]] = music;
            let left = ((effect_left * self.effects_gain
                + music_left * self.music_gain)
                * self.master_gain)
                .clamp(-1.0, 1.0);
            let right = ((effect_right * self.effects_gain
                + music_right * self.music_gain)
                * self.master_gain)
                .clamp(-1.0, 1.0);
            let mut outputs = output_frame.iter_mut();
            if self.channels == 1 {
                if let Some(sample) = outputs.next() {
                    *sample = T::from_sample((left + right) * 0.5);
                }
            } else {
                if let Some(sample) = outputs.next() {
                    *sample = T::from_sample(left);
                }
                if let Some(sample) = outputs.next() {
                    *sample = T::from_sample(right);
                }
                for sample in outputs {
                    *sample = T::from_sample(0.0);
                }
            }
        }
        for sample in data.chunks_exact_mut(self.channels).into_remainder() {
            *sample = T::EQUILIBRIUM;
        }
    }
}

/// A running default-device audio output stream.
///
/// Commands are sent through a bounded queue and applied on the audio callback.
/// Audio resources are retained by the output owner until its stream is stopped.
/// See [`AudioOutput::open_default`] for initialization.
pub struct AudioOutput {
    _stream: cpal::Stream,
    producer: Producer<Command>,
    retired: Consumer<Box<MusicPlayer>>,
    sample_rate: u32,
    sounds: Vec<Arc<DmxSound>>,
    stream_failed: Arc<AtomicBool>,
}

impl std::fmt::Debug for AudioOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioOutput")
            .field("cached_sounds", &self.sounds.len())
            .field("stream_failed", &self.stream_failed())
            .finish_non_exhaustive()
    }
}

impl AudioOutput {
    /// Opens and starts the default output device with bounded playback channels.
    ///
    /// The callback uses a nonblocking 256-command queue. It writes mono by
    /// averaging stereo, stereo to the first two channels, and silence to any
    /// additional output channels. Unsupported DSD formats are rejected.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::NoDevice`] when there is no default output,
    /// [`OutputError::Configuration`] when its configuration cannot be read,
    /// [`OutputError::UnsupportedFormat`] for DSD, or stream/configuration
    /// errors when output cannot start.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), redlink_audio::OutputError> {
    /// use std::num::NonZeroUsize;
    /// let output = redlink_audio::AudioOutput::open_default(NonZeroUsize::new(32).unwrap_or(NonZeroUsize::MIN))?;
    /// # drop(output);
    /// # Ok(())
    /// # }
    /// ```
    pub fn open_default(
        max_channels: NonZeroUsize,
    ) -> Result<Self, OutputError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(OutputError::NoDevice)?;
        let supported = device
            .default_output_config()
            .map_err(OutputError::Configuration)?;
        let format = supported.sample_format();
        let config = supported.config();
        let sample_rate = config.sample_rate;
        let (producer, consumer) = RingBuffer::new(COMMAND_CAPACITY);
        let (retired_producer, retired_consumer) =
            // Room for a player from every queued command and the one playing.
            RingBuffer::new(COMMAND_CAPACITY + 1);
        let failed = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::I8 => build::<i8>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I16 => build::<i16>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I24 => build::<cpal::I24>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I32 => build::<i32>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I64 => build::<i64>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U8 => build::<u8>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U16 => build::<u16>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U24 => build::<cpal::U24>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U32 => build::<u32>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U64 => build::<u64>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::F32 => build::<f32>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::F64 => build::<f64>(
                &device,
                config,
                consumer,
                retired_producer,
                max_channels,
                failed.clone(),
            )?,
            unsupported => {
                return Err(OutputError::UnsupportedFormat(unsupported));
            }
        };
        stream.play().map_err(OutputError::PlayStream)?;
        Ok(Self {
            _stream: stream,
            producer,
            retired: retired_consumer,
            sample_rate,
            sounds: Vec::new(),
            stream_failed: failed,
        })
    }

    /// Returns the output device sample rate in hertz.
    /// See [`AudioOutput::open_default`] for an example.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Queues a music player whose sample rate matches this output device.
    /// Replacing active music retires its player on the output owner thread.
    /// See [`AudioOutput::open_default`] for an example.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::SampleRateMismatch`] for a different rate or
    /// [`OutputError::QueueFull`] when the bounded command queue is full.
    pub fn start_music(
        &mut self,
        player: MusicPlayer,
    ) -> Result<(), OutputError> {
        if player.sample_rate() != self.sample_rate {
            return Err(OutputError::SampleRateMismatch {
                output: self.sample_rate,
                player: player.sample_rate(),
            });
        }
        self.push(Command::StartMusic(Box::new(player)))
    }

    /// Queues stopping the active music player.
    /// See [`AudioOutput::open_default`] for an example.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::QueueFull`] when the bounded command queue is full.
    pub fn stop_music(&mut self) -> Result<(), OutputError> {
        self.push(Command::StopMusic)
    }

    /// Queues a linear music-bus gain in `0..=1`.
    /// See [`AudioOutput::open_default`] for an example.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::InvalidControl`] for non-finite or out-of-range
    /// gains, or [`OutputError::QueueFull`] when the queue is full.
    pub fn set_music_gain(&mut self, gain: f32) -> Result<(), OutputError> {
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err(OutputError::InvalidControl(PlayError::InvalidGain));
        }
        self.push(Command::MusicGain(gain))
    }

    /// Queues a linear effects-bus gain in `0..=1`.
    /// See [`AudioOutput::open_default`] for an example.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::InvalidControl`] for non-finite or out-of-range
    /// gains, or [`OutputError::QueueFull`] when the queue is full.
    pub fn set_effects_gain(&mut self, gain: f32) -> Result<(), OutputError> {
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err(OutputError::InvalidControl(PlayError::InvalidGain));
        }
        self.push(Command::EffectsGain(gain))
    }

    /// Queues a sound for one origin with gain, priority and playback-rate ratio.
    ///
    /// Repeating an origin replaces its previous sound. A rejected queue push
    /// does not stop the running callback. Gains use `0..=1`; pitch uses
    /// `0.25..=4.0`.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::InvalidControl`] for invalid gain or pitch and
    /// [`OutputError::QueueFull`] when the command queue is full.
    pub fn play(
        &mut self,
        sound: Arc<DmxSound>,
        gain: [f32; 2],
        origin: SoundOrigin,
        priority: u16,
        pitch: f64,
    ) -> Result<(), OutputError> {
        if !gain
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        {
            return Err(OutputError::InvalidControl(PlayError::InvalidGain));
        }
        if !pitch.is_finite() || !(0.25..=4.0).contains(&pitch) {
            return Err(OutputError::InvalidControl(PlayError::InvalidPitch));
        }
        if !self.sounds.iter().any(|cached| Arc::ptr_eq(cached, &sound)) {
            self.sounds.push(Arc::clone(&sound));
        }
        self.push(Command::Play { sound, gain, origin, priority, pitch })
    }

    /// Queues a stereo gain change for an origin.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::InvalidControl`] for gains outside `0..=1` or
    /// [`OutputError::QueueFull`] when the command queue is full.
    pub fn set_gain(
        &mut self,
        origin: SoundOrigin,
        gain: [f32; 2],
    ) -> Result<(), OutputError> {
        if !gain
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        {
            return Err(OutputError::InvalidControl(PlayError::InvalidGain));
        }
        self.push(Command::SetGain { origin, gain })
    }

    /// Queues a playback-rate change for an origin.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::InvalidControl`] for values outside `0.25..=4.0`
    /// or [`OutputError::QueueFull`] when the command queue is full.
    pub fn set_pitch(
        &mut self,
        origin: SoundOrigin,
        ratio: f64,
    ) -> Result<(), OutputError> {
        if !ratio.is_finite() || !(0.25..=4.0).contains(&ratio) {
            return Err(OutputError::InvalidControl(PlayError::InvalidPitch));
        }
        self.push(Command::SetPitch { origin, ratio })
    }

    /// Queues stopping the sound associated with an origin.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::QueueFull`] when the command queue is full.
    pub fn stop(&mut self, origin: SoundOrigin) -> Result<(), OutputError> {
        self.push(Command::Stop(origin))
    }

    /// Queues stopping all active sounds.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::QueueFull`] when the command queue is full.
    pub fn stop_all(&mut self) -> Result<(), OutputError> {
        self.push(Command::StopAll)
    }

    /// Queues a master linear gain in `0..=1`.
    ///
    /// # Errors
    ///
    /// Returns [`OutputError::InvalidControl`] for an invalid gain or
    /// [`OutputError::QueueFull`] when the command queue is full.
    pub fn set_master_gain(&mut self, gain: f32) -> Result<(), OutputError> {
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err(OutputError::InvalidControl(PlayError::InvalidGain));
        }
        self.push(Command::MasterGain(gain))
    }

    /// Whether the device has reported an error that stopped the stream.
    /// Underruns and other errors the backend recovers from do not count.
    #[must_use]
    pub fn stream_failed(&self) -> bool {
        self.stream_failed.load(Ordering::Relaxed)
    }

    fn push(&mut self, command: Command) -> Result<(), OutputError> {
        self.drain_retired();
        self.producer.push(command).map_err(|_| OutputError::QueueFull)
    }

    fn drain_retired(&mut self) {
        while let Ok(player) = self.retired.pop() {
            drop(player);
        }
    }
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    consumer: Consumer<Command>,
    retired: Producer<Box<MusicPlayer>>,
    max_channels: NonZeroUsize,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, OutputError>
where
    T: SizedSample + FromSample<f32>,
{
    let rate = config.sample_rate;
    let channels = config.channels;
    let rate = std::num::NonZeroU32::new(rate).ok_or(
        OutputError::InvalidConfiguration("device reported a zero sample rate"),
    )?;
    let mut runtime =
        Runtime::new(rate, channels, max_channels, consumer, retired);
    let stream = device
        .build_output_stream::<T, _, _>(
            config,
            move |data, _| runtime.render(data),
            move |error: cpal::Error| {
                if ends_stream(error.kind()) {
                    failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(OutputError::BuildStream)?;
    Ok(stream)
}

/// Whether a stream error stops the stream: the device or its host is gone,
/// or the stream must be rebuilt. The backend keeps the stream running after
/// any other error, such as an underrun or the transient ALSA I/O error that
/// PipeWire's ALSA plugin can report just after a stream starts.
const fn ends_stream(kind: cpal::ErrorKind) -> bool {
    matches!(
        kind,
        cpal::ErrorKind::DeviceNotAvailable
            | cpal::ErrorKind::HostUnavailable
            | cpal::ErrorKind::StreamInvalidated
    )
}

#[cfg(test)]
mod tests;
