//! Classic damage to actors: pain, waking up and death.

use super::brain::is_class;
use crate::level::{
    ActorId, ActorState, ActorTarget, RuntimeActor, RuntimeActorSpawn,
    RuntimeLevel, SightBody,
};
use redlink_definitions::actors::{
    ActorClass, Mbf21Flag, StateLabel, WeaponFlag, WeaponFlags,
};

/// `Chase` calls a damaged actor keeps its new target. Source:
/// `BASETHRESHOLD`.
pub(super) const BASE_THRESHOLD: u8 = 100;

/// Who damaged an actor, and what hit it.
#[derive(Clone, Copy, Debug)]
pub(super) struct DamageSource {
    /// The player or monster to retarget to, if any. Source: `source`.
    pub(super) attacker: Option<ActorTarget>,
    /// The attacker itself or its missile, which thrust pushes away from.
    pub(super) inflictor: SightBody,
    /// Whether the damage pushes the victim.
    pub(super) thrusts: bool,
}

impl DamageSource {
    /// Whether the damage pushes the victim while the player holds a weapon
    /// with the flags `player`.
    ///
    /// QUIRK: the original looks at the weapon the player holds now, not the
    /// one that dealt the damage. A rocket pushes nobody if the player has
    /// changed to the chainsaw before it hits. Source: `P_DamageMobj`.
    pub(super) fn pushes(self, player: WeaponFlags) -> bool {
        let held_back = self.attacker == Some(ActorTarget::Player)
            && player.has(WeaponFlag::NoThrust);
        self.thrusts && !held_back
    }
}

impl RuntimeLevel {
    /// Monsters killed and monsters counted for the intermission, as classic
    /// `killcount` and `totalkills`, without friends.
    /// See the [example](crate::LevelOptions).
    #[must_use]
    pub fn kill_totals(&self) -> (u32, u32) {
        let total = self
            .actors()
            .filter(|actor| {
                let flags = actor.flags();
                actor.map_thing.is_some() && flags.count_kill && !flags.friend
            })
            .count();
        (self.kills(), u32::try_from(total).unwrap_or(u32::MAX))
    }

    /// Classic `P_DamageMobj` against an actor by the player's attack: takes
    /// `amount` from a living shootable actor's health and returns the health
    /// lost. With `attacker`, the player's body, the damage thrusts the actor
    /// away and may make it target the player.
    /// See the [example](crate::RuntimeActor).
    pub fn damage_actor(
        &mut self,
        id: ActorId,
        amount: u16,
        attacker: Option<SightBody>,
    ) -> Option<u16> {
        let source = attacker.map(|inflictor| DamageSource {
            attacker: Some(ActorTarget::Player),
            inflictor,
            thrusts: true,
        });
        self.damage_by(id, amount, source, attacker)
    }

    /// Kills actor `id` if it walks on a floor that kills monsters, and
    /// returns whether it is still in the level. Source: MBF21's sector type
    /// 8192.
    pub(super) fn survives_floor(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        const DAMAGE: u16 = 10_000;
        let Some(actor) = self.actor(id) else { return false };
        let flags = actor.flags();
        let dies = actor.grounded
            && flags.shootable
            && !flags.float
            && !actor.is_voodoo_doll()
            && self
                .sector_at(actor.position())
                .is_some_and(|sector| sector.special.kills_monsters);
        if !dies {
            return true;
        }
        self.damage_by(id, DAMAGE, None, player);
        self.actor(id).is_some()
    }

    /// Classic `P_DamageMobj`: takes `amount` from a living shootable
    /// actor's health and returns the health lost. The damage thrusts the
    /// actor away from the source's inflictor. A survivor may enter its
    /// `Pain` state by its pain chance. Unless its threshold is still
    /// running, it then targets the source's attacker for the next 100
    /// `Chase` calls and, if still in its first `Spawn` state, wakes up.
    /// A hit on a voodoo doll goes to the player instead. `player` is the live
    /// player's body.
    pub(super) fn damage_by(
        &mut self,
        id: ActorId,
        amount: u16,
        source: Option<DamageSource>,
        player: Option<SightBody>,
    ) -> Option<u16> {
        if !self.actor(id)?.is_shootable() {
            return Some(0);
        }
        if self.actor(id)?.is_voodoo_doll() {
            self.hit_voodoo_doll(id, amount, source, player);
            return Some(amount);
        }
        if let Some(actor) = self.actor_mut(id)
            && actor.skull_fly
        {
            actor.momentum = [0.0; 3];
        }
        let weapon = self.player_weapon();
        if let Some(source) = source.filter(|it| it.pushes(weapon)) {
            self.thrust_actor(id, amount, source.inflictor);
        }
        let actor = self.actor_mut(id)?;
        let previous = actor.health;
        let lost = u16::try_from(previous).unwrap_or(u16::MAX).min(amount);
        actor.health -= i32::from(lost);
        if actor.health == 0 {
            let overkill = actor.state.is_some_and(|state| {
                i32::from(amount) - previous > state.definition().health
            });
            self.kill_actor(id, overkill, player);
            return Some(lost);
        }
        let pain_chance =
            actor.state.map_or(0, |state| state.definition().pain_chance);
        let charging = actor.skull_fly;
        if i32::from(self.random_mut().byte()) < pain_chance && !charging {
            if let Some(actor) = self.actor_mut(id) {
                actor.just_hit = true;
            }
            self.enter_label(id, StateLabel::Pain, player);
        }
        let attacker = source
            .and_then(|source| source.attacker)
            .filter(|&attacker| attacker != ActorTarget::Actor(id))
            .filter(|&attacker| !self.is_ignored(attacker))
            .filter(|&attacker| !self.are_friends(id, attacker))
            .filter(|&attacker| !self.fight_side_by_side(id, attacker))
            .filter(|&attacker| {
                self.profile().monsters_infight()
                    || self.are_enemies(id, attacker)
            });
        let actor = self.actor_mut(id)?;
        actor.reaction_time = 0;
        if let Some(attacker) = attacker
            && (actor.threshold == 0
                || actor.flags.mbf21.has(Mbf21Flag::NoThreshold))
        {
            self.remember_enemy(id, attacker, player);
            let actor = self.actor_mut(id)?;
            actor.target = Some(attacker);
            actor.threshold = BASE_THRESHOLD;
            let idle = actor
                .state
                .is_some_and(|state| state.is_entry(StateLabel::Spawn));
            if idle {
                self.enter_label(id, StateLabel::See, player);
            }
        }
        Some(lost)
    }

