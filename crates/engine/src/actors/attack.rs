//! Classic monster attack decisions and hitscan attacks.

use super::damage::DamageSource;
use super::whole_degrees;
use crate::level::{
    ActorId, ActorTarget, ActorTraceHit, ActorTracePoint, MapPoint,
    PLAYER_RADIUS, RuntimeActor, RuntimeLevel, RuntimeSectorId, SightBody,
    approx_distance, hitscan_actors, hitscan_thing_fraction, line_trace,
};
use redlink_definitions::StateId;
use redlink_definitions::actors::{
    ActorClass, Mbf21Flag, Mbf21Flags, StateLabel,
};

/// How far beyond its bias a monster with a short missile range fires.
const SHORT_MISSILE_RANGE: f64 = 896.0;
/// How far beyond its bias a monster with a long melee range starts to fire.
const LONG_MELEE_RANGE: f64 = 196.0;
/// Reach of hitscan attacks. Source: `MISSILERANGE`.
pub(super) const MISSILE_RANGE: f64 = 2048.0;
/// Steepest aim up or down, as height change per map unit.
pub(super) const MAX_AIM_SLOPE: f64 = 100.0 / 160.0;
/// Height of a hitscan's origin above the shooter's middle.
pub(super) const SHOT_ABOVE_MIDDLE: f64 = 8.0;
/// How far beyond a floor or ceiling rounding can put a bullet that enters a
/// sector right at it.
const PLANE_TOLERANCE: f64 = 1.0 / 65536.0;
/// Bullet spread per unit of random difference: 2^20 of a 2^32 turn.
const SPREAD_STEP_DEGREES: f64 = 360.0 / 4096.0;
/// Aim error against a shadow per unit of random difference: 2^21 of a
/// 2^32 turn.
const SHADOW_AIM_STEP_DEGREES: f64 = 360.0 / 2048.0;

impl RuntimeActor {
    pub(super) const fn shot_z(&self) -> f64 {
        self.feet_z + self.height / 2.0 + SHOT_ABOVE_MIDDLE
    }
}

impl RuntimeLevel {
    /// Classic `P_CheckMeleeRange`: whether the target is within melee reach
    /// and in sight. A friend's is out of reach.
    pub(super) fn in_melee_range(
        &self,
        actor: &RuntimeActor,
        target: SightBody,
    ) -> bool {
        let reach =
            actor.state().map_or(0.0, |state| state.definition().melee_range);
        self.within_reach(actor, target, reach)
    }

    /// [`Self::in_melee_range`] with another `reach`. Source: MBF21's
    /// `P_CheckRange`.
    pub(super) fn within_reach(
        &self,
        actor: &RuntimeActor,
        target: SightBody,
        reach: f64,
    ) -> bool {
        let distance = approx_distance(
            target.position.x - actor.position().x,
            target.position.y - actor.position().y,
        );
        distance < reach - 20.0 + self.target_radius(actor)
            && !self.follows_friend(actor)
            && self.check_sight(actor.sight_body(), target)
    }

