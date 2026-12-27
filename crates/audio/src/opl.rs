//! Plays MIDI channel messages on an emulated OPL chip with `GENMIDI`
//! instruments.

use std::num::NonZeroU32;
use std::sync::Arc;

use opal_nrp::Opal;
use redlink_resources::{
    GenmidiBank, GenmidiInstrument, GenmidiOperator, MidiChannelMessage,
};

use crate::controller;

const VOICES: usize = 18;
/// The chip's own sample rate, which scales its frequency numbers.
const CHIP_SAMPLE_RATE: u32 = 49_716;
/// Turns on the OPL3 extensions: 18 channels and stereo output.
const OPL3_MODE_REGISTER: u16 = 0x105;
/// Bit 5 lets an OPL2 choose waveforms. An OPL3 ignores it; Doom sets it.
const WAVEFORM_SELECT_REGISTER: u16 = 0x001;

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    program: u8,
    volume: u8,
    expression: u8,
    pan: u8,
    bend: u16,
    sustain: bool,
    mono: bool,
}

impl ChannelState {
    const DEFAULT: Self = Self {
        program: 0,
        volume: 100,
        expression: 127,
        pan: 64,
        bend: 8192,
        sustain: false,
        mono: false,
    };
}

#[derive(Clone, Copy, Debug)]
struct VoiceState {
    channel: u8,
    key: u8,
    midi_key: u8,
    velocity: u8,
    instrument: GenmidiInstrument,
    voice_index: u8,
    key_down: bool,
    age: u64,
}

/// A sample-rate-specific OPL3 synthesizer for decoded `GENMIDI` banks.
///
/// Channel events program the software chip immediately. Score timing remains
/// with the caller, which sends [`MidiChannelMessage`] at the scheduled time.
pub struct OplSynth {
    chip: Opal,
    bank: Arc<GenmidiBank>,
    sample_rate: NonZeroU32,
    channels: [ChannelState; 16],
    voices: [Option<VoiceState>; VOICES],
    pending_key_on: [u32; VOICES],
    next_age: u64,
}

impl std::fmt::Debug for OplSynth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OplSynth")
            .field("sample_rate", &self.chip.sample_rate())
            .field(
                "active_voices",
                &self.voices.iter().filter(|voice| voice.is_some()).count(),
            )
            .finish_non_exhaustive()
    }
}

impl OplSynth {
    /// Creates an OPL3 synthesizer for the supplied instrument bank.
    #[must_use]
    pub fn new(bank: Arc<GenmidiBank>, sample_rate: NonZeroU32) -> Self {
        let mut synth = Self {
            chip: Opal::new(sample_rate.get()),
            bank,
            sample_rate,
            channels: [ChannelState::DEFAULT; 16],
            voices: [None; VOICES],
            pending_key_on: [0; VOICES],
            next_age: 0,
        };
        synth.chip.write(OPL3_MODE_REGISTER, 1);
        synth.chip.write(WAVEFORM_SELECT_REGISTER, 0x20);
        synth
    }

