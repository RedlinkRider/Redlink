//! Doom's episode map behind the intermission: its animations, and where the
//! finished levels and the level entered sit. Source: `WI_initAnimatedBack`,
//! `WI_updateAnimatedBack`, `WI_drawShowNextLoc`.

use redlink_definitions::{
    EpisodeMap, IntermissionAnimationKind, episode_animation_lump,
    parse_episode_map,
};

/// The level the secret exit leads to, counted from 0.
const SECRET_LEVEL: u8 = 8;

/// An episode map's animation state.
#[derive(Debug)]
pub struct IntermissionMap {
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
    random: fastrand::Rng,
}

impl IntermissionMap {
    /// The map for leaving `finished` for `entering`, both `E#M#` names;
    /// `None` outside Doom's first three episodes.
    pub(crate) fn new(
        finished: &str,
        entering: Option<&str>,
        did_secret: bool,
        seed: u64,
    ) -> Option<Self> {
        let (episode, finished) = parse_episode_map(finished)?;
        let map = redlink_definitions::episode_map(episode)?;
        // A map of another episode is not on this one's picture.
        let entering = entering
            .and_then(parse_episode_map)
            .filter(|&(other, _)| other == episode)
            .map(|(_, map)| map - 1);
        let mut map = Self {
            episode,
            map,
            finished: finished - 1,
            entering,
            did_secret,
            frames: Vec::new(),
            tic: 0,
            counting_stats: true,
            random: fastrand::Rng::with_seed(seed),
        };
        map.restart(true);
        Some(map)
    }

    /// Starts the animations again, as each intermission stage does.
    pub(crate) fn restart(&mut self, counting_stats: bool) {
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

    /// Runs one tic and returns whether a frame changed.
    pub(crate) fn tic(&mut self) -> bool {
        self.tic += 1;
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
                // QUIRK: the secret level's tower stands still while the
                // stats count, as in `WI_updateAnimatedBack`.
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

    /// The picture and place of every animation that shows.
    /// See the [example](crate::Intermission).
    pub fn animation_pictures(
        &self,
    ) -> impl Iterator<Item = (String, [i16; 2])> + '_ {
        self.map.animations.iter().zip(&self.frames).enumerate().filter_map(
            |(index, (animation, &(frame, _)))| {
                let name = episode_animation_lump(self.episode, index, frame?);
                Some((name, animation.position))
            },
        )
    }

    /// The spots of the finished levels, the secret one once a secret exit was
    /// taken. See the [example](crate::Intermission).
    pub fn finished_spots(&self) -> impl Iterator<Item = [i16; 2]> + '_ {
        // After the secret level, the levels up to the one entered count.
        let last = if self.finished == SECRET_LEVEL {
            self.entering.map_or(0, |level| level.saturating_sub(1))
        } else {
            self.finished
        };
        (0..=last)
            .chain(self.did_secret.then_some(SECRET_LEVEL))
            .filter_map(|level| self.spot(level))
    }

    /// The spot of the level entered. See the [example](crate::Intermission).
    #[must_use]
    pub fn entered_spot(&self) -> Option<[i16; 2]> {
        self.spot(self.entering?)
    }

    fn spot(&self, level: u8) -> Option<[i16; 2]> {
        self.map.level_spots.get(usize::from(level)).copied()
    }
}

#[cfg(test)]
mod tests;