    /// The body of the actor's target while it lives: the live `player`,
    /// or another actor that can still be shot.
    pub(super) fn target_body(
        &self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> Option<SightBody> {
        match self.actor(id)?.target? {
            ActorTarget::Player => player,
            ActorTarget::Actor(other) => self
                .actor(other)
                .filter(|other| other.id() != id && other.is_shootable())
                .map(RuntimeActor::sight_body),
        }
    }

    /// Whether the actor's target is a shadow: a spectre, or the player
    /// while invisible.
    fn target_is_shadow(&self, actor: &RuntimeActor) -> bool {
        match actor.target {
            Some(ActorTarget::Player) => self.player_shadow(),
            Some(ActorTarget::Actor(other)) => {
                self.actor(other).is_some_and(|other| other.flags().shadow)
            }
            None => false,
        }
    }

    /// The radius of the actor's target.
    fn target_radius(&self, actor: &RuntimeActor) -> f64 {
        match actor.target {
            Some(ActorTarget::Actor(other)) => {
                self.actor(other).map_or(0.0, |other| other.radius())
            }
            _ => PLAYER_RADIUS,
        }
    }

    /// Classic `P_CheckMissileRange`: whether the actor fires its missile
    /// attack now. Pain makes it fire at once; otherwise the farther the
    /// target, the likelier it holds fire. Nobody fires at a friend, or past
    /// one.
    pub(super) fn decides_missile_attack(
        &mut self,
        id: ActorId,
        target: SightBody,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let Some(definition) = actor.state.map(|state| state.definition())
        else {
            return false;
        };
        if self.follows_friend(actor)
            || !self.check_sight(actor.sight_body(), target)
        {
            return false;
        }
        if actor.just_hit {
            if let Some(actor) = self.actor_mut(id) {
                actor.just_hit = false;
            }
            return true;
        }
        if actor.reaction_time > 0 {
            return false;
        }
        let distance = approx_distance(
            target.position.x - actor.position().x,
            target.position.y - actor.position().y,
        );
        let has_melee = definition.states.melee != StateId::NULL;
        hold_fire_chance(distance, has_melee, actor.flags().mbf21)
            .is_some_and(|hold| f64::from(self.random_mut().byte()) >= hold)
            && !self.friend_in_the_way(id, target, player)
    }

    /// `FaceTarget`: turns the actor toward its target, off by up to 45
    /// degrees either way against a shadow target. Returns the target and
    /// the exact angle faced in degrees.
    pub(super) fn face_target(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> Option<(SightBody, f64)> {
        let target = self.target_body(id, player)?;
        let actor = self.actor(id)?;
        let mut angle = angle_between(actor.position(), target.position);
        if self.target_is_shadow(actor) {
            angle = (angle
                + self.random_mut().difference() * SHADOW_AIM_STEP_DEGREES)
                .rem_euclid(360.0);
        }
        let actor = self.actor_mut(id)?;
        actor.angle_degrees = whole_degrees(angle);
        Some((target, angle))
    }

    /// `TroopAttack`: a claw of 3 to 24 damage in melee range, otherwise an
    /// imp fireball.
    pub(super) fn troop_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let claw = MeleeDamage { sides: 8, multiplier: 3 };
        self.melee_or_missile(
            id,
            player,
            claw,
            Some(ActorClass::DoomImpBall),
            Some(redlink_definitions::SoundEffect::Monster("DSCLAW")),
        );
    }

    /// `SargAttack`: a bite of 4 to 40 damage in melee range.
    pub(super) fn sarg_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let bite = MeleeDamage { sides: 10, multiplier: 4 };
        self.melee_or_missile(id, player, bite, None, None);
    }

