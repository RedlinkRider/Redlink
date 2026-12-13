//! Player contacts with pickups and crossed linedefs.

use std::ops::ControlFlow;

use redlink_definitions::GameMessage;

use super::{
    PLAYER_HEIGHT, PLAYER_RADIUS, PlayerBody, PlayerCommand, offset_between,
};
use crate::level::line_trace::crossings;
use crate::level::{
    ActorId, LineCrossing, MapPoint, RuntimeLevel, RuntimeThingId,
};
use crate::specials::{KeyColor, KeyItem};
use crate::things::{
    DoomThingKind, DoomThingSpawnHeight, doom_pickup_kind,
    doom_thing_appearance,
};

/// Pickup flash added per item. Source: `BONUSADD`.
const BONUS_ADD: u8 = 6;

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
    ) -> Vec<GameMessage> {
        let mut messages = self.collect_touching_items(level);
        self.update_observed(
            level,
            command,
            elapsed_seconds,
            &mut |level, body, from| {
                messages.extend(body.collect_touching_items(level));
                messages.extend(body.collect_at_blocked_moves(level));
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
        messages.extend(self.collect_at_blocked_moves(level));
        messages.extend(self.collect_touching_items(level));
        messages
    }

    fn collect_touching_items(
        &mut self,
        level: &mut RuntimeLevel,
    ) -> Vec<GameMessage> {
        self.collect_items_at(level, self.position)
    }

    /// Collects what the body touched where a move was refused, as the
    /// original touches things before it tests the walls. Source:
    /// `PIT_CheckThing` in `P_CheckPosition`.
    fn collect_at_blocked_moves(
        &mut self,
        level: &mut RuntimeLevel,
    ) -> Vec<GameMessage> {
        let blocked = std::mem::take(&mut self.blocked_moves);
        let mut messages = Vec::new();
        for &position in blocked.iter() {
            messages.extend(self.collect_items_at(level, position));
        }
        messages
    }

    fn collect_items_at(
        &mut self,
        level: &mut RuntimeLevel,
        position: MapPoint,
    ) -> Vec<GameMessage> {
        if self.inventory.no_clipping {
            return Vec::new();
        }
        let mut messages = self.collect_keys(level, position);
        messages.extend(self.collect_pickups(level, position));
        messages
    }

    fn collect_keys(
        &mut self,
        level: &mut RuntimeLevel,
        position: MapPoint,
    ) -> Vec<GameMessage> {
        const REACH: f64 = PLAYER_RADIUS + 20.0;
        if level.keys.is_empty()
            || !level.keys.iter().any(|key| {
                let offset = offset_between(position, key.position);
                offset.x.abs() < REACH && offset.y.abs() < REACH
            })
        {
            return Vec::new();
        }
        // A key touches the player within reach of its feet and body, from
        // any sector. Source: `P_TouchSpecialThing`.
        let reachable: std::collections::BTreeSet<_> = level
            .keys
            .iter()
            .filter(|key| {
                level.sector(key.sector).is_some_and(|sector| {
                    (-8.0..=PLAYER_HEIGHT)
                        .contains(&(sector.floor_height - self.feet_z))
                })
            })
            .map(|key| key.id)
            .collect();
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
            let offset = offset_between(position, key.position);
            if !reachable.contains(&key.id)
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
            collected.push((key.id, key_message(key.color, key.item)));
            false
        });
        let mut messages = Vec::new();
        for (id, key_message) in collected {
            level.mark_thing_collected(id);
            self.bonus_count = self.bonus_count.saturating_add(BONUS_ADD);
            if let Some(message) = key_message {
                messages.push(message);
            }
        }
        messages
    }

    fn collect_pickups(
        &mut self,
        level: &mut RuntimeLevel,
        position: MapPoint,
    ) -> Vec<GameMessage> {
        const REACH: f64 = PLAYER_RADIUS + 20.0;
        let candidates = level.thing_candidates(
            MapPoint {
                x: position.x - PLAYER_RADIUS,
                y: position.y - PLAYER_RADIUS,
            },
            MapPoint {
                x: position.x + PLAYER_RADIUS,
                y: position.y + PLAYER_RADIUS,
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
            let offset = offset_between(position, thing.position);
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
            ready.push((PickupSource::Thing(thing.id), pickup));
        }
        let things = ready.len();
        for actor in level
            .actors_near(position, REACH)
            .filter(|actor| actor.is_dropped())
        {
            let Some(pickup) = actor.type_id().and_then(doom_pickup_kind)
            else {
                continue;
            };
            let offset = offset_between(position, actor.position());
            let bottom_from_feet = actor.feet_z() - self.feet_z;
            if offset.x.abs() < REACH
                && offset.y.abs() < REACH
                && (-8.0..=PLAYER_HEIGHT).contains(&bottom_from_feet)
            {
                ready.push((PickupSource::Dropped(actor.id()), pickup));
            }
        }
        if let Some(dropped) = ready.get_mut(things..) {
            dropped.sort_by_key(|(source, _)| match source {
                PickupSource::Dropped(id) => Some(*id),
                PickupSource::Thing(_) => None,
            });
        }
        let mut messages = Vec::new();
        for (source, pickup) in ready {
            let badly_injured = self.inventory.health() < 25;
            let dropped = matches!(source, PickupSource::Dropped(_));
            if !self.inventory.apply_pickup(pickup, level.skill(), dropped) {
                continue;
            }
            match source {
                PickupSource::Thing(id) => _ = level.mark_thing_collected(id),
                PickupSource::Dropped(id) => level.collect_dropped_item(id),
            }
            self.bonus_count = self.bonus_count.saturating_add(BONUS_ADD);
            messages.extend(pickup_message(pickup, badly_injured));
        }
        messages
    }
}

