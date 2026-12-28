//! The pain elemental, which spits lost souls.

use super::chase::stops_monster;
use super::whole_degrees;
use crate::level::line_trace::point_on_front_side;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeActor,
    RuntimeActorSpawn, RuntimeLevel, SightBody, SkillLevel,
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
        let Some(actor) = self.actor_mut(id) else { return };
        actor.flags.solid = false;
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
        let soul = self.definitions().actor(ActorClass::LostSoul);
        let Some(spitter) = self.actor(id) else { return };
        let Some(spitter_radius) =
            spitter.state.map(|state| state.definition().radius)
        else {
            return;
        };
        // QUIRK: no lost soul while the map holds more than the limit, as in
        // `A_PainShootSkull`.
        if self.profile().limits_lost_souls()
            && self.lost_soul_count() > MAX_LOST_SOULS
        {
            return;
        }
        // QUIRK: Doom's may appear behind a wall or in a floor, as in
        // `A_PainShootSkull`. Boom's do not.
        let anywhere = self.profile().lost_souls_appear_behind_walls();
        let prestep = 4.0 + 3.0 * (spitter_radius + soul.radius) / 2.0;
        let position = spitter.position().ahead(angle, prestep);
        if !anywhere && self.monster_line_parts(spitter.position(), position) {
            return;
        }
        let spawn = RuntimeActorSpawn::of(
            soul,
            position,
            spitter.feet_z + SPIT_HEIGHT,
            soul.flags.solid,
        );
        let target = spitter.target;
        let friend = spitter.flags().friend;
        let angle_degrees = whole_degrees(angle);
        let Ok(soul_id) =
            self.add_actor(spawn, false, soul.editor_number, angle_degrees)
        else {
            return;
        };
        self.wake_lost_soul(soul_id, target);
        self.set_friend(soul_id, friend);
        let blocked = self.actor(soul_id).is_none_or(|actor| {
            self.try_move(actor, position, actor.flags(), player).is_err()
                || !anywhere && self.is_in_floor(actor)
        });
        if blocked {
            self.damage_by_actor(soul_id, 10_000, id, player);
        } else {
            self.skull_attack(soul_id, player);
        }
    }

    /// Whether a line that stops monsters lies between two points, or its
    /// extension does near them. Source: Boom's `Check_Sides`.
    fn monster_line_parts(&self, a: MapPoint, b: MapPoint) -> bool {
        let min = MapPoint { x: a.x.min(b.x), y: a.y.min(b.y) };
        let max = MapPoint { x: a.x.max(b.x), y: a.y.max(b.y) };
        self.line_candidates(min, max).into_iter().any(|index| {
            self.line(index).is_some_and(|line| {
                let (start, end) = (line.start, line.end);
                stops_monster(line, true)
                    && start.x.min(end.x) <= max.x
                    && start.x.max(end.x) >= min.x
                    && start.y.min(end.y) <= max.y
                    && start.y.max(end.y) >= min.y
                    && point_on_front_side(a, start, end)
                        != point_on_front_side(b, start, end)
            })
        })
    }

    fn is_in_floor(&self, actor: &RuntimeActor) -> bool {
        self.point_sector(actor.position())
            .ok()
            .and_then(|sector| self.sector(sector))
            .is_some_and(|sector| actor.feet_z < sector.floor_height)
    }

    /// The lost souls in the level, which a pain elemental counts before it
    /// spits another.
    fn lost_soul_count(&self) -> usize {
        self.actors()
            .filter(|actor| {
                actor
                    .state
                    .is_some_and(|state| state.class() == ActorClass::LostSoul)
            })
            .count()
    }

    /// Starts a spat lost soul `id` in its spawn state, ready to attack
    /// `target` at once on Nightmare.
    fn wake_lost_soul(&mut self, id: ActorId, target: Option<ActorTarget>) {
        let game = self.definitions();
        let soul = game.actor(ActorClass::LostSoul);
        let nightmare = self.skill() == SkillLevel::Nightmare;
        let fast = self.fast_monsters();
        if let Some(actor) = self.actor_mut(id) {
            if let Some(state) =
                ActorState::enter(game, soul.class, StateLabel::Spawn)
            {
                actor.begin(state.with_fast_monsters(fast));
            }
            actor.reaction_time =
                if nightmare { 0 } else { soul.reaction_time };
            actor.target = target;
        }
    }
}

#[cfg(test)]
mod tests;
