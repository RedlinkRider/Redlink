//! Doom's episode map behind the intermission: its animations, the splats
//! on finished levels and the "you are here" pointer. Source:
//! `WI_initAnimatedBack`, `WI_updateAnimatedBack`, `WI_drawOnLnode`,
//! `WI_drawShowNextLoc`.

use redlink_definitions::{EpisodeMap, IntermissionAnimationKind};

use crate::screen::ScreenPicture;
use crate::ui::ScreenUiBuilder;

const TICS_PER_SECOND: f32 = 35.0;
/// The level the secret exit leads to, counted from 0.
const SECRET_LEVEL: u8 = 8;

/// An episode map's animation state.
pub(super) struct IntermissionMap {
    episode: u8,
    map: &'static EpisodeMap,
    /// The level just finished and the one entered, counted from 0.
    finished: u8,
    entering: Option<u8>,
    did_secret: bool,
    /// Each animation's frame, if it shows yet, and the tic it next turns.
    frames: Vec<(Option<u8>, u32)>,
    tic: u32,
    counting_stats: bool,
    pending_seconds: f32,
    random: fastrand::Rng,
}

impl IntermissionMap {
    /// The map for leaving `finished` for `entering`, both `E#M#` names;
    /// `None` outside Doom's first three episodes.
    pub(super) fn new(
        finished: &str,
        entering: Option<&str>,
        did_secret: bool,
        seed: u64,
    ) -> Option<Self> {
        let (episode, finished) = episode_level(finished)?;
        let map = redlink_definitions::episode_map(episode)?;
        let entering = entering.and_then(episode_level).map(|(_, level)| level);
        let mut map = Self {
            episode,
            map,
            finished,
            entering,
            did_secret,
            frames: Vec::new(),
            tic: 0,
            counting_stats: true,
            pending_seconds: 0.0,
            random: fastrand::Rng::with_seed(seed),
        };
        map.restart(true);
        Some(map)
    }

    /// Starts the animations again, as each intermission stage does.
    pub(super) fn restart(&mut self, counting_stats: bool) {
        self.counting_stats = counting_stats;
        let tic = self.tic;
        self.frames = self
            .map
            .animations
            .iter()
            .map(|animation| {
                let wait = match animation.kind {
                    IntermissionAnimationKind::Always => {
                        1 + self
                            .random
                            .u32(..u32::from(animation.period_tics.max(1)))
                    }
                    IntermissionAnimationKind::Entering(_) => 1,
                };
                (None, tic + wait)
            })
            .collect();
    }

    /// Runs the tics in `elapsed` and returns whether a frame changed.
    pub(super) fn advance(&mut self, elapsed: f32) -> bool {
        self.pending_seconds += elapsed;
        let mut changed = false;
        while self.pending_seconds >= 1.0 / TICS_PER_SECOND {
            self.pending_seconds -= 1.0 / TICS_PER_SECOND;
            self.tic += 1;
            changed |= self.step();
        }
        changed
    }

    fn step(&mut self) -> bool {
        let mut changed = false;
        for (index, (animation, (frame, next_tic))) in
            self.map.animations.iter().zip(&mut self.frames).enumerate()
        {
            if *next_tic != self.tic {
                continue;
            }
            match animation.kind {
                IntermissionAnimationKind::Always => {
                    let next = frame.map_or(0, |frame| frame + 1);
                    *frame =
                        Some(if next >= animation.frames { 0 } else { next });
                    *next_tic = self.tic + u32::from(animation.period_tics);
                    changed = true;
                }
                // The original holds the secret level's tower still while
                // the stats count.
                IntermissionAnimationKind::Entering(level)
                    if self.entering == Some(level)
                        && !(self.counting_stats && index == 7) =>
                {
                    let next = frame.map_or(0, |frame| frame + 1);
                    *frame = Some(next.min(animation.frames.saturating_sub(1)));
                    *next_tic = self.tic + u32::from(animation.period_tics);
                    changed = true;
                }
                IntermissionAnimationKind::Entering(_) => {}
            }
        }
        changed
    }

    /// Draws the animations' current frames over the backdrop.
    pub(super) fn append_animations(
        &self,
        picture: &dyn Fn(&str) -> Option<ScreenPicture>,
        builder: &mut ScreenUiBuilder,
    ) {
        for (index, (animation, (frame, _))) in
            self.map.animations.iter().zip(&self.frames).enumerate()
        {
            let Some(frame) = frame else { continue };
            let name = format!("WIA{}{index:02}{frame:02}", self.episode - 1);
            if let Some(frame) = picture(&name) {
                let [x, y] = animation.position;
                builder.picture(frame, [f32::from(x), f32::from(y)]);
            }
        }
    }