/// Where a pickup lies: a map thing, or an item a killed monster dropped.
#[derive(Clone, Copy)]
enum PickupSource {
    Thing(RuntimeThingId),
    Dropped(ActorId),
}

fn key_message(color: KeyColor, item: KeyItem) -> Option<GameMessage> {
    match (color, item) {
        (KeyColor::Blue, KeyItem::Card) => Some(GameMessage::BlueCard),
        (KeyColor::Yellow, KeyItem::Card) => Some(GameMessage::YellowCard),
        (KeyColor::Red, KeyItem::Card) => Some(GameMessage::RedCard),
        (KeyColor::Blue, KeyItem::Skull) => Some(GameMessage::BlueSkull),
        (KeyColor::Yellow, KeyItem::Skull) => Some(GameMessage::YellowSkull),
        (KeyColor::Red, KeyItem::Skull) => Some(GameMessage::RedSkull),
        (_, KeyItem::Either) => None,
    }
}

/// The message for `pickup`; none for weapons that are never picked up.
fn pickup_message(
    pickup: crate::DoomPickupKind,
    badly_injured: bool,
) -> Option<GameMessage> {
    use crate::DoomPickupKind as Pickup;
    use crate::WeaponType as Weapon;
    Some(match pickup {
        Pickup::HealthBonus => GameMessage::HealthBonus,
        Pickup::ArmorBonus => GameMessage::ArmorBonus,
        Pickup::Stimpack => GameMessage::Stimpack,
        Pickup::Medikit if badly_injured => GameMessage::NeededMedikit,
        Pickup::Medikit => GameMessage::Medikit,
        Pickup::SoulSphere => GameMessage::SoulSphere,
        Pickup::GreenArmor => GameMessage::GreenArmor,
        Pickup::BlueArmor => GameMessage::BlueArmor,
        Pickup::BulletClip => GameMessage::Clip,
        Pickup::BulletBox => GameMessage::BulletBox,
        Pickup::Shells => GameMessage::Shells,
        Pickup::ShellBox => GameMessage::ShellBox,
        Pickup::Rocket => GameMessage::Rocket,
        Pickup::RocketBox => GameMessage::RocketBox,
        Pickup::EnergyCell => GameMessage::EnergyCell,
        Pickup::EnergyCellPack => GameMessage::EnergyCellPack,
        Pickup::Backpack => GameMessage::Backpack,
        Pickup::Invulnerability => GameMessage::Invulnerability,
        Pickup::Berserk => GameMessage::Berserk,
        Pickup::Invisibility => GameMessage::Invisibility,
        Pickup::RadiationSuit => GameMessage::RadiationSuit,
        Pickup::ComputerMap => GameMessage::ComputerMap,
        Pickup::LightAmplification => GameMessage::LightAmplification,
        Pickup::MegaSphere => GameMessage::MegaSphere,
        Pickup::Weapon(Weapon::Fist | Weapon::Pistol) => return None,
        Pickup::Weapon(Weapon::Shotgun) => GameMessage::Shotgun,
        Pickup::Weapon(Weapon::Chaingun) => GameMessage::Chaingun,
        Pickup::Weapon(Weapon::RocketLauncher) => GameMessage::RocketLauncher,
        Pickup::Weapon(Weapon::PlasmaRifle) => GameMessage::PlasmaGun,
        Pickup::Weapon(Weapon::Bfg9000) => GameMessage::Bfg9000,
        Pickup::Weapon(Weapon::Chainsaw) => GameMessage::Chainsaw,
        Pickup::Weapon(Weapon::SuperShotgun) => GameMessage::SuperShotgun,
    })
}
