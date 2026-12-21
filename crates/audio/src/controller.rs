//! MIDI controller numbers used by scores and the synthesizer.

pub(crate) const MODULATION: u8 = 1;
pub(crate) const VOLUME: u8 = 7;
pub(crate) const PAN: u8 = 10;
pub(crate) const EXPRESSION: u8 = 11;
pub(crate) const BANK_SELECT_LSB: u8 = 32;
pub(crate) const SUSTAIN: u8 = 64;
pub(crate) const SOFT_PEDAL: u8 = 67;
pub(crate) const REVERB_DEPTH: u8 = 91;
pub(crate) const CHORUS_DEPTH: u8 = 93;
pub(crate) const ALL_SOUND_OFF: u8 = 120;
pub(crate) const RESET_ALL_CONTROLLERS: u8 = 121;
pub(crate) const ALL_NOTES_OFF: u8 = 123;
pub(crate) const MONO_MODE: u8 = 126;
pub(crate) const POLY_MODE: u8 = 127;
