//! Interface sounds waiting to play centred, such as menu and intermission
//! sounds.

use std::collections::VecDeque;

use redlink_definitions::SoundEffect;

/// Sounds kept between two frames; a fifth sound in one frame is dropped.
const CAPACITY: usize = 4;

/// The interface sounds queued since the last frame, oldest first.
#[derive(Debug, Default)]
pub(crate) struct PresentationSounds(VecDeque<SoundEffect>);

impl PresentationSounds {
    /// Queues a sound, keeping the earlier ones when the queue is full.
    pub(crate) fn push(&mut self, effect: SoundEffect) {
        if self.0.len() < CAPACITY {
            self.0.push_back(effect);
        }
    }

    /// Takes every queued sound, oldest first.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn take(&mut self) -> Vec<SoundEffect> {
        self.0.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_sounds_in_one_frame_both_play_oldest_first() {
        let mut queue = PresentationSounds::default();
        queue.push(SoundEffect::Switch);
        queue.push(SoundEffect::Grunt);
        assert_eq!(queue.take(), [SoundEffect::Switch, SoundEffect::Grunt]);
        assert!(queue.take().is_empty());
    }

    #[test]
    fn a_full_queue_keeps_its_oldest_sounds() {
        let mut queue = PresentationSounds::default();
        for effect in [
            SoundEffect::Pistol,
            SoundEffect::Switch,
            SoundEffect::Grunt,
            SoundEffect::StoneMove,
            SoundEffect::ExitSwitch,
        ] {
            queue.push(effect);
        }
        assert_eq!(queue.take().len(), CAPACITY);
        assert_eq!(queue.0.len(), 0);
    }
}