    /// Applies a MIDI channel message. Invalid channels and notes are ignored.
    pub fn handle(&mut self, channel: u8, message: MidiChannelMessage) {
        let Some(state) = self.channels.get(usize::from(channel)).copied()
        else {
            return;
        };
        match message {
            MidiChannelMessage::NoteOn { key, velocity } if velocity != 0 => {
                self.note_on(channel, key, velocity, state)
            }
            MidiChannelMessage::NoteOn { key, .. }
            | MidiChannelMessage::NoteOff { key, .. } => {
                self.note_off(channel, key, state)
            }
            MidiChannelMessage::ProgramChange { program } => {
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    state.program = program;
                }
            }
            MidiChannelMessage::PitchBend { value } => {
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    state.bend = value.min(16383);
                }
                self.update_channel_pitch(channel);
            }
            MidiChannelMessage::Controller { controller, value } => {
                self.control_change(channel, controller, value)
            }
            MidiChannelMessage::Aftertouch { key, velocity } => {
                self.note_pressure(channel, key, velocity)
            }
            MidiChannelMessage::ChannelAftertouch { velocity } => {
                self.channel_pressure(channel, velocity)
            }
        }
    }

    /// Renders stereo floating-point frames in the range `[-1.0, 1.0]`.
    pub fn render(&mut self, output: &mut [[f32; 2]]) {
        for frame in output {
            let (left, right) = self.chip.sample();
            *frame = [f32::from(left) / 32768.0, f32::from(right) / 32768.0];
            self.advance_key_ons();
        }
    }

    /// Releases every active note while preserving channel controls.
    pub fn all_notes_off(&mut self) {
        for slot in 0..VOICES {
            self.release_slot(slot);
        }
    }

    /// Resets the chip, voices, and channel controls.
    pub fn reset(&mut self) {
        self.chip.reset();
        self.chip.write(OPL3_MODE_REGISTER, 1);
        self.chip.write(WAVEFORM_SELECT_REGISTER, 0x20);
        self.channels = [ChannelState::DEFAULT; 16];
        self.voices = [None; VOICES];
        self.pending_key_on = [0; VOICES];
        self.next_age = 0;
    }

    fn note_on(
        &mut self,
        channel: u8,
        midi_key: u8,
        velocity: u8,
        state: ChannelState,
    ) {
        if midi_key > 127 {
            return;
        }
        if state.mono {
            for slot in 0..VOICES {
                if self
                    .voices
                    .get(slot)
                    .and_then(Option::as_ref)
                    .is_some_and(|voice| voice.channel == channel)
                {
                    self.release_slot(slot);
                }
            }
        }
        let Some(instrument) =
            self.instrument_for(channel, midi_key, state.program)
        else {
            return;
        };
        let count = if instrument.is_double_voice() { 2 } else { 1 };
        let mut first_slot = None;
        for voice_index in 0..count {
            let slot = self.allocate_slot(first_slot);
            let key = effective_key(instrument, voice_index, midi_key);
            let voice = VoiceState {
                channel,
                key,
                midi_key,
                velocity,
                instrument,
                voice_index: voice_index as u8,
                key_down: true,
                age: self.next_age,
            };
            self.next_age = self.next_age.saturating_add(1);
            if let Some(entry) = self.voices.get_mut(slot) {
                *entry = Some(voice);
            }
            self.program_voice(slot, voice);
            if let Some(pending) = self.pending_key_on.get_mut(slot) {
                *pending = key_on_delay(self.sample_rate.get());
            }
            first_slot.get_or_insert(slot);
        }
    }

    fn instrument_for(
        &self,
        channel: u8,
        key: u8,
        program: u8,
    ) -> Option<GenmidiInstrument> {
        if channel == 9 {
            let index = usize::from(key.checked_sub(35)?);
            self.bank.percussion().get(index).copied()
        } else {
            self.bank.instruments().get(usize::from(program)).copied()
        }
    }

    fn allocate_slot(&mut self, exclude: Option<usize>) -> usize {
        if let Some(index) =
            self.voices.iter().enumerate().find_map(|(index, voice)| {
                (voice.is_none() && Some(index) != exclude).then_some(index)
            })
        {
            return index;
        }
        let index = self
            .voices
            .iter()
            .enumerate()
            .filter(|(index, voice)| voice.is_some() && Some(*index) != exclude)
            .min_by_key(|(_, voice)| {
                voice.as_ref().map_or(u64::MAX, |voice| voice.age)
            })
            .map_or(0, |(index, _)| index);
        self.release_slot(index);
        index
    }

    fn note_off(&mut self, channel: u8, midi_key: u8, state: ChannelState) {
        for slot in 0..VOICES {
            let matched =
                self.voices.get(slot).and_then(Option::as_ref).is_some_and(
                    |voice| {
                        voice.channel == channel
                            && voice.midi_key == midi_key
                            && voice.key_down
                    },
                );
            if !matched {
                continue;
            }
            if state.sustain {
                if let Some(Some(voice)) = self.voices.get_mut(slot) {
                    voice.key_down = false;
                }
            } else {
                self.release_slot(slot);
            }
        }
    }

    fn control_change(&mut self, channel: u8, controller: u8, value: u8) {
        match controller {
            controller::VOLUME | controller::EXPRESSION => {
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    if controller == controller::VOLUME {
                        state.volume = value.min(127);
                    } else {
                        state.expression = value.min(127);
                    }
                }
                self.update_channel_levels(channel);
            }
            controller::PAN => {
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    state.pan = value.min(127);
                }
                self.update_channel_pan(channel);
            }
            controller::SUSTAIN => {
                let was_down = self
                    .channels
                    .get(usize::from(channel))
                    .is_some_and(|state| state.sustain);
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    state.sustain = value >= 64;
                }
                if was_down && value < 64 {
                    self.release_sustained(channel);
                }
            }
            controller::ALL_SOUND_OFF => self.all_sound_off(channel),
            controller::ALL_NOTES_OFF => self.all_notes_off_channel(channel),
            controller::RESET_ALL_CONTROLLERS => self.reset_controls(channel),
            controller::MONO_MODE => {
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    state.mono = true;
                }
            }
            controller::POLY_MODE => {
                if let Some(state) = self.channels.get_mut(usize::from(channel))
                {
                    state.mono = false;
                }
            }
            _ => {}
        }
    }

    fn release_sustained(&mut self, channel: u8) {
        for slot in 0..VOICES {
            let release =
                self.voices.get(slot).and_then(Option::as_ref).is_some_and(
                    |voice| voice.channel == channel && !voice.key_down,
                );
            if release {
                self.release_slot(slot);
            }
        }
    }

    fn all_sound_off(&mut self, channel: u8) {
        for slot in 0..VOICES {
            let voice = self.voices.get(slot).and_then(Option::as_ref).copied();
            let Some(voice) = voice.filter(|voice| voice.channel == channel)
            else {
                continue;
            };
            if let (Some(patch), Some((modulator, carrier, _))) = (
                voice.instrument.voices.get(usize::from(voice.voice_index)),
                register_offsets(slot),
            ) {
                if patch.feedback & 1 != 0 {
                    self.chip.write(
                        0x40 + modulator,
                        (patch.modulator.scale & 0xc0) | 63,
                    );
                }
                self.chip
                    .write(0x40 + carrier, (patch.carrier.scale & 0xc0) | 63);
            }
            self.release_slot(slot);
        }
    }

    fn all_notes_off_channel(&mut self, channel: u8) {
        let state = self
            .channels
            .get(usize::from(channel))
            .copied()
            .unwrap_or(ChannelState::DEFAULT);
        for slot in 0..VOICES {
            let key = self
                .voices
                .get(slot)
                .and_then(Option::as_ref)
                .filter(|voice| voice.channel == channel && voice.key_down)
                .map(|voice| voice.midi_key);
            if let Some(key) = key {
                self.note_off(channel, key, state);
            }
        }
    }

    fn reset_controls(&mut self, channel: u8) {
        let Some(previous) = self.channels.get(usize::from(channel)).copied()
        else {
            return;
        };
        if previous.sustain {
            self.release_sustained(channel);
        }
        let volume = previous.volume;
        let program = previous.program;
        let Some(state) = self.channels.get_mut(usize::from(channel)) else {
            return;
        };
        *state = ChannelState::DEFAULT;
        state.program = program;
        state.volume = volume;
        self.update_channel_levels(channel);
        self.update_channel_pan(channel);
        self.update_channel_pitch(channel);
    }

    fn program_voice(&mut self, slot: usize, voice: VoiceState) {
        let Some(channel) =
            self.channels.get(usize::from(voice.channel)).copied()
        else {
            return;
        };
        let Some(patch) = voice
            .instrument
            .voices
            .get(usize::from(voice.voice_index))
            .copied()
        else {
            return;
        };
        let Some((modulator, carrier, channel_register)) =
            register_offsets(slot)
        else {
            return;
        };
        let gain = f32::from(voice.velocity.min(127)) / 127.0
            * f32::from(channel.volume)
            / 127.0
            * f32::from(channel.expression)
            / 127.0;
        // Bit 0 selects additive synthesis, where both operators are heard.
        // Otherwise the modulator's level shapes the timbre, not the volume.
        let mod_level = if patch.feedback & 1 != 0 {
            adjust_level(patch.modulator.level, gain)
        } else {
            patch.modulator.level & 0x3f
        };
        write_operator(&mut self.chip, modulator, patch.modulator, mod_level);
        write_operator(
            &mut self.chip,
            carrier,
            patch.carrier,
            adjust_level(patch.carrier.level, gain),
        );
        // 0x30 enables the left and right outputs, which OPL3 mode needs.
        self.chip
            .write(0xC0 + channel_register, (patch.feedback & 0x0f) | 0x30);
        self.chip.pan(chip_channel(slot), channel.pan);
        self.write_frequency(slot, voice, channel.bend, false);
    }

    fn update_voice_levels(&mut self, slot: usize, voice: VoiceState) {
        let Some(channel) =
            self.channels.get(usize::from(voice.channel)).copied()
        else {
            return;
        };
        let Some(patch) = voice
            .instrument
            .voices
            .get(usize::from(voice.voice_index))
            .copied()
        else {
            return;
        };
        let Some((modulator, carrier, _)) = register_offsets(slot) else {
            return;
        };
        let gain = f32::from(voice.velocity.min(127)) / 127.0
            * f32::from(channel.volume)
            / 127.0
            * f32::from(channel.expression)
            / 127.0;
        if patch.feedback & 1 != 0 {
            self.chip.write(
                0x40 + modulator,
                (patch.modulator.scale & 0xc0)
                    | adjust_level(patch.modulator.level, gain),
            );
        }
        self.chip.write(
            0x40 + carrier,
            (patch.carrier.scale & 0xc0)
                | adjust_level(patch.carrier.level, gain),
        );
    }

    fn advance_key_ons(&mut self) {
        for slot in 0..VOICES {
            let Some(delay) = self.pending_key_on.get_mut(slot) else {
                continue;
            };
            if *delay == 0 {
                continue;
            }
            *delay -= 1;
            if *delay == 0 {
                let voice =
                    self.voices.get(slot).and_then(Option::as_ref).copied();
                if let Some(voice) = voice {
                    let bend = self
                        .channels
                        .get(usize::from(voice.channel))
                        .map_or(8192, |state| state.bend);
                    self.write_frequency(slot, voice, bend, true);
                }
            }
        }
    }

    fn write_frequency(
        &mut self,
        slot: usize,
        voice: VoiceState,
        bend: u16,
        key_down: bool,
    ) {
        if let Some((a_register, a_value, b_register, b_value)) =
            frequency_values(slot, voice, bend, key_down)
        {
            self.chip.write(a_register, a_value);
            self.chip.write(b_register, b_value);
        }
    }

    fn update_channel_pitch(&mut self, channel: u8) {
        let Some(state) = self.channels.get(usize::from(channel)).copied()
        else {
            return;
        };
        for slot in 0..VOICES {
            let voice = self.voices.get(slot).and_then(Option::as_ref).copied();
            if let Some(voice) = voice.filter(|voice| voice.channel == channel)
            {
                self.write_frequency(
                    slot,
                    voice,
                    state.bend,
                    self.pending_key_on
                        .get(slot)
                        .is_some_and(|delay| *delay == 0)
                        && (voice.key_down || state.sustain),
                );
            }
        }
    }

    fn update_channel_pan(&mut self, channel: u8) {
        let Some(pan) =
            self.channels.get(usize::from(channel)).map(|state| state.pan)
        else {
            return;
        };
        for slot in 0..VOICES {
            if self
                .voices
                .get(slot)
                .and_then(Option::as_ref)
                .is_some_and(|voice| voice.channel == channel)
            {
                self.chip.pan(chip_channel(slot), pan);
            }
        }
    }

    fn update_channel_levels(&mut self, channel: u8) {
        for slot in 0..VOICES {
            let voice = self.voices.get(slot).and_then(Option::as_ref).copied();
            if let Some(voice) = voice.filter(|voice| voice.channel == channel)
            {
                self.update_voice_levels(slot, voice);
            }
        }
    }

    fn note_pressure(&mut self, channel: u8, key: u8, velocity: u8) {
        for slot in 0..VOICES {
            let voice = self.voices.get(slot).and_then(Option::as_ref).copied();
            if let Some(mut voice) = voice.filter(|voice| {
                voice.channel == channel && voice.midi_key == key
            }) {
                voice.velocity = velocity.min(127);
                if let Some(entry) = self.voices.get_mut(slot) {
                    *entry = Some(voice);
                }
                self.update_voice_levels(slot, voice);
            }
        }
    }

    fn channel_pressure(&mut self, channel: u8, velocity: u8) {
        for slot in 0..VOICES {
            let voice = self.voices.get(slot).and_then(Option::as_ref).copied();
            if let Some(mut voice) =
                voice.filter(|voice| voice.channel == channel)
            {
                voice.velocity = velocity.min(127);
                if let Some(entry) = self.voices.get_mut(slot) {
                    *entry = Some(voice);
                }
                self.update_voice_levels(slot, voice);
            }
        }
    }

    fn release_slot(&mut self, slot: usize) {
        let voice = self.voices.get(slot).and_then(Option::as_ref).copied();
        if let Some(voice) = voice {
            let bend = self
                .channels
                .get(usize::from(voice.channel))
                .map_or(8192, |state| state.bend);
            if let Some((_, _, register, value)) =
                frequency_values(slot, voice, bend, false)
            {
                self.chip.write(register, value);
            }
        }
        if let Some(entry) = self.voices.get_mut(slot) {
            *entry = None;
        }
        if let Some(delay) = self.pending_key_on.get_mut(slot) {
            *delay = 0;
        }
    }
}