    /// `HeadAttack`: a bite of 10 to 60 damage in melee range, otherwise a
    /// cacodemon ball.
    pub(super) fn head_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let bite = MeleeDamage { sides: 6, multiplier: 10 };
        let ball = Some(ActorClass::CacodemonBall);
        self.melee_or_missile(id, player, bite, ball, None);
    }

    /// `BruisAttack`: a claw of 10 to 80 damage in melee range, otherwise a
    /// baron ball.
    pub(super) fn bruis_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let claw = MeleeDamage { sides: 8, multiplier: 10 };
        self.melee_or_missile(
            id,
            player,
            claw,
            Some(ActorClass::BaronBall),
            Some(redlink_definitions::SoundEffect::Monster("DSCLAW")),
        );
    }

    /// `SpidRefire` and `CPosRefire`: keeps firing, except that on all but
    /// `keep_firing` in 256 chances it returns to the `See` state when the
    /// target is dead or out of sight. A friend stops as soon as another one
    /// gets in its way.
    pub(super) fn refire(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        keep_firing: u8,
    ) {
        let target = self.face_target(id, player);
        if target.is_some_and(|(target, _)| {
            self.friend_in_the_way(id, target, player)
        }) {
            self.enter_label(id, StateLabel::See, player);
            return;
        }
        if self.random_mut().byte() < keep_firing {
            return;
        }
        let sees =
            target.zip(self.actor(id)).is_some_and(|((target, _), actor)| {
                self.check_sight(actor.sight_body(), target)
            });
        if !sees {
            self.enter_label(id, StateLabel::See, player);
        }
    }

    /// `CyberAttack` and `BspiAttack`: faces the target and fires a missile
    /// of `class` at it.
    pub(super) fn missile_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        class: ActorClass,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        self.spawn_missile(id, class, target, player);
    }

    /// `SkelFist`: a punch of 6 to 60 damage in melee range.
    pub(super) fn skel_fist(&mut self, id: ActorId, player: Option<SightBody>) {
        let punch = MeleeDamage { sides: 10, multiplier: 6 };
        self.melee_or_missile(
            id,
            player,
            punch,
            None,
            Some(redlink_definitions::SoundEffect::Monster("DSSKEPCH")),
        );
    }

    /// Faces the target and hits it with `melee` in melee range, otherwise
    /// fires `missile`, if any.
    fn melee_or_missile(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        melee: MeleeDamage,
        missile: Option<ActorClass>,
        melee_sound: Option<redlink_definitions::SoundEffect>,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        let in_melee_range = self
            .actor(id)
            .is_some_and(|actor| self.in_melee_range(actor, target));
        if in_melee_range {
            if let Some(effect) = melee_sound {
                self.actor_sound(id, |_| Some(effect));
            }
            let roll = u16::from(self.random_mut().byte() % melee.sides);
            let damage = (roll + 1) * melee.multiplier;
            self.hit_target(id, damage, player);
        } else if let Some(missile) = missile {
            self.spawn_missile(id, missile, target, player);
        }
    }

    /// `Scratch`: faces the target and, in melee range, hits it for `damage`
    /// with `sound`.
    pub(super) fn melee_attack(
        &mut self,
        id: ActorId,
        damage: u16,
        sound: Option<redlink_definitions::SoundEffect>,
        player: Option<SightBody>,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        let in_melee_range = self
            .actor(id)
            .is_some_and(|actor| self.in_melee_range(actor, target));
        if in_melee_range {
            self.actor_sound(id, |_| sound);
            self.hit_target(id, damage, player);
        }
    }

    /// Damages the target of actor `id` with its own attack.
    pub(super) fn hit_target(
        &mut self,
        id: ActorId,
        damage: u16,
        player: Option<SightBody>,
    ) {
        match self.actor(id).and_then(|actor| actor.target) {
            Some(ActorTarget::Actor(victim)) => {
                self.damage_by_actor(victim, damage, id, player);
            }
            _ => self.hit_player(id, damage),
        }
    }

    /// Damages actor `victim` with `damage` from actor `attacker`'s own
    /// attack.
    pub(super) fn damage_by_actor(
        &mut self,
        victim: ActorId,
        damage: u16,
        attacker: ActorId,
        player: Option<SightBody>,
    ) {
        let Some(inflictor) =
            self.actor(attacker).map(RuntimeActor::sight_body)
        else {
            return;
        };
        let source = DamageSource {
            attacker: Some(ActorTarget::Actor(attacker)),
            inflictor,
            thrusts: true,
        };
        self.damage_by(victim, damage, Some(source), player);
    }

    /// Queues `damage` to the player from actor `id`.
    pub(super) fn hit_player(&mut self, id: ActorId, damage: u16) {
        if let Some(actor) = self.actor(id) {
            let inflictor = actor.sight_body();
            let attacker = actor.position();
            self.queue_player_hit(damage, None, inflictor, attacker);
        }
    }

    /// `PosAttack` and `CPosAttack`: one bullet of 3 to 15 damage, with the
    /// attack's `sound` once the target check passes.
    pub(super) fn pos_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        sound: &'static str,
    ) {
        let Some((target, angle)) = self.face_target(id, player) else {
            return;
        };
        self.monster_sound(id, sound);
        let slope = self.aim_slope(id, target);
        let spread = self.bullet_spread();
        let damage = self.bullet_damage();
        self.fire_bullet(id, angle + spread, slope, damage, player);
    }

    /// `SPosAttack`: three bullets of 3 to 15 damage, spread separately.
    pub(super) fn shotgun_pos_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some((target, angle)) = self.face_target(id, player) else {
            return;
        };
        self.monster_sound(id, "DSSHOTGN");
        let slope = self.aim_slope(id, target);
        for _ in 0..3 {
            let spread = self.bullet_spread();
            let damage = self.bullet_damage();
            self.fire_bullet(id, angle + spread, slope, damage, player);
        }
    }

    fn bullet_spread(&mut self) -> f64 {
        self.random_mut().difference() * SPREAD_STEP_DEGREES
    }

    fn bullet_damage(&mut self) -> u16 {
        (u16::from(self.random_mut().byte() % 5) + 1) * 3
    }

    /// Classic `P_AimLineAttack` at the target: the middle of the part of
    /// it visible within the steepest aim, as height change per map unit.
    /// Zero when no part is visible.
    pub(super) fn aim_slope(&self, id: ActorId, target: SightBody) -> f64 {
        let Some(actor) = self.actor(id) else { return 0.0 };
        let z = actor.shot_z();
        let distance = (target.position.x - actor.position().x)
            .hypot(target.position.y - actor.position().y);
        let limit = MAX_AIM_SLOPE * distance;
        let bottom = (target.feet_z - z).max(-limit);
        let top = (target.feet_z + target.height - z).min(limit);
        if distance <= 0.0 || top <= bottom {
            return 0.0;
        }
        self.slope_window(actor.position(), z, target.position, (bottom, top))
            .map_or(0.0, |(bottom, top)| (bottom + top) / 2.0 / distance)
    }

    /// Classic `P_LineAttack` from a monster: the bullet travels up to
    /// [`MISSILE_RANGE`] and stops at the first wall, living actor or the
    /// live `player`, leaving a bullet puff or blood there and damaging
    /// what it hit. The special lines it reaches are queued for gun
    /// activation.
    pub(super) fn fire_bullet(
        &mut self,
        id: ActorId,
        angle_degrees: f64,
        slope: f64,
        damage: u16,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let start =
            ActorTracePoint { position: actor.position(), z: actor.shot_z() };
        let path = ShotPath::new(start, angle_degrees, slope, MISSILE_RANGE);
        let ShotPath { start, end } = path;
        let wall = self.bullet_wall_hit(path);
        let reach = wall.map_or(1.0, |wall| wall.fraction);
        let player_body = player;
        let blocks = self.shot_blocks(start.position, end.position);
        let player = player
            .filter(|player| blocks.reaches(player.position))
            .and_then(|player| {
                hitscan_thing_fraction(
                    start,
                    end,
                    ActorTracePoint {
                        position: player.position,
                        z: player.feet_z,
                    },
                    PLAYER_RADIUS,
                    player.height,
                    self.profile().flags.hitscan_thing_diagonal,
                )
            })
            .filter(|&player| player <= reach);
        let body = self
            .first_shootable(path, Some(id), reach)
            .map(|hit| (hit.fraction, hit.actor));
        let stop = [body.map(|(fraction, _)| fraction), player]
            .into_iter()
            .flatten()
            .fold(reach, f64::min);
        let lines = self.shot_special_lines(path, stop);
        self.queue_monster_shot_lines(lines);
        match (body, player) {
            (Some((body, victim)), player)
                if player.is_none_or(|player| body < player) =>
            {
                self.spawn_hit_effect(victim, path, body, damage, None);
                self.damage_by_actor(victim, damage, id, player_body);
            }
            (_, Some(player)) => {
                self.spawn_blood(path, player, damage);
                self.hit_player(id, damage);
            }
            _ => {
                if let Some(wall) = wall {
                    self.spawn_wall_puff(path, wall, None);
                }
            }
        }
    }

    /// The first shootable actor along `path`, up to `reach`, apart from
    /// `ignore`.
    pub(super) fn first_shootable(
        &self,
        path: ShotPath,
        ignore: Option<ActorId>,
        reach: f64,
    ) -> Option<ActorTraceHit> {
        hitscan_actors(self, path.start, path.end, ignore).into_iter().find(
            |hit| {
                hit.fraction <= reach
                    && self
                        .actor(hit.actor)
                        .is_some_and(RuntimeActor::is_shootable)
            },
        )
    }

    /// Where a bullet's path stops: at a one-sided line, an opening it
    /// passes above or below, or, unless `shots_pass_through_planes`, the
    /// floor or ceiling it crosses first.
    pub(super) fn bullet_wall_hit(&self, path: ShotPath) -> Option<WallHit> {
        let ShotPath { start, end } = path;
        // QUIRK: with the flag on, a bullet passes floors and ceilings, as in
        // `PTR_ShootTraverse`. Switched by `shots_pass_through_planes`.
        let stops_at_planes = !self.profile().flags.shots_pass_through_planes;
        let plane_hit = |sector: Option<RuntimeSectorId>, span| {
            let sector = sector.filter(|_| stops_at_planes)?;
            self.plane_hit(path, sector, span)
        };
        // The lines' own sides do not tell which sector the bullet is in: those
        // of a self-referencing sector name one that may not be there.
        let sector_between = |entered: f64, left: f64| {
            let middle = path.position_at(f64::midpoint(entered, left));
            self.point_sector(middle).ok()
        };
        let mut entered = 0.0;
        for crossing in
            line_trace::line_crossings(self, start.position, end.position)
        {
            let Some(line) = self.line(crossing.line) else { continue };
            let Some(fraction) = line_trace::trace_fraction(
                start.position,
                end.position,
                line.start,
                line.end,
            ) else {
                continue;
            };
            let sector = sector_between(entered, fraction);
            if let Some(plane) = plane_hit(sector, (entered, fraction)) {
                return Some(plane);
            }
            let stop = ShotStop::Wall(crossing.line);
            let wall = WallHit { fraction, stop, sector };
            let Some((front, back)) =
                self.line_sectors(line).filter(|_| line.has_two_sided_flag())
            else {
                return Some(wall);
            };
            let z = path.z_at(fraction);
            let opening = front.opening_with(back);
            let below =
                front.floor_height != back.floor_height && z < opening.floor;
            let above = front.ceiling_height != back.ceiling_height
                && z > opening.ceiling;
            if below || above {
                return Some(wall);
            }
            entered = fraction;
        }
        plane_hit(sector_between(entered, 1.0), (entered, 1.0))
    }

    /// Where a bullet's path meets the floor or ceiling of `sector` between
    /// the fractions where it enters and leaves it. A path that is already
    /// beyond the plane when it enters goes on: no line there has a wall between
    /// the two heights, as around self-referencing sectors.
    fn plane_hit(
        &self,
        path: ShotPath,
        sector: RuntimeSectorId,
        (entered, left): (f64, f64),
    ) -> Option<WallHit> {
        let heights = self.sector(sector)?;
        let ShotPath { start, end } = path;
        let rise = end.z - start.z;
        let (first, z) = (path.z_at(entered), path.z_at(left));
        let (floor, ceiling) = (heights.floor_height, heights.ceiling_height);
        let (height, stop) =
            if z < floor && rise < 0.0 && first >= floor - PLANE_TOLERANCE {
                (floor, ShotStop::Floor)
            } else if z > ceiling
                && rise > 0.0
                && first <= ceiling + PLANE_TOLERANCE
            {
                let sky = self.has_sky_ceiling(sector);
                (ceiling, ShotStop::Ceiling { sky })
            } else {
                return None;
            };
        let fraction = ((height - start.z) / rise).clamp(entered, left);
        Some(WallHit { fraction, stop, sector: Some(sector) })
    }
}

