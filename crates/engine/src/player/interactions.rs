//! Player contacts with pickups and crossed linedefs.

use redlink_definitions::SoundEffect;
use redlink_definitions::actors::Id24Flag;
use std::ops::ControlFlow;

use redlink_definitions::{GameDefinitions, GameMessage, ItemPickup};

use super::{PlayerBody, PlayerCommand, offset_between};
use crate::level::line_trace::body_crossings;
use crate::level::{
    ActorId, LineCrossing, MapPoint, PLAYER_HEIGHT, PLAYER_RADIUS,
    RuntimeLevel, RuntimeThing, RuntimeThingId, SkillLevel,
};
use crate::specials::{KeyColor, KeyItem};
use crate::things::{DoomPickupKind, Gift, TouchedItem};

/// How far from the body's centre an item is touched, along either axis: the
/// radii of the player and of an item. Source: `PIT_CheckThing`.
const ITEM_REACH: f64 = PLAYER_RADIUS + 20.0;
/// How far below the feet an item is still touched. Source: `8*FRACUNIT` in
/// `P_TouchSpecialThing`.
const ITEM_REACH_BELOW: f64 = 8.0;

impl PlayerBody {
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
        if std::mem::take(&mut self.grunts) {
            level.emit_player_sound(SoundEffect::Grunt);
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
            body.touch_things_at(level, body.position);
            messages.extend(body.collect_touching_items(level));
            messages.extend(body.collect_at_blocked_moves(level));
            let to = body.position;
            for crossing in body_crossings(level, from, to, PLAYER_RADIUS) {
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
            self.touch_things_at(level, position);
            messages.extend(self.collect_items_at(level, position));
        }
        messages
    }

    /// Kills the touchy things the living body touches at `position`.
    fn touch_things_at(&self, level: &mut RuntimeLevel, position: MapPoint) {
        if self.is_alive() {
            level.touch_by_player(position, self.sight_body());
        }
    }

    fn collect_items_at(
        &mut self,
        level: &mut RuntimeLevel,
        position: MapPoint,
    ) -> Vec<GameMessage> {
        if self.inventory.no_clipping {
            return Vec::new();
        }
        self.collect_items(level, Collector { position, feet_z: self.feet_z })
    }

    /// Collects for a live player what the voodoo dolls that moved this tic
    /// touch. Source: `P_TouchSpecialThing`, which gives a doll's items to
    /// its player.
    pub(crate) fn collect_through_dolls(
        &mut self,
        level: &mut RuntimeLevel,
    ) -> Vec<GameMessage> {
        if !self.is_alive() {
            return Vec::new();
        }
        let dolls: Vec<_> = level
            .actors()
            .filter(|actor| {
                actor.is_voodoo_doll()
                    && actor.is_alive()
                    && actor.previous_pose.0 != actor.position()
            })
            .map(|doll| Collector {
                position: doll.position(),
                feet_z: doll.feet_z(),
            })
            .collect();
        let mut messages = Vec::new();
        for doll in dolls {
            messages.extend(self.collect_items(level, doll));
        }
        messages
    }

    fn collect_items(
        &mut self,
        level: &mut RuntimeLevel,
        by: Collector,
    ) -> Vec<GameMessage> {
        let mut messages = self.collect_keys(level, by);
        messages.extend(self.collect_pickups(level, by));
        messages
    }

