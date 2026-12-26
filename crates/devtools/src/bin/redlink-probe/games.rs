//! Scripted games: a seeded player walks, turns, uses, fires and hunts on
//! every map, and each tic's state is digested.

use std::f64::consts::{PI, TAU};

use redlink_definitions::CompatibilityFlags;
use redlink_engine::{
    LevelOptions, MapPoint, PlayerBody, PlayerCommand, RuntimeLevel, SightBody,
    SimulationRate, SkillLevel, World,
};

use super::digest::Digest;
use super::{Game, Probe};

/// Maps with more monsters than this play a third as long.
const CROWDED_MONSTERS: u32 = 5000;

/// A seeded stream of numbers for the scripted player, apart from the
/// game's own random numbers.
struct Script(u64);

impl Script {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    /// A number from -1 to 1 in steps of a thousandth.
    fn unit(&mut self) -> f64 {
        let step = u32::try_from(self.below(2001)).unwrap_or(0);
        (f64::from(step) - 1000.0) / 1000.0
    }

    /// One of `choices`; none, and no draw, when there is none.
    fn pick<T: Copy>(&mut self, choices: &[T]) -> Option<T> {
        if choices.is_empty() {
            return None;
        }
        let count = u64::try_from(choices.len()).unwrap_or(u64::MAX);
        let index = usize::try_from(self.below(count)).unwrap_or(0);
        choices.get(index).copied()
    }

    /// Now and then, new movement for the held command.
    fn change_movement(&mut self, held: &mut PlayerCommand) {
        if self.below(12) != 0 {
            return;
        }
        *held = PlayerCommand {
            forward: self.pick(&[1.0, 1.0, 0.6, 0.0, -0.5]).unwrap_or_default(),
            strafe: self.pick(&[0.0, 0.0, 1.0, -1.0]).unwrap_or_default(),
            yaw_delta_radians: self.unit() * 0.12,
            pitch_radians: self.unit() * 0.1,
            ..PlayerCommand::default()
        };
    }
}

/// Four games on each map of `wad`: ultra-violence; every compatibility
/// switch flipped in god mode; nightmare, fast and respawning, armed; and
/// the easiest skill with ghost monsters.
pub(super) fn games(probe: &Probe, game: &Game, wad: &str) -> String {
    let mut text = String::new();
    for (index, &map) in game.maps.iter().enumerate() {
        let normal = LevelOptions {
            skill: SkillLevel::from_number(4),
            ..LevelOptions::default()
        };
        let base = match game.load(map, normal) {
            Ok(loaded) => loaded,
            Err(error) => {
                text.push_str(&format!("{wad} {map:?}: {error}\n"));
                continue;
            }
        };
        let name = map.as_str();
        text.push_str(&format!(
            "{wad} {name}: profile {:?}\n",
            base.level.profile()
        ));
        let tics = if probe.quick {
            200
        } else if base.level.kill_totals().1 > CROWDED_MONSTERS {
            350
        } else {
            1050
        };
        let seed = u64::try_from(index).unwrap_or(0) * 31;
        let session = Session { tics, god: false, armed: false };
        text.push_str(&session.play(
            &format!("{name} A uv"),
            base.level.clone(),
            seed + 1,
        ));
        let flipped = flipped_switches(&base.level);
        let session = Session { tics, god: true, armed: false };
        text.push_str(&session.play(
            &format!("{name} C flipped"),
            flipped,
            seed + 3,
        ));
        if probe.quick && index > 0 {
            continue;
        }
        let nightmare = LevelOptions {
            skill: SkillLevel::from_number(5),
            fast: true,
            respawn: true,
            no_monsters: false,
        };
        match game.load(map, nightmare) {
            Ok(loaded) => {
                let session = Session { tics, god: true, armed: true };
                text.push_str(&session.play(
                    &format!("{name} B nightmare"),
                    loaded.level,
                    seed + 2,
                ));
            }
            Err(error) => text.push_str(&format!("{error}\n")),
        }
        let mut ghosts = base.level;
        ghosts.set_ghost_monsters(true);
        ghosts.start_new_game(SkillLevel::from_number(1));
        let session = Session { tics: tics / 2, god: false, armed: true };
        text.push_str(&session.play(
            &format!("{name} D itytd ghosts"),
            ghosts,
            seed + 4,
        ));
    }
    text
}

/// `level` with every compatibility switch the other way, started anew on
/// the second skill.
fn flipped_switches(level: &RuntimeLevel) -> RuntimeLevel {
    let mut flipped = level.clone();
    let flags = flipped.profile().flags;
    flipped.set_compatibility_flags(CompatibilityFlags {
        hitscan_thing_diagonal: !flags.hitscan_thing_diagonal,
        blockmap_hitscan_miss: !flags.blockmap_hitscan_miss,
        blocklink_misses: !flags.blocklink_misses,
        infinitely_tall_things: !flags.infinitely_tall_things,
        classic_wall_sliding: !flags.classic_wall_sliding,
        sky_unaffected_by_invulnerability: !flags
            .sky_unaffected_by_invulnerability,
        nightmare_refuses_cheats: !flags.nightmare_refuses_cheats,
        positive_moves_split_only: !flags.positive_moves_split_only,
        monsters_telefrag_on_map30: !flags.monsters_telefrag_on_map30,
        slide_traces_whole_lines: !flags.slide_traces_whole_lines,
        corpses_slide_off_steps: !flags.corpses_slide_off_steps,
        shots_pass_through_planes: !flags.shots_pass_through_planes,
        hall_of_mirrors: !flags.hall_of_mirrors,
        lost_soul_limit: !flags.lost_soul_limit,
        sounds_cut_on_removal: !flags.sounds_cut_on_removal,
    });
    flipped.start_new_game(SkillLevel::from_number(2));
    flipped
}