fn chip_channel(slot: usize) -> u16 {
    if slot < 9 { slot as u16 } else { 0x100 | (slot as u16 - 9) }
}

/// Output frames a key-on waits, so that the chip runs at least one sample
/// with the key off: its envelope restarts only from the release stage. One
/// frame is added because the first after a reset runs no chip sample.
fn key_on_delay(sample_rate: u32) -> u32 {
    sample_rate.div_ceil(CHIP_SAMPLE_RATE) + 1
}

fn register_offsets(slot: usize) -> Option<(u16, u16, u16)> {
    if slot >= VOICES {
        return None;
    }
    let local = slot % 9;
    let bank = if slot >= 9 { 0x100 } else { 0 };
    let operator = bank + ((local % 3) + (local / 3) * 8) as u16;
    let channel = bank + local as u16;
    Some((operator, operator + 3, channel))
}

fn effective_key(
    instrument: GenmidiInstrument,
    voice_index: usize,
    key: u8,
) -> u8 {
    let mut note = if instrument.is_fixed_pitch() {
        i32::from(instrument.fixed_note)
    } else {
        let offset = instrument
            .voices
            .get(voice_index)
            .map_or(0, |voice| voice.base_note_offset);
        i32::from(key) + i32::from(offset)
    };
    // QUIRK: out-of-range notes fold by octaves into 0 to 95, as in Chocolate
    // Doom's FrequencyForVoice.
    if note < 0 {
        note = note.rem_euclid(12);
    }
    if note > 95 {
        note = 84 + (note - 84).rem_euclid(12);
    }
    note as u8
}

