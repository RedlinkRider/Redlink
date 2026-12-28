//! Missiles: spawning, flight and explosion.

use super::actions::class_sound;
use super::attack::angle_between;
use super::bounce::Bouncer;
use super::damage::DamageSource;
use super::momentum::{after_gravity, next_move_step};
use super::player_attack::player_shot_start;
use super::whole_degrees;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, PositionQueryInput,
    RuntimeActor, RuntimeActorSpawn, RuntimeLevel, RuntimeSectorId, SightBody,
    SoundOrigin, approx_distance, overlapping_solid_thing, query_position,
};
use redlink_definitions::actors::{ActorClass, Mbf21Flag, StateLabel};

/// Height above the shooter's feet that missiles start at.
const SPAWN_HEIGHT: f64 = 32.0;
const SKY_FLAT: &str = "F_SKY1";

/// What a missile met on one move.
enum Impact {
    Nothing,
    /// The missile hit something and explodes.
    Explode,
    /// The missile flew into the sky and vanishes.
    Sky,
}

impl RuntimeLevel {
    /// Classic `P_SpawnMissile`: fires a missile of `class` from 32 units
    /// above the shooter's feet toward the target, falling or rising to
    /// reach its feet. It starts half a move ahead and may hit at once.
    /// Returns the missile unless it vanished into the sky.
    pub(super) fn spawn_missile(
        &mut self,
        shooter: ActorId,
        class: ActorClass,
        target: SightBody,
        player: Option<SightBody>,
    ) -> Option<ActorId> {
        self.spawn_raised_missile(shooter, class, target, player, 0.0)
    }

    /// [`Self::spawn_missile`] from `raise` units higher.
    pub(super) fn spawn_raised_missile(
        &mut self,
        shooter: ActorId,
        class: ActorClass,
        target: SightBody,
        player: Option<SightBody>,
        raise: f64,
    ) -> Option<ActorId> {
        let source = self.actor(shooter)?;
        let source_z = source.feet_z + raise;
        let angle = angle_between(source.position(), target.position);
        let speed = self.missile_speed(class);
        let distance = approx_distance(
            target.position.x - source.position().x,
            target.position.y - source.position().y,
        );
        let flight_tics = (distance / speed).trunc().max(1.0);
        let (sin, cos) = angle.to_radians().sin_cos();
        let momentum = [
            speed * cos,
            speed * sin,
            (target.feet_z - source_z) / flight_tics,
        ];
        let launch = MissileLaunch {
            shooter: ActorTarget::Actor(shooter),
            position: source.position(),
            feet_z: source_z,
            angle,
            momentum,
        };
        self.launch_missile(class, launch, player)
    }

    /// Classic `P_SpawnPlayerMissile`: fires a missile of `class` from 32
    /// units above the player's feet along the autoaimed line, or where the
    /// player looks, `(angle_degrees, view_slope)`, when autoaim finds no
    /// target. The original fires level then.
    pub(crate) fn fire_player_missile(
        &mut self,
        player: SightBody,
        (angle_degrees, view_slope): (f64, f64),
        class: ActorClass,
    ) -> Option<ActorId> {
        let aim = self.autoaim(player_shot_start(player), angle_degrees);
        let aim = aim
            .map_or((angle_degrees, view_slope), |aim| (aim.angle, aim.slope));
        self.launch_player_missile(player, aim, class)
    }

    /// Fires a missile of `class` from 32 units above the player's feet along
    /// this angle and slope.
    pub(super) fn launch_player_missile(
        &mut self,
        player: SightBody,
        (angle, slope): (f64, f64),
        class: ActorClass,
    ) -> Option<ActorId> {
        let speed = self.missile_speed(class);
        let (sin, cos) = angle.to_radians().sin_cos();
        let launch = MissileLaunch {
            shooter: ActorTarget::Player,
            position: player.position,
            feet_z: player.feet_z,
            angle,
            momentum: [speed * cos, speed * sin, speed * slope],
        };
        self.launch_missile(class, launch, Some(player))
    }

    /// Classic missile speed, faster for some with fast monsters.
    pub(super) fn missile_speed(&self, class: ActorClass) -> f64 {
        self.definitions().actor(class).missile_speed(self.fast_monsters())
    }

