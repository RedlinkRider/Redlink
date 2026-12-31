//! The animated pages between maps that a WAD defines. Source: the
//! `interlevel` lumps of ID24.

use std::collections::BTreeSet;

use redlink_definitions::{
    InterlevelCondition, InterlevelDefinition, InterlevelDuration,
    InterlevelFrame, LumpName,
};

/// What the conditions of a page ask about. They are answered once, when the
/// page is made.
#[derive(Clone, Copy, Debug)]
pub struct InterlevelFacts<'a> {
    /// The map left behind the tallies, and else the one entered; `None` if
    /// none follows.
    pub map: Option<LumpName>,
    /// Whether the page names the next map, instead of showing the tallies.
    pub entering: bool,
    /// Whether `map` is a secret one.
    pub secret_map: bool,
    /// Whether the player has been to a secret map.
    pub secret_visited: bool,
    /// The maps the player has finished.
    pub finished_maps: &'a BTreeSet<LumpName>,
}

impl InterlevelFacts<'_> {
    fn all_hold(&self, conditions: &[InterlevelCondition]) -> bool {
        conditions.iter().all(|it| self.holds(*it))
    }

    fn holds(&self, condition: InterlevelCondition) -> bool {
        use InterlevelCondition as Condition;

        let map = self.map.as_ref().and_then(|it| split_number(it.as_str()));
        match condition {
            Condition::MapAbove(number) => map.is_some_and(|it| it.1 > number),
            Condition::MapIs(number) => map.is_some_and(|it| it.1 == number),
            // Maps of other episodes have the same numbers.
            Condition::Visited(number) => map.is_some_and(|(episode, _)| {
                self.finished_maps.iter().any(|it| {
                    split_number(it.as_str()) == Some((episode, number))
                })
            }),
            Condition::NotSecret => !self.secret_map,
            Condition::SecretVisited => self.secret_visited,
            Condition::Tallies => !self.entering,
            Condition::Entering => self.entering,
        }
    }
}

/// The number at the end of a map's name, and what is before it.
fn split_number(map: &str) -> Option<(&str, i32)> {
    let start = map.trim_end_matches(|it: char| it.is_ascii_digit());
    Some((start, map.strip_prefix(start)?.parse().ok()?))
}

/// A page's animations as they run.
#[derive(Debug)]
pub struct InterlevelPage {
    animations: Vec<Animation>,
    random: fastrand::Rng,
}

#[derive(Debug)]
struct Animation {
    position: [i32; 2],
    frames: Vec<InterlevelFrame>,
    /// Which of them shows.
    frame: usize,
    /// How many tics it goes on to show; `None` for ever.
    tics: Option<u32>,
}

impl InterlevelPage {
    /// Starts the animations of a page whose conditions hold. Their random
    /// times come from `seed` alone. See the
    /// [example](crate::Intermission::set_interlevels).
    #[must_use]
    pub fn new(
        page: &InterlevelDefinition,
        facts: &InterlevelFacts<'_>,
        seed: u64,
    ) -> Self {
        let mut random = fastrand::Rng::with_seed(seed);
        let layers = page.layers.iter();
        let animations = layers
            .filter(|layer| facts.all_hold(&layer.conditions))
            .flat_map(|layer| &layer.animations)
            .filter(|it| facts.all_hold(&it.conditions))
            .filter_map(|it| {
                let first = it.frames.first()?;
                let mut tics = duration(first.duration, &mut random);
                if first.random_start {
                    tics = tics.map(|it| random.u32(1..=it.max(1)));
                }
                Some(Animation {
                    position: it.position,
                    frames: it.frames.clone(),
                    frame: 0,
                    tics,
                })
            })
            .collect();
        Self { animations, random }
    }

    /// Runs one tic and returns whether a frame changed.
    pub(crate) fn tic(&mut self) -> bool {
        let mut changed = false;
        for animation in &mut self.animations {
            let Some(tics) = &mut animation.tics else { continue };
            *tics = tics.saturating_sub(1);
            if *tics > 0 {
                continue;
            }
            animation.frame = (animation.frame + 1) % animation.frames.len();
            if let Some(frame) = animation.frames.get(animation.frame) {
                animation.tics = duration(frame.duration, &mut self.random);
            }
            changed = true;
        }
        changed
    }

    /// The pictures that show, from back to front, and their places on the
    /// page of 320 by 200. See the
    /// [example](crate::Intermission::set_interlevels).
    pub fn pictures(&self) -> impl Iterator<Item = (LumpName, [i32; 2])> + '_ {
        self.animations.iter().filter_map(|it| {
            Some((it.frames.get(it.frame)?.picture, it.position))
        })
    }
}

/// A duration in tics; `None` for ever.
fn duration(
    duration: InterlevelDuration,
    random: &mut fastrand::Rng,
) -> Option<u32> {
    match duration {
        InterlevelDuration::Endless => None,
        InterlevelDuration::Fixed(tics) => Some(tics),
        InterlevelDuration::Random { least, most } => {
            Some(random.u32(least..=most.max(least)))
        }
    }
}

#[cfg(test)]
mod tests;
