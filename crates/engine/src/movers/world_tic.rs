//! One world tic: the player, the monsters, then everything that moves.

use redlink_definitions::actors::BossDeathEffect;

use super::door::DoorStatus;
use super::floor::PlaneStepResult;
use super::{SectorMovers, plane_heights, stone_move_tic};
use crate::level::{RuntimeLevel, RuntimeSectorId, SightBody};
use crate::player::{PlayerBody, WeaponAttack};
use crate::specials::{ExitKind, FloorAction, FloorTarget, doom};
use redlink_definitions::{SoundEffect, actors::WeaponType};

/// Damage past the player's health that gibs a voodoo doll: the spawn health.
/// Source: `P_KillMobj`.
const GIB_OVERKILL: u16 = 100;

impl SectorMovers {
    /// Advances the clock by `elapsed_seconds` and returns the whole tics now
    /// due, for a caller that runs them itself.
    pub(crate) fn due_tics(&mut self, elapsed_seconds: f64) -> u32 {
        self.clock.advance(elapsed_seconds)
    }

    /// Runs one world tic: the player's weapon and sector, the monsters,
    /// the movers, the lights and the switches.
    pub(crate) fn tic(
        &mut self,
        level: &mut RuntimeLevel,
        mut player: Option<&mut PlayerBody>,
    ) {
        self.previous_planes.clear();
        self.previous_planes.extend(level.sectors().map(plane_heights));
        if let Some(player) = player.as_deref_mut() {
            self.player_tic(level, player);
        }
        let target = player.as_deref().filter(|player| player.is_alive());
        let target = target.map(PlayerBody::sight_body);
        level.step_actors(target);
        self.run_monster_actions(level, target);
        self.run_doll_crossings(level, player.as_deref());
        hit_player(level, player.as_deref_mut());
        self.move_planes(level, player.as_deref_mut());
        hit_player_through_dolls(level, player.as_deref_mut());
        emit_player_damage_sound(level, player);
        self.lights.step(level, self.clock.rate());
        self.switches.step(|line| {
            super::activation::emit_switch_sound(
                level,
                line,
                SoundEffect::Switch,
            );
        });
        self.steps = self.steps.saturating_add(1);
    }

    fn player_tic(
        &mut self,
        level: &mut RuntimeLevel,
        player: &mut PlayerBody,
    ) {
        player.fade_flashes();
        if player.sector_tic(level) {
            self.exit.get_or_insert(ExitKind::Normal);
        }
        self.fire_weapon(level, player);
        level.set_player_angle_degrees(player.yaw_radians().to_degrees());
        level.set_player_shadow(
            player.inventory().powers().invisibility_tics() > 0,
        );
    }

    /// Steps the player's weapon, alerts monsters that hear it start an
    /// attack and fires the attack; lines the shot hits run their gun
    /// activation.
    fn fire_weapon(
        &mut self,
        level: &mut RuntimeLevel,
        player: &mut PlayerBody,
    ) {
        let level_tics = level.level_tics();
        let attack = player.step_weapon(level_tics, level.random_mut());
        if let Some(sound) = player.take_weapon_sound() {
            level.emit_player_sound(sound);
        }
        if player.take_weapon_noise() {
            level.noise_alert(player.position());
        }
        let shooter = player.sight_body();
        let angle = player.yaw_radians().to_degrees();
        let aim = (angle, player.aim_slope());
        match attack {
            Some(WeaponAttack::GunShots { count, accurate }) => {
                let sound = if player.inventory().ready_weapon()
                    == WeaponType::Shotgun
                {
                    SoundEffect::Shotgun
                } else {
                    SoundEffect::Pistol
                };
                level.emit_player_sound(sound);
                level.fire_player_bullets(shooter, aim, count, accurate);
            }
            Some(WeaponAttack::SuperShotgunBlast) => {
                level.emit_player_sound(SoundEffect::SuperShotgun);
                level.fire_super_shotgun(shooter, aim);
            }
            Some(WeaponAttack::Punch { berserk }) => {
                if let Some(facing) =
                    level.player_punch(shooter, angle, berserk)
                {
                    level.emit_player_sound(SoundEffect::Punch);
                    player.set_yaw_radians(facing.to_radians());
                }
            }
            Some(WeaponAttack::Saw) => {
                if let Some(facing) = level.player_saw(shooter, angle) {
                    player.set_yaw_radians(facing.to_radians());
                    player.lunge();
                    level.emit_player_sound(SoundEffect::SawHit);
                } else {
                    level.emit_player_sound(SoundEffect::SawMiss);
                }
            }
            Some(WeaponAttack::Missile { class }) => {
                level.fire_player_missile(shooter, aim, class);
            }
            None => {}
        }
        for line in level.take_shot_lines() {
            self.shoot_line(level, line, Some(player));
        }
    }

