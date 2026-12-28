//! MBF21's action functions that spawn things and fire missiles as their state
//! says. Source: the MBF21 specification.

use super::jumps::fixed;
use super::whole_degrees;
use crate::level::{
    ActorId, ActorTarget, RuntimeActor, RuntimeLevel, SightBody,
};
use redlink_definitions::StateArguments;
use redlink_definitions::actors::{ActorClass, ActorFlags};

/// How a missile leaves the usual way of its attack.
#[derive(Clone, Copy)]
pub(super) struct Course {
    /// Turn to the left and tilt upward, in degrees.
    turn: f64,
    tilt: f64,
    /// How far to the right and up it starts, in map units.
    right: f64,
    up: f64,
}

impl Course {
    /// What the second to the fifth of `arguments` say.
    pub(super) fn from_arguments(arguments: StateArguments) -> Self {
        let [turn, tilt, right, up] =
            [1, 2, 3, 4].map(|index| fixed(arguments, index));
        Self { turn, tilt, right, up }
    }
}

impl RuntimeLevel {
    /// `MonsterProjectile`: faces the target and fires a missile at it, which
    /// leaves by its [`Course`] and seeks the target.
    pub(super) fn custom_projectile(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        let Some(class) = self.thing_class(arguments.get(0)) else { return };
        let Some((target, _)) = self.face_target(id, player) else { return };
        let Some(missile) = self.spawn_missile(id, class, target, player)
        else {
            return;
        };
        let Some(actor) = self.actor(id) else { return };
        let (facing, sought) =
            (f64::from(actor.angle_degrees), actor.owner_or_target());
        let course = Course::from_arguments(arguments);
        self.set_course(missile, class, course, facing);
        if let Some(missile) = self.actor_mut(missile) {
            missile.seek(sought);
        }
    }

    /// Changes the way of a `missile` of `class` just fired by someone who
    /// faces `facing` degrees. One that burst at once stays where it is.
    pub(super) fn set_course(
        &mut self,
        missile: ActorId,
        class: ActorClass,
        course: Course,
        facing: f64,
    ) {
        let speed = self.missile_speed(class);
        let Some(actor) =
            self.actor_mut(missile).filter(|it| it.flags().missile)
        else {
            return;
        };
        let [x, y, z] = actor.momentum;
        let angle = y.atan2(x).to_degrees() + course.turn;
        let (sin, cos) = angle.to_radians().sin_cos();
        actor.momentum = [
            speed * cos,
            speed * sin,
            z + speed * course.tilt.to_radians().tan(),
        ];
        actor.angle_degrees = whole_degrees(angle);
        let position = actor.position().ahead(facing - 90.0, course.right);
        let feet_z = actor.feet_z + course.up;
        self.set_actor_pose(missile, position, feet_z);
    }

    /// `SpawnObject`: spawns a thing near actor `id` with a speed of its own.
    /// A missile belongs to the actor, or to whoever fired the actor.
    pub(super) fn spawn_object(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
    ) {
        let Some(&spawner) = self.actor(id) else { return };
        let angle = f64::from(spawner.angle_degrees) + fixed(arguments, 1);
        let place = turned([2, 3].map(|it| fixed(arguments, it)), angle);
        let speed = turned([5, 6].map(|it| fixed(arguments, it)), angle);
        let mut position = spawner.position();
        position.x += place[0];
        position.y += place[1];
        let feet_z = spawner.feet_z + fixed(arguments, 4);
        let number = arguments.get(0).unwrap_or_default();
        let object = self
            .add_thing(number, position, feet_z, angle)
            .and_then(|object| self.actor_mut(object));
        let Some(object) = object else { return };
        object.momentum = [speed[0], speed[1], fixed(arguments, 7)];
        let flies = |flags: ActorFlags| flags.missile || flags.bounces;
        if !flies(object.flags()) {
            return;
        }
        let fired = spawner
            .state()
            .is_some_and(|state| flies(state.definition().flags));
        let (owner, sought) = if fired {
            (spawner.owner_or_target(), spawner.sought())
        } else {
            (Some(ActorTarget::Actor(id)), spawner.owner_or_target())
        };
        object.shooter = owner;
        object.seek(sought);
    }

    /// The class of the thing with this number.
    pub(super) fn thing_class(
        &self,
        number: Option<i32>,
    ) -> Option<ActorClass> {
        let thing = self.definitions().thing(u16::try_from(number?).ok()?);
        thing.map(|thing| thing.class)
    }

    /// `SeekTracer`: turns missile `id` toward what it seeks, all the way
    /// below the first of `arguments` and else by half the angle up to the
    /// second, and aims at its middle. Source: Heretic's `P_SeekerMissile`.
    pub(super) fn seek_tracer(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let target = match actor.sought() {
            None => return,
            Some(ActorTarget::Player) => player,
            Some(ActorTarget::Actor(other)) => self
                .actor(other)
                .filter(|other| other.is_shootable())
                .map(RuntimeActor::sight_body),
        };
        let speed = actor
            .state()
            .map_or(0.0, |it| it.definition().missile_speed(false));
        let heading = heading(actor);
        let from = actor.sight_body();
        let Some(actor) = self.actor_mut(id) else { return };
        let Some(target) = target else {
            actor.seek(None);
            return;
        };
        let toward =
            super::attack::angle_between(from.position, target.position);
        let off = (toward - heading + 180.0).rem_euclid(360.0) - 180.0;
        let turn = if off.abs() > fixed(arguments, 0) {
            let most = fixed(arguments, 1).max(0.0);
            (off / 2.0).clamp(-most, most)
        } else {
            off
        };
        let heading = heading + turn;
        let (sin, cos) = heading.to_radians().sin_cos();
        let distance = crate::level::approx_distance(
            target.position.x - from.position.x,
            target.position.y - from.position.y,
        );
        let tics = (distance / speed).trunc().max(1.0);
        let climb = target.feet_z + target.height / 2.0 - from.feet_z;
        actor.momentum = [speed * cos, speed * sin, climb / tics];
        actor.angle_degrees = whole_degrees(heading);
    }
}

/// `[ahead, left]` as x and y for someone facing `angle` degrees.
fn turned([ahead, left]: [f64; 2], angle: f64) -> [f64; 2] {
    let (sin, cos) = angle.to_radians().sin_cos();
    [ahead * cos - left * sin, ahead * sin + left * cos]
}

/// Where `actor` faces, in degrees. Its angle is whole, so its flight says
/// more, unless something has turned it since.
fn heading(actor: &RuntimeActor) -> f64 {
    let [x, y, _] = actor.momentum;
    let flight = y.atan2(x).to_degrees();
    if (x, y) != (0.0, 0.0) && whole_degrees(flight) == actor.angle_degrees {
        flight
    } else {
        f64::from(actor.angle_degrees)
    }
}

#[cfg(test)]
mod tests;