    /// Spawns a missile 32 units above `launch.feet_z`, half a move ahead,
    /// and checks that first move as classic `P_CheckMissileSpawn` does.
    fn launch_missile(
        &mut self,
        class: ActorClass,
        launch: MissileLaunch,
        player: Option<SightBody>,
    ) -> Option<ActorId> {
        let definition = self.definitions().actor(class);
        let mut state =
            ActorState::enter(self.definitions(), class, StateLabel::Spawn)?;
        let momentum = launch.momentum;
        // The half move is taken whether or not it fits, so a missile
        // blocked at once explodes ahead of its shooter, not inside it.
        let position = MapPoint {
            x: launch.position.x + momentum[0] / 2.0,
            y: launch.position.y + momentum[1] / 2.0,
        };
        let spawn = RuntimeActorSpawn::of(
            definition,
            position,
            launch.feet_z + SPAWN_HEIGHT + momentum[2] / 2.0,
            false,
        );
        let angle_degrees = whole_degrees(launch.angle);
        let id = self.add_actor(spawn, false, None, angle_degrees).ok()?;
        state.shorten_tics(self.random_mut().byte() & 3);
        if let Some(missile) = self.actor_mut(id) {
            missile.begin(state);
            missile.momentum = momentum;
            missile.shooter = Some(launch.shooter);
        }
        match self.missile_move(id, [0.0; 2], player) {
            Impact::Nothing => {}
            Impact::Explode => {
                self.explode_missile(id, player);
            }
            Impact::Sky => {
                self.remove_actor(id);
                return None;
            }
        }
        if let Some(effect) =
            class_sound(self.definitions(), |sounds| sounds.see)(class)
            && let Some(position) = self.actor(id).map(|actor| actor.position())
        {
            self.emit_positioned_sound(
                SoundOrigin::Actor(id),
                effect,
                position,
            );
        }
        Some(id)
    }

    /// Classic missile flight for one tic: a horizontal move, split as
    /// the original splits fast moves, then a vertical one. Returns
    /// whether the missile still exists.
    pub(super) fn fly_missile(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        let Some(momentum) = self.actor(id).map(|actor| actor.momentum) else {
            return false;
        };
        let [mut dx, mut dy, dz] = momentum;
        let positive_only = self.profile().flags.positive_moves_split_only;
        let mut impact = Impact::Nothing;
        while matches!(impact, Impact::Nothing) && (dx != 0.0 || dy != 0.0) {
            let step = next_move_step(&mut dx, &mut dy, positive_only);
            impact = self.missile_move(id, step.into(), player);
        }
        if matches!(impact, Impact::Nothing) {
            impact = self.missile_fall(id, dz);
        }
        match impact {
            Impact::Nothing => {}
            Impact::Explode => self.explode_missile(id, player),
            Impact::Sky => _ = self.remove_actor(id),
        }
        self.actor(id).is_some()
    }

    /// Classic `P_TryMove` for a missile: it stops at one-sided lines, at
    /// openings it does not fit, at any step up and at solid bodies other
    /// than its shooter. Hitting the player queues damage. A missile
    /// blocked under a sky ceiling vanishes. The original lets it climb 24
    /// units and then explode on top of the step; Helion does not.
    fn missile_move(
        &mut self,
        id: ActorId,
        [dx, dy]: [f64; 2],
        player: Option<SightBody>,
    ) -> Impact {
        let Some(missile) = self.actor(id) else { return Impact::Sky };
        let destination = MapPoint {
            x: missile.position().x + dx,
            y: missile.position().y + dy,
        };
        let feet_z = missile.feet_z;
        if missile.flags().no_clip {
            self.set_actor_pose(id, destination, feet_z);
            return Impact::Nothing;
        }
        let rips = missile.flags().mbf21.has(Mbf21Flag::Rip);
        if let Some(player) = player.filter(|_| !rips)
            && missile.shooter != Some(ActorTarget::Player)
            && super::chase::overlaps_player(missile, destination, player)
        {
            self.missile_hits_player(id, player);
            return Impact::Explode;
        }
        let Some(opening) = self.missile_opening(missile, destination) else {
            return Impact::Explode;
        };
        if let Some(impact) = opening.line_impact(missile.height, feet_z) {
            return impact;
        }
        if let Some(victim) = opening
            .blocking_actor
            .filter(|&actor| Some(ActorTarget::Actor(actor)) != missile.shooter)
            .filter(|&actor| !rips || !self.is_hurt_by(missile, actor))
        {
            self.missile_hits_actor(id, victim, player);
            return Impact::Explode;
        }
        let blocked_by_body = overlapping_solid_thing(
            self,
            destination,
            feet_z,
            missile.radius(),
            missile.height,
            true,
        )
        .is_some();
        if blocked_by_body {
            return Impact::Explode;
        }
        self.set_actor_pose(id, destination, feet_z);
        if rips {
            self.rip_bodies(id, player);
        }
        Impact::Nothing
    }

    /// Queues the hit of missile `id` on the player: 1 to 8 times its
    /// damage.
    fn missile_hits_player(&mut self, id: ActorId, player: SightBody) {
        let Some(missile) = self.actor(id) else { return };
        let inflictor = missile.sight_body();
        let attacker = self
            .shooter_position(missile.shooter, Some(player))
            .unwrap_or(missile.position());
        let damage = self.impact_damage(id);
        self.queue_player_hit(damage, None, inflictor, attacker);
    }

