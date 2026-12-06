//! Player contacts with pickups and crossed linedefs.

use std::ops::ControlFlow;

use super::{
    PLAYER_HEIGHT, PLAYER_RADIUS, PlayerBody, PlayerCommand, offset_between,
};
use crate::level::line_trace::crossings;
use crate::level::{LineCrossing, MapPoint, RuntimeLevel};
use crate::specials::{KeyColor, KeyItem};
use crate::things::{
    DoomThingKind, DoomThingSpawnHeight, doom_pickup_kind,
    doom_thing_appearance,
};

impl PlayerBody {
    /// Collects items at the starting position and after each accepted
    /// horizontal substep, before reporting that substep’s special crossings.
    /// The callback can change the level or body before the next substep.
    /// Return `Break` if an effect invalidates the remaining movement.
    pub fn update_with_crossings(
        &mut self,
        level: &mut RuntimeLevel,
        command: PlayerCommand,
        elapsed_seconds: f64,
        mut on_crossing: impl FnMut(
            &mut RuntimeLevel,
            &mut Self,
            LineCrossing,
        ) -> ControlFlow<()>,
    ) {
        self.collect_touching_items(level);
        self.update_observed(
            level,
            command,
            elapsed_seconds,
            &mut |level, body, from| {
                body.collect_touching_items(level);
                for crossing in crossings(level, from, body.position) {
                    // Earlier callbacks can have consumed a line.
                    if level
                        .line(crossing.line)
                        .is_some_and(|line| line.special.is_special())
                    {
                        on_crossing(level, body, crossing)?;
                    }
                }
                ControlFlow::Continue(())
            },
        );
    }

    fn collect_touching_items(&mut self, level: &mut RuntimeLevel) {
        self.collect_keys(level);
        self.collect_pickups(level);
    }

    pub(crate) fn collect_keys(&mut self, level: &mut RuntimeLevel) {
        const REACH: f64 = PLAYER_RADIUS + 20.0;
        if level.keys.is_empty()
            || !level.keys.iter().any(|key| {
                let offset = offset_between(self.position, key.position);
                offset.x.abs() < REACH && offset.y.abs() < REACH
            })
        {
            return;
        }
        let Ok(current) = level.point_sector(self.position) else { return };
        let Some(sector) = level.sector(current) else { return };
        if !(-8.0..=PLAYER_HEIGHT)
            .contains(&(sector.floor_height - self.feet_z))
        {
            return;
        }
        let mut collected = Vec::new();
        let spawned_keys: std::collections::BTreeSet<_> = level
            .keys
            .iter()
            .filter(|key| level.thing_spawned(key.id))
            .map(|key| key.id)
            .collect();
        level.keys.retain(|key| {
            if !spawned_keys.contains(&key.id) {
                return true;
            }
            let offset = offset_between(self.position, key.position);
            if key.sector != current
                || offset.x.abs() >= REACH
                || offset.y.abs() >= REACH
            {
                return true;
            }
            let [red, blue, yellow] = &mut self.keys;
            let [card, skull] = match key.color {
                KeyColor::Red => red,
                KeyColor::Blue => blue,
                KeyColor::Yellow => yellow,
            };
            match key.item {
                KeyItem::Card => *card = true,
                KeyItem::Skull => *skull = true,
                KeyItem::Either => return true,
            }
            collected.push(key.id);
            false
        });
        for id in collected {
            level.mark_thing_collected(id);
        }
    }

    fn collect_pickups(&mut self, level: &mut RuntimeLevel) {
        const REACH: f64 = PLAYER_RADIUS + 20.0;
        let candidates = level.thing_candidates(
            MapPoint {
                x: self.position.x - PLAYER_RADIUS,
                y: self.position.y - PLAYER_RADIUS,
            },
            MapPoint {
                x: self.position.x + PLAYER_RADIUS,
                y: self.position.y + PLAYER_RADIUS,
            },
        );
        let mut ready = Vec::new();
        for thing in candidates {
            if level.thing_collected(thing.id) {
                continue;
            }
            let Some(appearance) = doom_thing_appearance(thing.type_id)
                .filter(|appearance| appearance.kind == DoomThingKind::Pickup)
            else {
                continue;
            };
            let Some(pickup) = doom_pickup_kind(thing.type_id) else {
                continue;
            };
            let offset = offset_between(self.position, thing.position);
            if offset.x.abs() >= REACH || offset.y.abs() >= REACH {
                continue;
            }
            let Some(sector) = level.sector(thing.sector) else { continue };
            let bottom = match appearance.spawn_height {
                DoomThingSpawnHeight::Floor => {
                    sector.floor_height + thing.height
                }
                DoomThingSpawnHeight::Ceiling { object_height } => {
                    sector.ceiling_height
                        - f64::from(object_height)
                        - thing.height
                }
            };
            let bottom_from_feet = bottom - self.feet_z;
            // Doom checks the pickup base against the player's feet and body
            // height, allowing only eight units of reach below the feet.
            if bottom_from_feet > PLAYER_HEIGHT || bottom_from_feet < -8.0 {
                continue;
            }
            ready.push((thing.id, pickup));
        }
        for (id, pickup) in ready {
            if self.inventory.apply_pickup(pickup, level.skill()) {
                level.mark_thing_collected(id);
            }
        }
    }
}