fn frequency_values(
    slot: usize,
    voice: VoiceState,
    bend: u16,
    key_down: bool,
) -> Option<(u16, u8, u16, u8)> {
    let (_, _, channel) = register_offsets(slot)?;
    // The second voice is detuned in 1/32 semitones, 64 being none.
    let fine = if voice.voice_index == 1 {
        (f32::from(voice.instrument.fine_tuning / 2) - 64.0) / 32.0
    } else {
        0.0
    };
    // The full bend range is two semitones each way, as in DMX.
    let bend = (f32::from(bend.min(16383)) - 8192.0) / 8192.0 * 2.0;
    let semitones = f32::from(voice.key) - 69.0 + fine + bend;
    // DMX pitches MIDI notes one octave above concert pitch.
    let hz = 880.0 * 2.0f32.powf(semitones / 12.0);
    // The lowest block whose 10-bit frequency number reaches the pitch gives
    // the finest steps.
    let mut chosen = (0u8, 0u16);
    for block in 0..=7u8 {
        let fnum = (hz * 2.0f32.powi(20 - i32::from(block))
            / CHIP_SAMPLE_RATE as f32)
            .round();
        if fnum <= 1023.0 {
            chosen = (block, fnum.max(0.0) as u16);
            break;
        }
    }
    let (block, fnum) = chosen;
    Some((
        0xA0 + channel,
        (fnum & 0xff) as u8,
        0xB0 + channel,
        ((fnum >> 8) as u8 & 3) | (block << 2) | (u8::from(key_down) << 5),
    ))
}

fn write_operator(
    chip: &mut Opal,
    offset: u16,
    operator: GenmidiOperator,
    level: u8,
) {
    chip.write(0x20 + offset, operator.tremolo);
    chip.write(0x40 + offset, (operator.scale & 0xc0) | (level & 0x3f));
    chip.write(0x60 + offset, operator.attack);
    chip.write(0x80 + offset, operator.sustain);
    chip.write(0xE0 + offset, operator.waveform);
}

/// Adds `gain` to an operator's level register, in steps of 0.75 dB up to 63.
///
/// This departs from DMX, whose volume table falls about twice as fast in
/// decibels and which ignores the carrier's own level.
fn adjust_level(original: u8, gain: f32) -> u8 {
    let attenuation =
        if gain <= 0.0 { 63.0 } else { (-20.0 * gain.log10() / 0.75).round() };
    (u16::from(original & 0x3f) + attenuation.clamp(0.0, 63.0) as u16).min(63)
        as u8
}

#[cfg(test)]
mod tests;
