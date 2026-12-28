//! MBF's action functions that take what they do from their state's two extra
//! numbers, [`State::misc`](redlink_definitions::State::misc), or from the
//! thing itself, so that a patch can give them to any thing. As in Helion,
//! they work under every compatibility level.

use super::whole_degrees;
use crate::level::{
    ActorId, ActorState, LineEffect, MapPoint, RuntimeActor, RuntimeActorSpawn,
    RuntimeLevel, SightBody, approx_distance,
};
use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};
use redlink_definitions::{SoundEffect, SoundId, StateId};

/// Map units between the aims of a [`Mushroom`](ActionFunction::Mushroom)'s
/// fireballs. Source: `A_Mushroom`.
const MUSHROOM_SPACING: usize = 8;

/// The state a [`RandomJump`](ActionFunction::RandomJump) goes to.
pub(super) struct Jump {
    pub(super) state: StateId,
    /// Whether it always goes there.
    pub(super) certain: bool,
}

impl RuntimeLevel {
    /// Runs one of these functions for actor `id`.
    pub(super) fn call_state_action(
        &mut self,
        id: ActorId,
        action: ActionFunction,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let Some(state) = actor.state else { return };
        let [first, second] = state.misc();
        match action {
            ActionFunction::Detonate => {
                let damage = in_range(state.definition().damage);
                self.radius_attack(id, damage, player);
            }
            ActionFunction::Spawn => {
                let body = SightBody {
                    feet_z: actor.feet_z + f64::from(second),
                    ..actor.sight_body()
                };
                self.spawn_thing(first, body, actor.flags().friend);
            }
            ActionFunction::Turn => {
                let angle = f64::from(actor.angle_degrees) + f64::from(first);
                self.set_actor_angle(id, angle);
            }
            ActionFunction::Face => self.set_actor_angle(id, first.into()),
            ActionFunction::Scratch => {
                let sound = self.numbered_sound(second);
                self.melee_attack(id, in_range(first), sound, player);
            }
            ActionFunction::PlaySound => {
                let Some(sound) = self.numbered_sound(first) else { return };
                if second == 0 {
                    self.actor_sound(id, |_| Some(sound));
                } else {
                    self.emit_centered_sound(sound);
                }
            }
            ActionFunction::Die
                if actor.is_shootable() && !actor.is_voodoo_doll() =>
            {
                if let Some(actor) = self.actor_mut(id) {
                    actor.health = 0;
                }
                self.kill_actor(id, false, player);
            }
            ActionFunction::LineEffect => {
                self.queue_line_effect(
                    id,
                    LineEffect { raw: first, tag: second },
                );
            }
            ActionFunction::Mushroom => {
                let reach = in_range(state.definition().damage);
                let height = fixed_or(first, 4.0);
                let kept_speed = fixed_or(second, 0.5);
                self.explode(id, player);
                self.throw_mushroom(id, reach, [height, kept_speed], player);
            }
            _ => {}
        }
    }

    /// The state `RandomJump` in `state` goes to this time, if it does.
    pub(super) fn random_jump(&mut self, state: ActorState) -> Option<Jump> {
        let chance = state.misc()[1];
        let jumps = i32::from(self.random_mut().byte()) < chance;
        let state = state.game().jump_from(state.id())?;
        jumps.then_some(Jump { state, certain: chance > i32::from(u8::MAX) })
    }

    /// Puts a new thing of this number where `at` stands, in its first state
    /// and on the same side. It may stand inside others. Source: `A_Spawn`.
    fn spawn_thing(&mut self, number: i32, at: SightBody, friend: bool) {
        let takes_side = self.profile().spawned_things_take_sides();
        let SightBody { position, feet_z, .. } = at;
        let game = self.definitions();
        let Some(definition) =
            u16::try_from(number).ok().and_then(|it| game.thing(it))
        else {
            return;
        };
        let class = definition.class;
        let Some(state) = ActorState::enter(game, class, StateLabel::Spawn)
        else {
            return;
        };
        let state = state.with_fast_monsters(self.fast_monsters());
        let floor = self.sector_at(position).map(|it| it.floor_height);
        let solid = definition.flags.solid;
        let spawn = RuntimeActorSpawn::of(definition, position, feet_z, solid);
        let grounded = floor == Some(feet_z);
        let number = definition.editor_number;
        let Ok(id) = self.add_actor(spawn, grounded, number, 0) else {
            return;
        };
        if let Some(actor) = self.actor_mut(id) {
            actor.begin(state);
            actor.reaction_time = definition.reaction_time;
            if takes_side {
                actor.flags.friend = friend;
            }
        }
    }

    /// Fires the fireballs of [`Mushroom`](ActionFunction::Mushroom) at a
    /// square of aims that goes `reach` units out from actor `id`.
    fn throw_mushroom(
        &mut self,
        id: ActorId,
        reach: u16,
        [height, kept_speed]: [f64; 2],
        player: Option<SightBody>,
    ) {
        let Some(center) = self.actor(id).map(RuntimeActor::sight_body) else {
            return;
        };
        let aims = || {
            let reach = i32::from(reach);
            (-reach..=reach).step_by(MUSHROOM_SPACING).map(f64::from)
        };
        for (x, y) in aims().flat_map(|x| aims().map(move |y| (x, y))) {
            let aim = SightBody {
                position: MapPoint {
                    x: center.position.x + x,
                    y: center.position.y + y,
                },
                feet_z: center.feet_z + approx_distance(x, y) * height,
                ..center
            };
            let ball = self.spawn_missile(id, ActorClass::FatShot, aim, player);
            if let Some(ball) = ball.and_then(|it| self.actor_mut(it)) {
                ball.momentum = ball.momentum.map(|it| it * kept_speed);
                ball.flags.no_gravity = false;
                // One that burst at once falls as an explosion.
                ball.flags.missile = ball.momentum != [0.0; 3];
            }
        }
    }

    fn numbered_sound(&self, number: i32) -> Option<SoundEffect> {
        self.definitions().sound(SoundId(u32::try_from(number).ok()?))
    }

    fn set_actor_angle(&mut self, id: ActorId, degrees: f64) {
        if let Some(actor) = self.actor_mut(id) {
            actor.angle_degrees = whole_degrees(degrees);
        }
    }
}

/// A patch's `damage`, which may be out of range, as an amount of damage.
fn in_range(damage: i32) -> u16 {
    u16::try_from(damage.max(0)).unwrap_or(u16::MAX)
}

/// The fixed-point number a patch gives as `bits`, or `default` unless it is
/// above 0.
fn fixed_or(bits: i32, default: f64) -> f64 {
    if bits > 0 { f64::from(bits) / 65536.0 } else { default }
}

#[cfg(test)]
mod tests;
