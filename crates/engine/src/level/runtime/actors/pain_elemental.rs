//! The pain elemental, which spits lost souls.

use super::super::{RuntimeLevel, SightBody, SkillLevel};
use super::{
    ActorId, ActorState, ActorTarget, RuntimeActorSpawn, whole_degrees,
};
use redlink_definitions::actors::{ActorClass, StateLabel};

/// Lost souls on the map beyond which no more are spat.
const MAX_LOST_SOULS: usize = 20;
/// Height above the spitter's feet where a lost soul appears.
const SPIT_HEIGHT: f64 = 8.0;

impl RuntimeLevel {
    /// `PainAttack`: faces the target and spits a lost soul at it.
    pub(super) fn pain_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if let Some((_, angle)) = self.face_target(id, player) {
            self.spit_lost_soul(id, angle, player);
        }
    }

    /// `PainDie`: falls and spits lost souls to the left, back and right.
    pub(super) fn pain_die(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.solid = false;
        let facing = f64::from(actor.angle_degrees);
        for turn in [90.0, 180.0, 270.0] {
            self.spit_lost_soul(id, facing + turn, player);
        }
    }

    /// Classic `A_PainShootSkull`: unless there are too many lost souls,
    /// spawns one just outside the spitter toward `angle` degrees and sends
    /// it charging at the spitter's target. A lost soul without room to
    /// stand dies at once.
    fn spit_lost_soul(
        &mut self,
        id: ActorId,
        angle: f64,
        player: Option<SightBody>,
    ) {
        let soul = ActorClass::LostSoul.definition();
        let Some(spitter) = self.actors.get(id) else { return };
        let Some(spitter_radius) =
            spitter.state.map(|state| state.definition().radius)
        else {
            return;
        };
        // QUIRK: no lost soul while the map holds more than the limit, as in
        // `A_PainShootSkull`.
        if self.profile().flags.lost_soul_limit
            && self.lost_soul_count() > MAX_LOST_SOULS
        {
            return;
        }
        let prestep = 4.0
            + 3.0
                * f64::from(u16::from(spitter_radius) + u16::from(soul.radius))
                / 2.0;
        let position = spitter.position.ahead(angle, prestep);
        let spawn = RuntimeActorSpawn::of(
            soul,
            position,
            spitter.feet_z + SPIT_HEIGHT,
            soul.flags.solid,
        );
        let target = spitter.target;
        let angle_degrees = whole_degrees(angle);
        let Ok(soul_id) = self.actors.spawn(
            spawn,
            false,
            None,
            soul.editor_number,
            angle_degrees,
        ) else {
            return;
        };
        self.wake_lost_soul(soul_id, target);
        let blocked = self.actors.get(soul_id).is_none_or(|actor| {
            self.try_move(actor, position, soul.flags, player).is_err()
        });
        if blocked {
            self.damage_by_actor(soul_id, 10_000, id, player);
        } else {
            self.skull_attack(soul_id, player);
        }
    }

    /// The lost souls in the level, which a pain elemental counts before it
    /// spits another.
    fn lost_soul_count(&self) -> usize {
        self.actors
            .iter()
            .filter(|actor| {
                actor.state.is_some_and(|state| {
                    state.definition().class == ActorClass::LostSoul
                })
            })
            .count()
    }

    /// Starts a spat lost soul `id` in its spawn state, ready to attack
    /// `target` at once on Nightmare.
    fn wake_lost_soul(&mut self, id: ActorId, target: Option<ActorTarget>) {
        let soul = ActorClass::LostSoul.definition();
        let nightmare = self.skill == SkillLevel::Nightmare;
        let fast = self.fast_monsters();
        if let Some(actor) = self.actors.get_mut(id) {
            actor.state = ActorState::enter(soul, StateLabel::Spawn, 0)
                .map(|state| state.with_fast_monsters(fast));
            actor.reaction_time =
                if nightmare { 0 } else { soul.reaction_time };
            actor.target = target;
        }
    }
}

#[cfg(test)]
mod tests;