/// How one scripted game is played.
#[derive(Clone, Copy)]
struct Session {
    tics: u32,
    /// God mode, and a hop next to a living monster every four seconds.
    god: bool,
    armed: bool,
}

impl Session {
    /// Plays `level` and returns its summary: random draws, digests of
    /// every tic and of the outcomes, exits, kills, a short digest every
    /// 100 tics and a deep one every 350.
    fn play(self, name: &str, level: RuntimeLevel, seed: u64) -> String {
        let step = SimulationRate::DEFAULT.step_seconds();
        let mut body = match PlayerBody::spawn(&level) {
            Ok(body) => body,
            Err(error) => return format!("{name}: no spawn {error:?}\n"),
        };
        if self.god {
            body.toggle_god_mode();
        }
        if self.armed {
            body.give_all_weapons(true);
        }
        let mut world = World::new(level, body);
        let first_draw = world.level().random_draws();
        let mut script = Script::new(seed);
        let mut command = PlayerCommand::default();
        let mut total = Digest::new();
        let mut outcomes = Digest::new();
        let mut marks = Vec::new();
        let mut exits = Vec::new();
        for tic in 0..self.tics {
            script.change_movement(&mut command);
            if script.below(40) == 0 {
                let body = world.body_mut();
                body.hold_attack(!body.attack_held());
            }
            if self.god && tic % 140 == 70 {
                hop_to_a_monster(&mut world, &mut script);
            }
            if (tic / 140) % 2 == 1
                && world.body().is_alive()
                && hunt(world.level(), world.body(), &mut command)
            {
                world.body_mut().hold_attack(true);
            }
            if script.below(90) == 0 {
                let slot = u8::try_from(script.below(7)).unwrap_or(0);
                world.body_mut().select_weapon_slot(1 + slot);
            }
            let use_line = script.below(25) == 0;
            let outcome = world.advance(command, use_line, step);
            outcomes.outcome(&outcome);
            if let Some(exit) = outcome.exit_request {
                exits.push(format!("{tic}:{exit:?}"));
            }
            let (level, movers, body) =
                (world.level(), world.movers(), world.body());
            let mut digest = Digest::new();
            digest.number(level.random_draws() - first_draw);
            digest.player(body);
            digest.level(level);
            digest.movers(level, movers);
            total.number(digest.value());
            if tic % 100 == 99 {
                marks.push(format!("{:04x}", total.value() & 0xffff));
            }
            if tic % 350 == 349 {
                marks.push(map_parts(level));
            }
        }
        let level = world.level();
        format!(
            "{name}: draws {} total {:016x} outcomes {:016x} exits [{}] \
             kills {:?}\n    {}\n    {}\n",
            level.random_draws() - first_draw,
            total.value(),
            outcomes.value(),
            exits.join(" "),
            level.kill_totals(),
            marks.join(" "),
            map_parts(level)
        )
    }
}

fn map_parts(level: &RuntimeLevel) -> String {
    let mut digest = Digest::new();
    digest.map_parts(level);
    format!("map {:016x}", digest.value())
}

/// Moves the player next to a random living monster, trying four sides
/// and a diagonal.
fn hop_to_a_monster(world: &mut World, script: &mut Script) {
    let alive: Vec<MapPoint> = world
        .level()
        .actors()
        .filter(|actor| actor.is_alive() && actor.is_shootable())
        .map(|actor| actor.position())
        .collect();
    let Some(monster) = script.pick(&alive) else { return };
    for (dx, dy) in
        [(96.0, 0.0), (-96.0, 0.0), (0.0, 96.0), (0.0, -96.0), (160.0, 160.0)]
    {
        let angle = u16::try_from(script.below(360)).unwrap_or(0);
        let spot = MapPoint { x: monster.x + dx, y: monster.y + dy };
        if world.teleport_player(spot, angle) {
            break;
        }
    }
}

/// The nearest living monster in sight within 1500 units.
fn nearest_target(level: &RuntimeLevel, body: &PlayerBody) -> Option<MapPoint> {
    let me = SightBody {
        position: body.position(),
        feet_z: body.feet_z(),
        height: 56.0,
    };
    level
        .actors()
        .filter(|actor| actor.is_alive() && actor.is_shootable())
        .map(|actor| {
            let position = actor.position();
            let distance =
                (position.x - me.position.x).hypot(position.y - me.position.y);
            (position, distance, actor)
        })
        .filter(|(_, distance, _)| *distance < 1500.0)
        .filter(|(_, _, actor)| {
            level.check_sight(
                me,
                SightBody {
                    position: actor.position(),
                    feet_z: actor.feet_z(),
                    height: actor.height(),
                },
            )
        })
        .min_by(|first, second| first.1.total_cmp(&second.1))
        .map(|(position, _, _)| position)
}

/// Turns to face the nearest monster in sight and stops walking. False
/// when there is none.
fn hunt(
    level: &RuntimeLevel,
    body: &PlayerBody,
    command: &mut PlayerCommand,
) -> bool {
    let Some(target) = nearest_target(level, body) else { return false };
    let position = body.position();
    let wanted = (target.y - position.y).atan2(target.x - position.x);
    command.yaw_delta_radians =
        (wanted - body.yaw_radians() + PI).rem_euclid(TAU) - PI;
    command.forward = 0.0;
    true
}
