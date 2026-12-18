use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::{DmxSound, Mixer, PlayError, SoundOrigin};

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
}

struct Runtime {
    mixer: Mixer,
    commands: Consumer<Command>,
    channels: usize,
    master_gain: f32,
}

impl Runtime {
    fn new(
        sample_rate: std::num::NonZeroU32,
        channels: u16,
        max_channels: NonZeroUsize,
        commands: Consumer<Command>,
    ) -> Self {
        Self {
            mixer: Mixer::new(sample_rate, max_channels),
            commands,
            channels: usize::from(channels).max(1),
            master_gain: 1.0,
        }
    }

    fn apply_commands(&mut self) {
        for _ in 0..COMMAND_CAPACITY {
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
            }
        }
    }

    fn render<T>(&mut self, data: &mut [T])
    where
        T: SizedSample + FromSample<f32>,
    {
        self.apply_commands();
        let mut frame = [[0.0f32; 2]];
        for output_frame in data.chunks_exact_mut(self.channels) {
            self.mixer.render(&mut frame);
            let [[left, right]] = frame;
            let left = left * self.master_gain;
            let right = right * self.master_gain;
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
        let (producer, consumer) = RingBuffer::new(COMMAND_CAPACITY);
        let failed = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::I8 => build::<i8>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I16 => build::<i16>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I24 => build::<cpal::I24>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I32 => build::<i32>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::I64 => build::<i64>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U8 => build::<u8>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U16 => build::<u16>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U24 => build::<cpal::U24>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U32 => build::<u32>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::U64 => build::<u64>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::F32 => build::<f32>(
                &device,
                config,
                consumer,
                max_channels,
                failed.clone(),
            )?,
            SampleFormat::F64 => build::<f64>(
                &device,
                config,
                consumer,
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
            sounds: Vec::new(),
            stream_failed: failed,
        })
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

    /// Whether the device has reported a stream error.
    #[must_use]
    pub fn stream_failed(&self) -> bool {
        self.stream_failed.load(Ordering::Relaxed)
    }

    fn push(&mut self, command: Command) -> Result<(), OutputError> {
        self.producer.push(command).map_err(|_| OutputError::QueueFull)
    }
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    consumer: Consumer<Command>,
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
    let mut runtime = Runtime::new(rate, channels, max_channels, consumer);
    let stream = device
        .build_output_stream::<T, _, _>(
            config,
            move |data, _| runtime.render(data),
            move |_| failed.store(true, Ordering::Relaxed),
            None,
        )
        .map_err(OutputError::BuildStream)?;
    Ok(stream)
}

#[cfg(test)]
mod tests;