    fn collect_keys(
        &mut self,
        level: &mut RuntimeLevel,
        by: Collector,
    ) -> Vec<GameMessage> {
        let touched: Vec<_> = level
            .keys
            .iter()
            .filter_map(|&key| {
                let (at, z, actor) = if level.thing_is_loose(key.id) {
                    let actor = level.loose_actor_near(
                        key.id,
                        by.position,
                        ITEM_REACH,
                    )?;
                    (actor.position(), actor.feet_z(), Some(actor.id()))
                } else {
                    let sector = level.sector(key.sector)?;
                    (key.position, sector.floor_height, None)
                };
                (by.touches(at, z) && level.thing_spawned(key.id))
                    .then_some((key, actor))
            })
            .collect();
        let mut messages = Vec::new();
        for (key, actor) in touched {
            let Some(message) = key_message(key.color, key.item) else {
                continue;
            };
            let thing = level
                .thing(key.id)
                .and_then(|it| level.definitions().static_thing(it.type_id));
            let fields = thing.map(|it| it.pickup).unwrap_or_default();
            let stays = thing.is_some_and(|it| {
                it.flags.id24.has(Id24Flag::StaysInSinglePlayer)
            });
            if stays && self.keys.has(key.color, key.item) {
                continue;
            }
            if !stays {
                level.keys.retain(|other| other.id != key.id);
                if let Some(actor) = actor {
                    level.remove_actor(actor);
                }
                level.mark_thing_collected(key.id);
            }
            self.keys.give(key.color, key.item);
            messages.extend(self.show_pickup(
                level,
                &fields,
                SoundEffect::ItemPickup,
                Some(message),
            ));
        }
        messages
    }

    fn collect_pickups(
        &mut self,
        level: &mut RuntimeLevel,
        by: Collector,
    ) -> Vec<GameMessage> {
        let mut touched = by.touched_things(level);
        touched.extend(by.touched_item_actors(level));
        let mut messages = Vec::new();
        let game: &'static GameDefinitions = level.definitions();
        for (source, item) in touched {
            if item.stays && item.gifts(game).any(|gift| self.owns(gift)) {
                continue;
            }
            let dropped = matches!(source, PickupSource::Actor(id) if level
                .actor(id)
                .is_some_and(|actor| actor.is_dropped()));
            let message = item.by_sprite.and_then(|item| {
                pickup_message(item, self.inventory.health() < 25)
            });
            let mut sound = None;
            for gift in item.gifts(game) {
                if self.take(gift, level.skill(), dropped) {
                    sound = sound.or(Some(pickup_sound(gift)));
                }
            }
            let Some(sound) = sound else { continue };
            match source {
                _ if item.stays => {}
                PickupSource::Thing(id) => _ = level.mark_thing_collected(id),
                PickupSource::Actor(id) => level.collect_item_actor(id),
            }
            messages.extend(self.show_pickup(
                level,
                &item.fields,
                sound,
                message,
            ));
        }
        messages
    }

    /// Whether the player has what an item gives for good. One that stays
    /// where it is gives it only once, as in Helion.
    fn owns(&self, gift: Gift) -> bool {
        match gift {
            Gift::Item(DoomPickupKind::Weapon(weapon)) => {
                self.inventory.owns_weapon(weapon)
            }
            Gift::Key(color, item) => self.keys.has(color, item),
            _ => false,
        }
    }

    /// Gives `gift` to the player, unless there is no need for it.
    fn take(&mut self, gift: Gift, skill: SkillLevel, dropped: bool) -> bool {
        match gift {
            Gift::Item(item) => {
                self.inventory.apply_pickup(item, skill, dropped)
            }
            Gift::Key(color, item) => {
                self.keys.give(color, item);
                true
            }
            Gift::Ammo(kind, category) => {
                self.inventory.take_ammo(kind, category, skill, dropped)
            }
            Gift::Nothing => true,
        }
    }

    /// Tints the view gold and plays a sound for an item picked up: those of
    /// its fields, or else `sound` and `message`.
    fn show_pickup(
        &mut self,
        level: &mut RuntimeLevel,
        fields: &ItemPickup,
        sound: SoundEffect,
        message: Option<GameMessage>,
    ) -> Option<GameMessage> {
        let flash = i32::from(self.bonus_count).saturating_add(fields.flash);
        let most = i32::from(u8::MAX);
        self.bonus_count = u8::try_from(flash.clamp(0, most)).unwrap_or(0);
        let game: &'static GameDefinitions = level.definitions();
        level.emit_centered_sound(game.sound(fields.sound).unwrap_or(sound));
        let own = fields.message;
        own.filter(|name| game.common_string(name).is_some())
            .map(GameMessage::Named)
            .or(message)
    }
}

