//! One world tic: the player, the monsters, then everything that moves.

use redlink_definitions::actors::BossDeathEffect;

use super::door::DoorStatus;
use super::occupants::MoverOccupant;
use super::{ExitKind, FloorAction, LineActivator, SectorMovers, doom, floor};
use crate::level::{RuntimeLevel, SightBody};
use crate::player::{PlayerBody, WeaponAttack};

impl SectorMovers {
    /// Starts what the death of a map's last boss does.
    pub(super) fn start_boss_death(
        &mut self,
        level: &mut RuntimeLevel,
        effect: BossDeathEffect,
    ) {
        match effect {
            BossDeathEffect::LowerFloorToLowest { tag } => {
                self.start_floors_by_tag(
                    level,
                    i32::from(tag),
                    FloorAction::LowerToLowest,
                );
            }
            BossDeathEffect::RaiseFloorByLowerTexture { tag } => {
                self.start_floors_by_tag(
                    level,
                    i32::from(tag),
                    FloorAction::RaiseByLowerTexture,
                );
            }
            BossDeathEffect::OpenDoor { tag } => {
                self.start_doors_by_tag(
                    level,
                    i32::from(tag),
                    doom::keen_death_door(),
                );
            }
            BossDeathEffect::BlazeOpenDoor { tag } => {
                self.start_doors_by_tag(
                    level,
                    i32::from(tag),
                    doom::boss_death_door(),
                );
            }
            BossDeathEffect::ExitLevel => {
                self.exit.get_or_insert(ExitKind::Normal);
            }
        }
    }

    /// Advances movers and light effects by the fixed steps that fit in
    /// `elapsed_seconds`.
    ///
    /// The occupant can stop a closing door or be carried by a moving floor.
    pub fn advance(
        &mut self,
        level: &mut RuntimeLevel,
        body: Option<&mut PlayerBody>,
        elapsed_seconds: f64,
    ) {
        self.advance_with_occupant(level, body, elapsed_seconds);
    }

    fn advance_with_occupant<O: MoverOccupant>(
        &mut self,
        level: &mut RuntimeLevel,
        mut occupant: Option<&mut O>,
        elapsed_seconds: f64,
    ) {
        let rate = self.clock.rate();
        for _ in 0..self.clock.advance(elapsed_seconds) {
            self.previous_planes.clear();
            self.previous_planes.extend(
                level
                    .sectors()
                    .map(|sector| [sector.floor_height, sector.ceiling_height]),
            );
            if let Some(occupant) = occupant.as_deref_mut() {
                occupant.fade_flashes();
                if occupant.sector_tic(level) {
                    self.exit.get_or_insert(ExitKind::Normal);
                }
                self.fire_weapon(level, occupant);
            }
            let player = occupant
                .as_deref()
                .filter(|occupant| occupant.is_alive())
                .map(|occupant| SightBody {
                    position: occupant.position(),
                    feet_z: occupant.feet_z(),
                    height: occupant.standing_height(),
                });
            if let Some(occupant) = occupant.as_deref() {
                level.set_player_angle_degrees(occupant.angle_degrees());
                level.set_player_shadow(occupant.is_invisible());
            }
            level.step_actors(player);
            for effect in level.take_boss_death_effects() {
                self.start_boss_death(level, effect);
            }
            for line in level.take_monster_line_uses() {
                self.open_door_for_monster(level, line);
            }
            for crossing in level.take_monster_line_crossings() {
                self.cross_line_by(level, crossing, LineActivator::Monster);
            }
            for line in level.take_monster_shot_lines() {
                self.shoot_line(level, line, LineActivator::Monster);
            }
            for hit in level.take_player_hits() {
                let Some(occupant) = occupant.as_deref_mut() else { continue };
                if occupant.is_alive() {
                    let body = SightBody {
                        position: occupant.position(),
                        feet_z: occupant.feet_z(),
                        height: occupant.standing_height(),
                    };
                    let push =
                        level.player_thrust(hit, body, occupant.health());
                    occupant.thrust(push);
                    if let Some(rise) = hit.rise {
                        occupant.launch(rise);
                    }
                }
                occupant.take_damage(hit.damage, Some(hit.attacker));
            }
            self.doors.retain(|&sector, door| {
                door.step(level, sector, occupant.as_deref(), rate)
                    == DoorStatus::Active
            });
            self.ceilings.retain(|&sector, mover| {
                mover.step(level, sector, occupant.as_deref_mut(), rate)
            });
            self.floors.retain(|&sector, mover| {
                mover.step(level, sector, occupant.as_deref_mut(), rate)
                    != floor::PlaneStepResult::Arrived
            });
            self.platforms.retain(|&sector, mover| {
                mover.step(level, sector, occupant.as_deref_mut(), rate)
            });
            let moved: Vec<_> = level
                .sectors()
                .enumerate()
                .filter(|&(index, sector)| {
                    self.previous_planes.get(index)
                        != Some(&[sector.floor_height, sector.ceiling_height])
                })
                .filter_map(|(index, _)| level.sector_id(index))
                .collect();
            level.crush_corpses(&moved);
            self.lights.step(level, rate);
            self.switches.step();
            self.steps = self.steps.saturating_add(1);
        }
    }

    /// Steps the occupant's weapon, alerts monsters that hear it start an
    /// attack and fires the attack; lines the shot hits run their gun
    /// activation.
    fn fire_weapon<O: MoverOccupant>(
        &mut self,
        level: &mut RuntimeLevel,
        occupant: &mut O,
    ) {
        let level_tics = level.level_tics();
        let attack = occupant.step_weapon(level_tics, level.random_mut());
        if occupant.take_weapon_noise() {
            level.noise_alert(occupant.position());
        }
        let shooter = SightBody {
            position: occupant.position(),
            feet_z: occupant.feet_z(),
            height: occupant.standing_height(),
        };
        let angle = occupant.angle_degrees();
        let aim = (angle, occupant.aim_slope());
        match attack {
            Some(WeaponAttack::GunShots { count, accurate }) => {
                level.fire_player_bullets(shooter, aim, count, accurate);
            }
            Some(WeaponAttack::SuperShotgunBlast) => {
                level.fire_super_shotgun(shooter, aim);
            }
            Some(WeaponAttack::Punch { berserk }) => {
                if let Some(facing) =
                    level.player_punch(shooter, angle, berserk)
                {
                    occupant.set_angle_degrees(facing);
                }
            }
            Some(WeaponAttack::Saw) => {
                if let Some(facing) = level.player_saw(shooter, angle) {
                    occupant.set_angle_degrees(facing);
                    occupant.lunge();
                }
            }
            Some(WeaponAttack::Missile { class }) => {
                level.fire_player_missile(shooter, aim, class);
            }
            None => {}
        }
        for line in level.take_shot_lines() {
            self.shoot_line(level, line, LineActivator::Player);
        }
    }
}