    /// Splats the finished levels and points at the one entered.
    pub(super) fn append_locations(
        &self,
        picture: &dyn Fn(&str) -> Option<ScreenPicture>,
        pointer_on: bool,
        builder: &mut ScreenUiBuilder,
    ) {
        let splat = picture("WISPLAT");
        // After the secret level, the levels up to the one entered count.
        let last = if self.finished == SECRET_LEVEL {
            self.entering.map_or(0, |level| level.saturating_sub(1))
        } else {
            self.finished
        };
        let splatted =
            (0..=last).chain(self.did_secret.then_some(SECRET_LEVEL));
        for level in splatted {
            self.append_on_spot(level, &[splat], builder);
        }
        if pointer_on && let Some(level) = self.entering {
            let pointers = [picture("WIURH0"), picture("WIURH1")];
            self.append_on_spot(level, &pointers, builder);
        }
    }

    /// Draws the first picture that fits the screen at a level's spot.
    fn append_on_spot(
        &self,
        level: u8,
        pictures: &[Option<ScreenPicture>],
        builder: &mut ScreenUiBuilder,
    ) {
        let Some(&[x, y]) = self.map.level_spots.get(usize::from(level)) else {
            return;
        };
        let fitting = pictures.iter().flatten().find(|picture| {
            let left = i32::from(x) - i32::from(picture.offset[0]);
            let top = i32::from(y) - i32::from(picture.offset[1]);
            left >= 0
                && top >= 0
                && left + i32::from(picture.width) < 320
                && top + i32::from(picture.height) < 200
        });
        if let Some(picture) = fitting {
            builder.picture(
                *picture,
                [
                    f32::from(x - picture.offset[0]),
                    f32::from(y - picture.offset[1]),
                ],
            );
        }
    }
}

/// An `E#M#` name's episode, counted from 1, and level, counted from 0.
fn episode_level(name: &str) -> Option<(u8, u8)> {
    let bytes = name.as_bytes();
    match bytes {
        [b'E', episode, b'M', level] => {
            Some((episode.checked_sub(b'0')?, level.checked_sub(b'1')?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::IntermissionMap;

    const TIC: f32 = 1.0 / 35.0 + 1e-6;

    #[test]
    fn only_doom_episodes_one_to_three_have_maps() {
        assert!(IntermissionMap::new("E1M1", Some("E1M2"), false, 0).is_some());
        assert!(IntermissionMap::new("E3M9", Some("E3M7"), false, 0).is_some());
        assert!(IntermissionMap::new("E4M1", Some("E4M2"), false, 0).is_none());
        assert!(
            IntermissionMap::new("MAP01", Some("MAP02"), false, 0).is_none()
        );
    }

    #[test]
    fn level_animations_show_only_for_the_level_entered() {
        let mut map =
            IntermissionMap::new("E2M2", Some("E2M3"), false, 0).unwrap();
        map.advance(TIC);
        let shown: Vec<_> =
            map.frames.iter().map(|(frame, _)| frame.is_some()).collect();
        assert_eq!(
            shown,
            [false, true, false, false, false, false, false, false, false]
        );
    }

    #[test]
    fn the_secret_tower_waits_until_the_stats_are_counted() {
        let mut map =
            IntermissionMap::new("E2M5", Some("E2M9"), true, 0).unwrap();
        map.advance(TIC);
        assert_eq!((map.frames[7].0, map.frames[8].0), (None, Some(0)));
        map.restart(false);
        for _ in 0..23 {
            map.advance(TIC);
        }
        assert_eq!((map.frames[7].0, map.frames[8].0), (Some(2), Some(0)));
    }

    #[test]
    fn always_animations_cycle_their_frames() {
        let mut map =
            IntermissionMap::new("E1M1", Some("E1M2"), false, 0).unwrap();
        for _ in 0..11 {
            map.advance(TIC);
        }
        assert!(map.frames.iter().all(|(frame, _)| frame.is_some()));
        for _ in 0..33 {
            map.advance(TIC);
        }
        assert!(
            map.frames
                .iter()
                .all(|(frame, _)| frame.is_some_and(|frame| frame < 3))
        );
    }
}