    /// Classic `PIT_CheckThing` for a missile that hit actor `victim`: a
    /// shootable victim takes 1 to 8 times the missile's damage from its
    /// shooter, unless it is of the shooter's own species and no patch turns
    /// that off.
    fn missile_hits_actor(
        &mut self,
        id: ActorId,
        victim: ActorId,
        player: Option<SightBody>,
    ) {
        let Some(missile) = self.actor(id) else { return };
        let shooter = missile.shooter;
        if !self.is_hurt_by(missile, victim) {
            return;
        }
        let inflictor = missile.sight_body();
        let damage = self.impact_damage(id);
        let source = shooter.map(|attacker| DamageSource {
            attacker: Some(attacker),
            inflictor,
            thrusts: true,
        });
        self.damage_by(victim, damage, source, player);
    }

    /// Whether actor `victim` can be shot and `missile` does not spare it, as it
    /// does the shooter's own species or [group], unless a patch turns that
    /// off.
    ///
    /// [group]: redlink_definitions::ThingGroups
    pub(super) fn is_hurt_by(
        &self,
        missile: &RuntimeActor,
        victim: ActorId,
    ) -> bool {
        let Some(victim) = self.actor(victim).filter(|it| it.is_shootable())
        else {
            return false;
        };
        let shooter = match missile.shooter {
            Some(ActorTarget::Actor(shooter)) => self.actor(shooter),
            _ => None,
        };
        let Some(shooter) = shooter else { return true };
        let species = |actor: &RuntimeActor| {
            actor.state.map(|state| state.class().species())
        };
        let same =
            species(shooter).is_some() && species(shooter) == species(victim);
        self.definitions().misc().monsters_infight
            || !victim.groups().withstands_shots_of(shooter.groups(), same)
    }

    /// Classic `P_ZMovement` for a missile: it explodes on reaching the
    /// floor or ceiling, and vanishes into a sky ceiling. A no-clip one,
    /// the boss brain's spawn shot, stops rising or falling there instead.
    /// Gravity pulls at one without `NOGRAVITY`, as patches can make it, and
    /// one with `BOUNCES` turns around at the floor or ceiling.
    fn missile_fall(&mut self, id: ActorId, dz: f64) -> Impact {
        let Some(missile) = self.actor(id) else { return Impact::Sky };
        let flags = missile.flags();
        let no_clip = flags.no_clip;
        let Some(sector) = self
            .point_sector(missile.position())
            .ok()
            .and_then(|sector| Some((sector, self.sector(sector)?)))
        else {
            return Impact::Explode;
        };
        let (sector_id, sector) = sector;
        let feet_z = missile.feet_z + dz;
        let (position, height) = (missile.position(), missile.height);
        let floor = sector.floor_height;
        let ceiling = sector.ceiling_height;
        let bounced = Bouncer::of(missile).and_then(|bouncer| {
            let sky = self.has_sky_ceiling(sector_id);
            bouncer.missile_fall(feet_z, floor, ceiling, sky)
        });
        if let Some((feet_z, rise)) = bounced {
            self.set_actor_pose(id, position, feet_z);
            self.set_rise(id, rise);
            return Impact::Nothing;
        }
        if feet_z <= floor {
            self.set_actor_pose(id, position, floor);
            return if no_clip {
                self.stop_vertical(id, |dz| dz < 0.0);
                Impact::Nothing
            } else {
                Impact::Explode
            };
        }
        if !flags.no_gravity {
            let rise = after_gravity(missile, dz);
            self.set_rise(id, rise);
        }
        if feet_z + height > ceiling {
            self.set_actor_pose(id, position, (ceiling - height).max(floor));
            if no_clip {
                self.stop_vertical(id, |dz| dz > 0.0);
                return Impact::Nothing;
            }
            if self.has_sky_ceiling(sector_id) {
                return Impact::Sky;
            }
            return Impact::Explode;
        }
        self.set_actor_pose(id, position, feet_z);
        Impact::Nothing
    }

    fn set_rise(&mut self, id: ActorId, rise: f64) {
        if let Some(actor) = self.actor_mut(id) {
            actor.momentum[2] = rise;
        }
    }

    /// Zeroes the vertical momentum of `id` when `toward` holds for it.
    fn stop_vertical(&mut self, id: ActorId, toward: impl Fn(f64) -> bool) {
        if let Some(actor) = self.actor_mut(id)
            && toward(actor.momentum[2])
        {
            actor.momentum[2] = 0.0;
        }
    }

