//! One world tic: the player, the monsters, then everything that moves.

use redlink_definitions::{SoundEffect, actors::WeaponType};

use crate::actors::CustomShooter;
use crate::level::{RuntimeLevel, SightBody};
use crate::movers::SectorMovers;
use crate::player::{PlayerBody, WeaponAttack};
use crate::specials::ExitKind;

/// Damage past the player's health that gibs a voodoo doll: the spawn health.
/// Source: `P_KillMobj`.
const GIB_OVERKILL: u16 = 100;

impl SectorMovers {
    /// Runs one world tic: the player's weapon and sector, the monsters,
    /// the movers, the lights and the switches.
    pub(crate) fn tic(
        &mut self,
        level: &mut RuntimeLevel,
        mut player: Option<&mut PlayerBody>,
    ) {
        self.begin_tic(level);
        if let Some(player) = player.as_deref_mut() {
            self.player_tic(level, player);
        }
        let target = player.as_deref().filter(|player| player.is_alive());
        let target = target.map(PlayerBody::sight_body);
        self.warn_monsters(level);
        level.step_actors(target);
        self.run_monster_actions(level, target);
        self.run_doll_crossings(level, player.as_deref());
        hit_player(level, player.as_deref_mut());
        // Scrollers come before the planes they watch, as the level starts
        // them before any other mover, and the pushers after them.
        self.scroll(level, player.as_deref_mut());
        self.push_bodies(level, player.as_deref_mut());
        self.move_planes(level, player.as_deref_mut());
        hit_player_through_dolls(level, player.as_deref_mut());
        emit_player_damage_sound(level, player);
        self.finish_tic(level);
    }

    fn player_tic(
        &mut self,
        level: &mut RuntimeLevel,
        player: &mut PlayerBody,
    ) {
        player.fade_flashes();
        if player.sector_tic(level) {
            self.request_exit(ExitKind::Normal);
        }
        self.fire_weapon(level, player);
        level.set_player_angle_degrees(player.yaw_radians().to_degrees());
        level.set_player_shadow(
            player.inventory().powers().invisibility_tics() > 0,
        );
    }

    /// Steps the player's weapon, alerts monsters that hear it start an
    /// attack and fires its attacks; lines the shots hit run their gun
    /// activation.
    fn fire_weapon(
        &mut self,
        level: &mut RuntimeLevel,
        player: &mut PlayerBody,
    ) {
        let level_tics = level.level_tics();
        let attacks = player.step_weapon(level_tics, level.random_mut());
        if let Some(sound) = player.take_weapon_sound() {
            level.emit_player_sound(sound);
        }
        if player.take_weapon_noise() {
            level.noise_alert(player.position());
        }
        level.set_player_weapon(player.inventory().weapon_flags());
        for attack in attacks {
            resolve_attack(level, player, attack);
        }
        for line in level.take_shot_lines() {
            self.shoot_line(level, line, Some(player));
        }
    }

    /// Starts what the monsters' deaths, states, uses, steps and shots of this tic
    /// activated.
    fn run_monster_actions(
        &mut self,
        level: &mut RuntimeLevel,
        player: Option<SightBody>,
    ) {
        for effect in level.take_boss_death_effects() {
            self.start_boss_death(level, effect);
        }
        for (id, effect) in level.take_line_effects() {
            self.run_line_effect(level, id, effect, player);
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
}

/// Does what `attack` of the player's weapon does in the level.
fn resolve_attack(
    level: &mut RuntimeLevel,
    player: &mut PlayerBody,
    attack: WeaponAttack,
) {
    let shooter = player.sight_body();
    let angle = player.yaw_radians().to_degrees();
    let aim = (angle, player.aim_slope());
    match attack {
        WeaponAttack::GunShots { count, accurate } => {
            let sound =
                if player.inventory().ready_weapon() == WeaponType::Shotgun {
                    SoundEffect::Shotgun
                } else {
                    SoundEffect::Pistol
                };
            level.emit_player_sound(sound);
            level.fire_player_bullets(shooter, aim, count, accurate);
        }
        WeaponAttack::SuperShotgunBlast => {
            level.emit_player_sound(SoundEffect::SuperShotgun);
            level.fire_super_shotgun(shooter, aim);
        }
        WeaponAttack::Punch { berserk } => {
            if let Some(facing) = level.player_punch(shooter, angle, berserk) {
                level.emit_player_sound(SoundEffect::Punch);
                player.set_yaw_radians(facing.to_radians());
            }
        }
        WeaponAttack::Saw => {
            if let Some(facing) = level.player_saw(shooter, angle) {
                player.set_yaw_radians(facing.to_radians());
                player.lunge();
                level.emit_player_sound(SoundEffect::SawHit);
            } else {
                level.emit_player_sound(SoundEffect::SawMiss);
            }
        }
        WeaponAttack::Missile { class } => {
            level.fire_player_missile(shooter, aim, class);
        }
        WeaponAttack::Custom { action, arguments } => {
            let berserk = player.inventory().powers().berserk();
            let by = CustomShooter { body: shooter, aim, berserk };
            let facing = level.custom_player_attack(by, action, arguments);
            if let Some(facing) = facing {
                player.set_yaw_radians(facing.to_radians());
            }
        }
    }
}

/// Applies the monsters' hits of this tic to the player.
fn hit_player(level: &mut RuntimeLevel, player: Option<&mut PlayerBody>) {
    let hits = level.take_player_hits();
    let Some(player) = player else { return };
    for hit in hits {
        if player.is_alive() {
            let health = player.inventory().health();
            if hit.thrusts {
                let body = player.sight_body();
                player.thrust(level.player_thrust(hit, body, health));
            }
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