    /// What missile or charging lost soul `id` deals to the body it hits: 1
    /// to 8 times its damage.
    pub(super) fn impact_damage(&mut self, id: ActorId) -> u16 {
        let multiplier = self
            .actor(id)
            .and_then(|actor| actor.state)
            .map_or(0, |state| state.definition().damage);
        let damage = i32::from(self.random_mut().one_to_eight())
            .saturating_mul(multiplier);
        u16::try_from(damage.max(0)).unwrap_or(u16::MAX)
    }

    /// Whether `attacker` is one that nobody turns on, such as an arch-vile.
    /// Source: `source->type != MT_VILE` in `P_DamageMobj`.
    fn is_ignored(&self, attacker: ActorTarget) -> bool {
        matches!(attacker, ActorTarget::Actor(id)
        if self.actor(id).is_some_and(|actor| {
            actor.flags().mbf21.has(Mbf21Flag::DamageIgnored)
        }))
    }

    /// Whether actor `id` and `attacker` are in one infighting group.
    fn fight_side_by_side(&self, id: ActorId, attacker: ActorTarget) -> bool {
        let ActorTarget::Actor(attacker) = attacker else { return false };
        let groups = |id| self.actor(id).map(RuntimeActor::groups);
        groups(id)
            .zip(groups(attacker))
            .is_some_and(|(own, others)| own.fights_beside(others))
    }

    /// Classic `P_KillMobj`: a counted monster's death adds to the player's
    /// kills, as every death does in single player, even of a monster
    /// spawned in play, so kills may pass the map's total. The actor shrinks to a
    /// quarter of its height and enters its `XDeath` state on an `overkill` hit, or else its
    /// `Death` state, shortened by up to 3 tics, and leaves its drop item.
    /// It no longer floats or resists gravity, except a lost soul.
    /// An actor without a state to die in vanishes, and one without any states
    /// stops blocking at once.
    pub(super) fn kill_actor(
        &mut self,
        id: ActorId,
        overkill: bool,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor_mut(id) else { return };
        actor.height /= 4.0;
        actor.skull_fly = false;
        actor.flags.shootable = false;
        actor.flags.float = false;
        actor.flags.dropoff = true;
        if !is_class(actor, ActorClass::LostSoul) {
            actor.flags.no_gravity = false;
        }
        let counted = actor.flags.count_kill && !actor.flags.friend;
        let Some(state) = actor.state else {
            actor.flags.solid = false;
            return;
        };
        if counted {
            self.count_kill();
        }
        let label = if overkill && state.has(StateLabel::XDeath) {
            StateLabel::XDeath
        } else {
            StateLabel::Death
        };
        self.enter_label(id, label, player);
        let shorten = self.random_mut().byte() & 3;
        if let Some(state) =
            self.actor_mut(id).and_then(|actor| actor.state.as_mut())
        {
            state.shorten_tics(shorten);
        }
        if let Some(item) = state.definition().drop_item {
            self.spawn_drop_item(id, item);
        }
        if !state.has(label) {
            self.remove_actor(id);
        }
    }

    /// Leaves the thing numbered `item` on the floor beneath the killed actor
    /// `id`, marked as dropped. Source: `P_KillMobj`.
    fn spawn_drop_item(&mut self, id: ActorId, item: u16) {
        let game = self.definitions();
        let Some(definition) = game.thing(item) else { return };
        let Some(state) =
            ActorState::enter(game, definition.class, StateLabel::Spawn)
        else {
            return;
        };
        let state = state.with_fast_monsters(self.fast_monsters());
        let Some(position) = self.actor(id).map(|actor| actor.position())
        else {
            return;
        };
        let Some(floor_height) =
            self.sector_at(position).map(|sector| sector.floor_height)
        else {
            return;
        };
        let spawn = RuntimeActorSpawn::of(
            definition,
            position,
            floor_height,
            definition.flags.solid,
        );
        let Ok(drop) = self.add_actor(spawn, true, definition.editor_number, 0)
        else {
            return;
        };
        if let Some(actor) = self.actor_mut(drop) {
            actor.begin(state);
            actor.dropped = true;
        }
    }
}

#[cfg(test)]
mod tests;