/// The sound of an item whose fields name none.
const fn pickup_sound(gift: Gift) -> SoundEffect {
    let Gift::Item(item) = gift else { return SoundEffect::ItemPickup };
    match item {
        DoomPickupKind::Weapon(_) => SoundEffect::WeaponPickup,
        DoomPickupKind::SoulSphere
        | DoomPickupKind::MegaSphere
        | DoomPickupKind::Invulnerability
        | DoomPickupKind::Berserk
        | DoomPickupKind::Invisibility
        | DoomPickupKind::RadiationSuit
        | DoomPickupKind::ComputerMap
        | DoomPickupKind::LightAmplification => SoundEffect::PowerPickup,
        _ => SoundEffect::ItemPickup,
    }
}

/// A body that touches items: the player's, or a voodoo doll's.
#[derive(Clone, Copy)]
struct Collector {
    position: MapPoint,
    feet_z: f64,
}

impl Collector {
    /// Whether the body touches an item lying at `item`, with its base at
    /// `item_z`: within reach of the feet and body, from any sector. Source:
    /// `P_TouchSpecialThing`.
    fn touches(self, item: MapPoint, item_z: f64) -> bool {
        let offset = offset_between(self.position, item);
        offset.x.abs() < ITEM_REACH
            && offset.y.abs() < ITEM_REACH
            && (-ITEM_REACH_BELOW..=PLAYER_HEIGHT)
                .contains(&(item_z - self.feet_z))
    }

    /// The map's pickups touched, not yet collected.
    fn touched_things(
        self,
        level: &RuntimeLevel,
    ) -> Vec<(PickupSource, TouchedItem)> {
        let (min, max) = self.position.box_around(PLAYER_RADIUS);
        let candidates = level.thing_candidates(min, max);
        let game = level.definitions();
        let touched = |thing: &RuntimeThing| {
            if level.thing_collected(thing.id) {
                return None;
            }
            let definition = game.static_thing(thing.type_id)?;
            if !definition.flags.special {
                return None;
            }
            let sprite = game.state(definition.states.spawn)?.sprite;
            let sprite = GameDefinitions::original_sprite(sprite);
            let pickup = TouchedItem::new(definition, sprite)?;
            let sector = level.sector(thing.sector)?;
            let bottom = definition.feet_z(
                sector.floor_height,
                sector.ceiling_height,
                thing.height,
            );
            self.touches(thing.position, bottom)
                .then_some((PickupSource::Thing(thing.id), pickup))
        };
        candidates.into_iter().filter_map(touched).collect()
    }

    /// The items touched that are actors, in actor order: those killed
    /// monsters dropped and the loose ones of the map.
    fn touched_item_actors(
        self,
        level: &RuntimeLevel,
    ) -> Vec<(PickupSource, TouchedItem)> {
        let mut touched: Vec<_> = level
            .actors_near(self.position, ITEM_REACH)
            .filter(|actor| self.touches(actor.position(), actor.feet_z()))
            .filter_map(|actor| {
                Some((actor.id(), actor.pickup(level.definitions())?))
            })
            .collect();
        touched.sort_by_key(|&(id, _)| id);
        touched
            .into_iter()
            .map(|(id, pickup)| (PickupSource::Actor(id), pickup))
            .collect()
    }
}

/// What lies there to pick up: a map thing, or an actor.
#[derive(Clone, Copy)]
enum PickupSource {
    Thing(RuntimeThingId),
    Actor(ActorId),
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
        // ID24's own and those of patches say it in their fields.
        Pickup::Weapon(
            Weapon::Fist
            | Weapon::Pistol
            | Weapon::Incinerator
            | Weapon::CalamityBlade
            | Weapon::Added(_),
        ) => return None,
        Pickup::Weapon(Weapon::Shotgun) => GameMessage::Shotgun,
        Pickup::Weapon(Weapon::Chaingun) => GameMessage::Chaingun,
        Pickup::Weapon(Weapon::RocketLauncher) => GameMessage::RocketLauncher,
        Pickup::Weapon(Weapon::PlasmaRifle) => GameMessage::PlasmaGun,
        Pickup::Weapon(Weapon::Bfg9000) => GameMessage::Bfg9000,
        Pickup::Weapon(Weapon::Chainsaw) => GameMessage::Chainsaw,
        Pickup::Weapon(Weapon::SuperShotgun) => GameMessage::SuperShotgun,
    })
}
