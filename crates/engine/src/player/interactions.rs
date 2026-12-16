//! Player contacts with pickups and crossed linedefs.

use std::ops::ControlFlow;

use redlink_definitions::GameMessage;

use super::{
    PLAYER_HEIGHT, PLAYER_RADIUS, PlayerBody, PlayerCommand, offset_between,
};
use crate::level::line_trace::crossings;
use crate::level::{
    ActorId, LineCrossing, MapPoint, RuntimeLevel, RuntimeThing, RuntimeThingId,
};
use crate::specials::{KeyColor, KeyItem};
use crate::things::{
    DoomPickupKind, DoomThingKind, DoomThingSpawnHeight, doom_pickup_kind,
    doom_thing_appearance,
};

/// Pickup flash added per item. Source: `BONUSADD`.
const BONUS_ADD: u8 = 6;
/// How far from the body's centre an item is touched, along either axis: the
/// radii of the player and of an item. Source: `PIT_CheckThing`.
const ITEM_REACH: f64 = PLAYER_RADIUS + 20.0;
/// How far below the feet an item is still touched. Source: `8*FRACUNIT` in
/// `P_TouchSpecialThing`.
const ITEM_REACH_BELOW: f64 = 8.0;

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
        if elapsed_seconds.is_finite()
            && let Some(command) = self.frame_input(command)
        {
            for _ in 0..self.due_tics(elapsed_seconds) {
                let flow = self.tic_with_crossings(
                    level,
                    command,
                    &mut messages,
                    &mut on_crossing,
                );
                if flow.is_break() {
                    break;
                }
            }
        }
        messages.extend(self.collect_at_blocked_moves(level));
        messages.extend(self.collect_touching_items(level));
        messages
    }

    /// One tic of a world: collects items where the body stands, moves it
    /// with `command` if there is one, then collects where it was blocked
    /// and where it ends.
    pub(crate) fn tic_with_items(
        &mut self,
        level: &mut RuntimeLevel,
        command: Option<PlayerCommand>,
        mut on_crossing: impl FnMut(
            &mut RuntimeLevel,
            &mut Self,
            LineCrossing,
        ) -> ControlFlow<()>,
    ) -> Vec<GameMessage> {
        let mut messages = self.collect_touching_items(level);
        if let Some(command) = command {
            let _ = self.tic_with_crossings(
                level,
                command,
                &mut messages,
                &mut on_crossing,
            );
        }
        messages.extend(self.collect_at_blocked_moves(level));
        messages.extend(self.collect_touching_items(level));
        messages
    }

    /// One tic of movement with `command`, as `frame_input` returned it:
    /// collects items after each accepted substep into `messages`, then
    /// reports that substep's special crossings. `Break` stops the tic.
    fn tic_with_crossings(
        &mut self,
        level: &mut RuntimeLevel,
        command: PlayerCommand,
        messages: &mut Vec<GameMessage>,
        on_crossing: &mut impl FnMut(
            &mut RuntimeLevel,
            &mut Self,
            LineCrossing,
        ) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.tic_move(level, command, &mut |level, body, from| {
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
        })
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

    /// Whether the body at `position` touches an item lying at `item`, with
    /// its base at `item_z`: within reach of the feet and body, from any
    /// sector. Source: `P_TouchSpecialThing`.
    fn touches_item(
        &self,
        position: MapPoint,
        item: MapPoint,
        item_z: f64,
    ) -> bool {
        let offset = offset_between(position, item);
        offset.x.abs() < ITEM_REACH
            && offset.y.abs() < ITEM_REACH
            && (-ITEM_REACH_BELOW..=PLAYER_HEIGHT)
                .contains(&(item_z - self.feet_z))
    }

    fn collect_keys(
        &mut self,
        level: &mut RuntimeLevel,
        position: MapPoint,
    ) -> Vec<GameMessage> {
        let touched: Vec<_> = level
            .keys
            .iter()
            .filter(|key| {
                level.sector(key.sector).is_some_and(|sector| {
                    self.touches_item(
                        position,
                        key.position,
                        sector.floor_height,
                    )
                }) && level.thing_spawned(key.id)
            })
            .copied()
            .collect();
        let mut messages = Vec::new();
        for key in touched {
            let Some(message) = key_message(key.color, key.item) else {
                continue;
            };
            level.keys.retain(|other| other.id != key.id);
            level.mark_thing_collected(key.id);
            self.keys.give(key.color, key.item);
            self.flash_for_pickup();
            messages.push(message);
        }
        messages
    }

    fn collect_pickups(
        &mut self,
        level: &mut RuntimeLevel,
        position: MapPoint,
    ) -> Vec<GameMessage> {
        let mut touched = self.touched_things(level, position);
        touched.extend(self.touched_dropped_items(level, position));
        let mut messages = Vec::new();
        for (source, pickup) in touched {
            let badly_injured = self.inventory.health() < 25;
            let dropped = matches!(source, PickupSource::Dropped(_));
            if !self.inventory.apply_pickup(pickup, level.skill(), dropped) {
                continue;
            }
            match source {
                PickupSource::Thing(id) => _ = level.mark_thing_collected(id),
                PickupSource::Dropped(id) => level.collect_dropped_item(id),
            }
            self.flash_for_pickup();
            messages.extend(pickup_message(pickup, badly_injured));
        }
        messages
    }

    /// The map's pickups the body touches at `position`, not yet collected.
    fn touched_things(
        &self,
        level: &RuntimeLevel,
        position: MapPoint,
    ) -> Vec<(PickupSource, DoomPickupKind)> {
        let (min, max) = position.box_around(PLAYER_RADIUS);
        let candidates = level.thing_candidates(min, max);
        let touched = |thing: &RuntimeThing| {
            if level.thing_collected(thing.id) {
                return None;
            }
            let appearance =
                doom_thing_appearance(thing.type_id).filter(|appearance| {
                    appearance.kind == DoomThingKind::Pickup
                })?;
            let pickup = doom_pickup_kind(thing.type_id)?;
            let sector = level.sector(thing.sector)?;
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
            self.touches_item(position, thing.position, bottom)
                .then_some((PickupSource::Thing(thing.id), pickup))
        };
        candidates.into_iter().filter_map(touched).collect()
    }

    /// The items killed monsters dropped that the body touches at `position`,
    /// in actor order.
    fn touched_dropped_items(
        &self,
        level: &RuntimeLevel,
        position: MapPoint,
    ) -> Vec<(PickupSource, DoomPickupKind)> {
        let mut touched: Vec<_> = level
            .actors_near(position, ITEM_REACH)
            .filter(|actor| {
                actor.is_dropped()
                    && self.touches_item(
                        position,
                        actor.position(),
                        actor.feet_z(),
                    )
            })
            .filter_map(|actor| {
                let pickup = actor.type_id().and_then(doom_pickup_kind)?;
                Some((actor.id(), pickup))
            })
            .collect();
        touched.sort_by_key(|&(id, _)| id);
        touched
            .into_iter()
            .map(|(id, pickup)| (PickupSource::Dropped(id), pickup))
            .collect()
    }

    /// Tints the view gold for an item picked up.
    fn flash_for_pickup(&mut self) {
        self.bonus_count = self.bonus_count.saturating_add(BONUS_ADD);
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
    pickup: DoomPickupKind,
    badly_injured: bool,
) -> Option<GameMessage> {
    use crate::WeaponType as Weapon;
    use DoomPickupKind as Pickup;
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