/// A bullet's path, from where it is fired to the end of its range.
#[derive(Clone, Copy, Debug)]
pub(super) struct ShotPath {
    pub(super) start: ActorTracePoint,
    pub(super) end: ActorTracePoint,
}

impl ShotPath {
    /// The path from `start` along `angle_degrees` and `slope`, `range`
    /// long.
    pub(super) fn new(
        start: ActorTracePoint,
        angle_degrees: f64,
        slope: f64,
        range: f64,
    ) -> Self {
        let end = ActorTracePoint {
            position: start.position.ahead(angle_degrees, range),
            z: start.z + range * slope,
        };
        Self { start, end }
    }

    /// The place on the map of the path at `fraction` along it.
    fn position_at(self, fraction: f64) -> MapPoint {
        let (from, to) = (self.start.position, self.end.position);
        MapPoint {
            x: from.x + (to.x - from.x) * fraction,
            y: from.y + (to.y - from.y) * fraction,
        }
    }

    /// The height of the path at `fraction` along it.
    pub(super) fn z_at(self, fraction: f64) -> f64 {
        self.start.z + (self.end.z - self.start.z) * fraction
    }

    /// The point `distance` units short of `fraction` along the path, and
    /// its height.
    pub(super) fn point_before(
        self,
        fraction: f64,
        distance: f64,
    ) -> (MapPoint, f64) {
        let (start, end) = (self.start, self.end);
        let length = (end.position.x - start.position.x)
            .hypot(end.position.y - start.position.y);
        let fraction = fraction - distance / length;
        let lerp = |from: f64, to: f64| from + (to - from) * fraction;
        (
            MapPoint {
                x: lerp(start.position.x, end.position.x),
                y: lerp(start.position.y, end.position.y),
            },
            lerp(start.z, end.z),
        )
    }
}