    /// Starts what the monsters' deaths, uses, steps and shots of this tic
    /// activated.
    fn run_monster_actions(
        &mut self,
        level: &mut RuntimeLevel,
        player: Option<SightBody>,
    ) {
        for effect in level.take_boss_death_effects() {
            self.start_boss_death(level, effect);
        }
        for (monster, line) in level.take_monster_line_uses() {
            self.use_line_by_monster(level, monster, line, player);
        }
        for crossing in level.take_monster_line_crossings() {
            self.cross_line_by(level, crossing, None);
        }
        for line in level.take_monster_shot_lines() {
            self.shoot_line(level, line, None);
        }
    }

    /// Runs the lines voodoo dolls crossed this tic as if the player, with the
    /// player's keys, had crossed them.
    fn run_doll_crossings(
        &mut self,
        level: &mut RuntimeLevel,
        player: Option<&PlayerBody>,
    ) {
        let crossings = level.take_doll_line_crossings();
        if player.is_none() {
            return;
        }
        for crossing in crossings {
            self.cross_line_by(level, crossing, player);
        }
    }

    /// Starts what the death of a map's last boss does.
    pub(super) fn start_boss_death(
        &mut self,
        level: &mut RuntimeLevel,
        effect: BossDeathEffect,
    ) {
        match effect {
            BossDeathEffect::LowerFloorToLowest { tag } => {
                let action = FloorAction::lower(FloorTarget::LowestFloor);
                let sectors = level.tagged_sectors(tag.into()).collect();
                self.start_floors(level, sectors, None, action);
            }
            BossDeathEffect::RaiseFloorByLowerTexture { tag } => {
                let action = FloorAction::raise(FloorTarget::LowerTexture);
                let sectors = level.tagged_sectors(tag.into()).collect();
                self.start_floors(level, sectors, None, action);
            }
            BossDeathEffect::OpenDoor { tag } => {
                let action = doom::keen_death_door();
                self.start_doors_by_tag(level, tag.into(), action);
            }
            BossDeathEffect::BlazeOpenDoor { tag } => {
                let action = doom::boss_death_door();
                self.start_doors_by_tag(level, tag.into(), action);
            }
            BossDeathEffect::ExitLevel => {
                self.exit.get_or_insert(ExitKind::Normal);
            }
        }
    }

    /// Moves every door, ceiling, floor and platform, and forgets those that
    /// finished.
    fn move_planes(
        &mut self,
        level: &mut RuntimeLevel,
        mut player: Option<&mut PlayerBody>,
    ) {
        let rate = self.clock.rate();
        self.doors.retain(|&sector, door| {
            door.step(level, sector, player.as_deref(), rate)
                == DoorStatus::Active
        });
        self.ceilings.retain(|&sector, mover| {
            mover.step(level, sector, player.as_deref_mut(), rate)
        });
        self.floors.retain(|&sector, mover| {
            let result = mover.step(level, sector, player.as_deref_mut(), rate);
            sound_moving_floor(level, sector, result);
            result != PlaneStepResult::Arrived
        });
        self.stair_chains.retain_mut(|chain| {
            chain.still_builds(|step| self.floors.contains_key(&step))
        });
        self.platforms.retain(|&sector, mover| {
            mover.step(level, sector, player.as_deref_mut(), rate)
        });
        self.elevators.retain(|&sector, mover| {
            let result = mover.step(level, sector, player.as_deref_mut(), rate);
            sound_moving_floor(level, sector, result);
            result != PlaneStepResult::Arrived
        });
    }
}

/// Grinds as a floor or elevator moves and clanks as it arrives.
fn sound_moving_floor(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    result: PlaneStepResult,
) {
    if stone_move_tic(level) {
        level.emit_sector_sound(sector, SoundEffect::StoneMove);
    }
    if result == PlaneStepResult::Arrived {
        level.emit_sector_sound(sector, SoundEffect::PlatformStop);
    }
}

/// Applies the monsters' hits of this tic to the player.
fn hit_player(level: &mut RuntimeLevel, player: Option<&mut PlayerBody>) {
    let hits = level.take_player_hits();
    let Some(player) = player else { return };
    for hit in hits {
        if player.is_alive() {
            let health = player.inventory().health();
            player.thrust(level.player_thrust(
                hit,
                player.sight_body(),
                health,
            ));
            if let Some(rise) = hit.rise {
                player.launch(rise);
            }
        }
        player.apply_damage_from(hit.damage, Some(hit.attacker));
    }
}

/// Applies this tic's hits on voodoo dolls to the player.
fn hit_player_through_dolls(
    level: &mut RuntimeLevel,
    player: Option<&mut PlayerBody>,
) {
    let hits = level.take_doll_hits();
    let Some(player) = player else { return };
    for hit in hits {
        let health = player.inventory().health();
        if player.apply_damage_from(hit.damage, hit.attacker) > 0 {
            let overkill = hit.damage > health.saturating_add(GIB_OVERKILL);
            level.show_doll_hit(hit.doll, player.is_alive(), overkill);
        }
    }
}

/// Emits the player's damage sound due this tic, after every source of damage
/// this tic has run.
fn emit_player_damage_sound(
    level: &mut RuntimeLevel,
    player: Option<&mut PlayerBody>,
) {
    let sound = player.and_then(|player| player.take_damage_sound(level));
    if let Some(sound) = sound {
        level.emit_player_sound(sound);
    }
}
