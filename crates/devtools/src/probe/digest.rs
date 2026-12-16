//! The digest the probe records: FNV-1a over the bits of every value, so a
//! change of one bit anywhere changes it.

use std::fmt::Debug;

const OFFSET: u64 = 14_695_981_039_346_656_037;
const PRIME: u64 = 1_099_511_628_211;

#[derive(Clone, Copy, Debug)]
pub(super) struct Digest(u64);

impl Digest {
    pub(super) const fn new() -> Self {
        Self(OFFSET)
    }

    pub(super) const fn value(self) -> u64 {
        self.0
    }

    fn byte(&mut self, byte: u8) {
        self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(PRIME);
    }

    pub(super) fn number(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.byte(byte);
        }
    }

    pub(super) fn flag(&mut self, value: bool) {
        self.number(u64::from(value));
    }

    pub(super) fn text(&mut self, text: &str) {
        for byte in text.bytes() {
            self.byte(byte);
        }
        self.number(0xff);
    }

    /// Everything `Debug` shows, private fields included.
    pub(super) fn debug(&mut self, value: &dyn Debug) {
        self.text(&format!("{value:?}"));
    }
}