/// Where a bullet's path stops short of its full range.
#[derive(Clone, Copy, Debug)]
pub(super) struct WallHit {
    /// Fraction along the bullet's path.
    pub(super) fraction: f64,
    pub(super) stop: ShotStop,
    /// The sector the bullet was in when it stopped.
    pub(super) sector: Option<RuntimeSectorId>,
}

/// What a bullet stops at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ShotStop {
    /// A wall of this line.
    Wall(usize),
    Floor,
    /// A ceiling, which leaves no puff when it is sky.
    Ceiling {
        sky: bool,
    },
}

/// Melee damage: a random multiple of `multiplier`, from 1 to `sides` times.
#[derive(Clone, Copy)]
struct MeleeDamage {
    sides: u8,
    multiplier: u16,
}

/// Chance out of 256 that a monster holds its missile attack at `distance`:
/// the distance less 64, less 128 more without a melee attack, up to 200.
/// `flags` can halve the distance, lower the limit to 160 or have it always
/// hold when near or far: then it is `None`. Source: `P_CheckMissileRange`.
fn hold_fire_chance(
    distance: f64,
    has_melee: bool,
    flags: Mbf21Flags,
) -> Option<f64> {
    let bias = if has_melee { 64.0 } else { 192.0 };
    let mut chance = (distance - bias).floor();
    if flags.has(Mbf21Flag::LongMelee) && chance < LONG_MELEE_RANGE
        || flags.has(Mbf21Flag::ShortMissileRange)
            && chance > SHORT_MISSILE_RANGE
    {
        return None;
    }
    if flags.has(Mbf21Flag::RangeHalf) {
        chance = (chance / 2.0).floor();
    }
    let often = flags.has(Mbf21Flag::HigherMissileChance);
    Some(chance.min(if often { 160.0 } else { 200.0 }))
}

/// Angle from `from` to `to` in degrees, `0..360`.
pub(super) fn angle_between(from: MapPoint, to: MapPoint) -> f64 {
    (to.y - from.y).atan2(to.x - from.x).to_degrees().rem_euclid(360.0)
}

#[cfg(test)]
mod tests;