    /// Classic `P_ExplodeMissile`: the missile stops and enters its `Death`
    /// state, shortened by up to 3 tics. `player` is the live player's
    /// body.
    fn explode_missile(&mut self, id: ActorId, player: Option<SightBody>) {
        let sound = self.actor(id).and_then(|missile| {
            Some((
                class_sound(self.definitions(), |sounds| sounds.death)(
                    missile.state?.class(),
                )?,
                missile.position(),
            ))
        });
        if let Some((effect, position)) = sound {
            self.emit_positioned_sound(
                SoundOrigin::Actor(id),
                effect,
                position,
            );
        }
        let Some(missile) = self.actor_mut(id) else { return };
        missile.momentum = [0.0; 3];
        // Its explosion falls on like any other actor.
        missile.flags.missile &= missile.flags.no_gravity;
        let state = missile.state.and_then(|state| {
            ActorState::enter(state.game(), state.class(), StateLabel::Death)
        });
        let Some(mut state) = state else {
            self.remove_actor(id);
            return;
        };
        state.shorten_tics(self.random_mut().byte() & 3);
        if let Some(missile) = self.actor_mut(id) {
            missile.state = Some(state);
        }
        self.run_entered_state(id, state, player);
    }

    /// The floor and ceiling a missile at `destination` fits between, from
    /// its sector and every line it touches. Unlike players and monsters,
    /// missiles pass lines flagged as blocking.
    fn missile_opening(
        &self,
        missile: &RuntimeActor,
        destination: MapPoint,
    ) -> Option<MissileOpening> {
        let feet_z = missile.feet_z;
        let query = query_position(
            self,
            PositionQueryInput {
                missile: true,
                ..missile.body_at(destination)
            },
        )?;
        let base = self.sector(query.geometry.sector)?;
        let mut opening = MissileOpening {
            floor: base.floor_height,
            ceiling: base.ceiling_height,
            one_sided: false,
            sky_ceiling_line: false,
            blocking_actor: query.blocking_actor,
        };
        for index in query.contacted_lines {
            let Some(line) = self.line(index) else { continue };
            let (Some(_), Some(back)) = (line.front, line.back) else {
                opening.one_sided = true;
                continue;
            };
            let Some((front_sector, back_sector)) = self.line_sectors(line)
            else {
                continue;
            };
            let line_opening = front_sector.opening_with(back_sector);
            opening.floor = opening.floor.max(line_opening.floor);
            let ceiling = line_opening.ceiling;
            if ceiling < opening.ceiling {
                opening.ceiling = ceiling;
                opening.sky_ceiling_line = self.swallows_shots(back, feet_z);
            }
        }
        Some(opening)
    }

    /// Where the player or actor `shooter` stands, for the direction its
    /// damage comes from.
    pub(super) fn shooter_position(
        &self,
        shooter: Option<ActorTarget>,
        player: Option<SightBody>,
    ) -> Option<MapPoint> {
        match shooter? {
            ActorTarget::Player => player.map(|player| player.position),
            ActorTarget::Actor(id) => self.actor(id).map(|a| a.position()),
        }
    }

    /// Whether a shot that hits a wall at `z` is gone without a trace, for the
    /// sky of the sector `behind`.
    pub(super) fn swallows_shots(
        &self,
        behind: RuntimeSectorId,
        z: f64,
    ) -> bool {
        // QUIRK: the wall below that sky swallows it, too, as in
        // `P_XYMovement` and `PTR_ShootTraverse`. Boom's do not.
        let anywhere = self.profile().walls_below_sky_swallow_shots();
        self.has_sky_ceiling(behind)
            && self
                .sector(behind)
                .is_some_and(|sector| anywhere || z > sector.ceiling_height)
    }

    /// Whether the sector's ceiling shows the sky.
    pub(super) fn has_sky_ceiling(&self, sector: RuntimeSectorId) -> bool {
        self.sector(sector)
            .and_then(|sector| sector.ceiling_flat)
            .is_some_and(|flat| flat.as_str() == SKY_FLAT)
    }
}

/// Where and how a missile sets off.
struct MissileLaunch {
    shooter: ActorTarget,
    position: MapPoint,
    /// The shooter's feet.
    feet_z: f64,
    angle: f64,
    momentum: [f64; 3],
}

struct MissileOpening {
    floor: f64,
    ceiling: f64,
    one_sided: bool,
    /// Whether the line setting the lowest ceiling swallows the missile for
    /// the sky behind it.
    sky_ceiling_line: bool,
    blocking_actor: Option<ActorId>,
}

impl MissileOpening {
    /// What the lines stop a missile `height` tall at `feet_z` with: it
    /// vanishes under a sky ceiling and explodes elsewhere. `None` when it
    /// fits.
    fn line_impact(&self, height: f64, feet_z: f64) -> Option<Impact> {
        let blocked = self.one_sided
            || self.ceiling - self.floor < height
            || self.ceiling - feet_z < height
            || self.floor > feet_z;
        blocked.then_some(if self.sky_ceiling_line {
            Impact::Sky
        } else {
            Impact::Explode
        })
    }
}

#[cfg(test)]
mod tests;
