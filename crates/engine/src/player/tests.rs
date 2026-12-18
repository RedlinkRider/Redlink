use redlink_definitions::actors::StateLabel;

use super::position::BLOCKING_LINE;
use super::*;
use crate::BeholdPower;

mod damage;
mod movement;
mod pickups;
mod slide;
mod substep;
mod view;

#[test]
fn spawn_errors_keep_their_type_when_propagated() {
    fn propagate(
        error: PlayerSpawnError,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Err(error)?
    }
    for error in [
        PlayerSpawnError::MissingStart,
        PlayerSpawnError::OutsideLevel,
        PlayerSpawnError::InsufficientClearance,
    ] {
        let reported = propagate(error).unwrap_err();
        assert_eq!(reported.downcast_ref::<PlayerSpawnError>(), Some(&error));
        assert_ne!(reported.to_string(), format!("{error:?}"));
    }
}

type Line = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);
fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn level(lines: &[Line]) -> RuntimeLevel {
    RuntimeLevel::test_level(&[(0., 128.)], lines, p(0., 0.))
}

fn levels(sectors: &[(f64, f64)], lines: &[Line]) -> RuntimeLevel {
    RuntimeLevel::test_level(sectors, lines, p(0., 0.))
}

fn wall(x: f64) -> Line {
    (p(x, -100.), p(x, 100.), Some(0), None, 0)
}

impl PlayerBody {
    /// Runs `tics` tics of `command` on a lone body, as a world runs them:
    /// the frame's turn and aim once, then each tic's move.
    pub(crate) fn run_tics(
        &mut self,
        mut level: &RuntimeLevel,
        command: PlayerCommand,
        tics: u32,
    ) {
        let Some(command) = self.frame_input(command) else { return };
        for _ in 0..tics {
            let mut moved = |_: &mut &RuntimeLevel, _: &mut Self, _| {
                std::ops::ControlFlow::Continue(())
            };
            if self.tic_move(&mut level, command, &mut moved).is_break() {
                break;
            }
        }
        self.blocked_moves = super::slide::BlockedMoves::default();
    }

    /// [`Self::run_tics`] with the items each tic collects and the special
    /// lines it crosses, as a world runs them.
    pub(crate) fn run_tics_with_crossings(
        &mut self,
        level: &mut RuntimeLevel,
        command: PlayerCommand,
        tics: u32,
        mut on_crossing: impl FnMut(
            &mut RuntimeLevel,
            &mut Self,
            crate::LineCrossing,
        ) -> std::ops::ControlFlow<()>,
    ) -> Vec<redlink_definitions::GameMessage> {
        let command = self.frame_input(command);
        if tics == 0 {
            return self.tic_with_items(level, None, &mut on_crossing);
        }
        let mut messages = Vec::new();
        for _ in 0..tics {
            messages.extend(self.tic_with_items(
                level,
                command,
                &mut on_crossing,
            ));
        }
        messages
    }
}

#[test]
fn spawn_rejects_insufficient_opening() {
    let line = (p(0., -100.), p(0., 100.), Some(0), Some(1), 0);
    assert_eq!(
        PlayerBody::spawn(&levels(&[(0., 128.), (0., 55.)], &[line])),
        Err(PlayerSpawnError::InsufficientClearance)
    );
}

#[test]
fn spawn_rejects_one_sided_and_explicitly_blocking_boundaries() {
    assert_eq!(
        PlayerBody::spawn(&level(&[(
            p(0., -100.),
            p(0., 100.),
            Some(0),
            None,
            0
        )])),
        Err(PlayerSpawnError::InsufficientClearance)
    );
    assert_eq!(
        PlayerBody::spawn(&level(&[(
            p(0., -100.),
            p(0., 100.),
            Some(0),
            Some(0),
            BLOCKING_LINE,
        )])),
        Err(PlayerSpawnError::InsufficientClearance)
    );
}

#[test]
fn keys_stay_behind_when_the_player_leaves_a_level() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.give_all_weapons(true);
    let next =
        PlayerBody::spawn_with_inventory(&map, body.inventory_for_next_level())
            .unwrap();

    assert_eq!(body.keys, PlayerKeys::ALL);
    assert_eq!(next.keys, PlayerKeys::default());
    assert_eq!(next.inventory().armor(), body.inventory().armor());
}

#[test]
fn a_weapon_change_under_way_ends_with_the_level() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.select_weapon_slot(1);
    assert_eq!(body.inventory().pending_weapon(), Some(WeaponType::Fist));

    let next =
        PlayerBody::spawn_with_inventory(&map, body.inventory_for_next_level())
            .unwrap();
    assert_eq!(next.inventory().ready_weapon(), WeaponType::Pistol);
    assert_eq!(next.inventory().pending_weapon(), None);
}

#[test]
fn held_attack_fires_the_pistol_on_world_tics() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    let mut run_tics = |body: &mut PlayerBody, tics: u32| {
        for _ in 0..tics {
            movers.tic(&mut map, Some(body));
        }
    };
    body.hold_attack(true);
    run_tics(&mut body, 21);
    assert_eq!(body.inventory().ammo(AmmoType::Bullets), 49);
    body.hold_attack(false);
    run_tics(&mut body, 35);
    assert_eq!(body.inventory().ammo(AmmoType::Bullets), 49);
    assert!(body.weapon().is_some_and(|weapon| weapon.flash().is_none()));
}

#[test]
fn pistol_bullets_fired_on_world_tics_damage_the_monster_ahead() {
    let mut map = level(&[]);
    let zombieman = map.add_test_monster(p(200., 0.), 3004);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    body.hold_attack(true);
    for _ in 0..21 {
        movers.tic(&mut map, Some(&mut body));
    }
    let health = map.actor(zombieman).unwrap().health();
    assert!([5, 10, 15].contains(&(20 - health)), "{health}");
}

#[test]
fn firing_wakes_a_monster_that_faces_away_from_the_player() {
    let mut map = level(&[]);
    let zombieman = map.add_test_monster(p(200., 100.), 3004);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    let label = |map: &RuntimeLevel| {
        map.actor(zombieman).unwrap().state().unwrap().label()
    };
    for _ in 0..35 {
        movers.tic(&mut map, Some(&mut body));
    }
    assert_eq!(label(&map), StateLabel::Spawn);
    body.hold_attack(true);
    for _ in 0..35 {
        movers.tic(&mut map, Some(&mut body));
    }
    assert_ne!(label(&map), StateLabel::Spawn);
}

#[test]
fn choppers_give_the_chainsaw_and_a_single_tic_of_invulnerability() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.give_choppers();
    assert!(body.inventory().owns_weapon(WeaponType::Chainsaw));
    assert_eq!(body.inventory().powers().invulnerability_tics(), 1);
}

#[test]
fn idbehold_gives_a_power_then_leaves_it_a_tic() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.toggle_power(BeholdPower::LightAmplification);
    assert_eq!(body.inventory().powers().light_amplification_tics(), 120 * 35);
    body.toggle_power(BeholdPower::LightAmplification);
    assert_eq!(body.inventory().powers().light_amplification_tics(), 1);
    body.inventory.health = 40;
    body.toggle_power(BeholdPower::Strength);
    assert!(body.inventory().powers().berserk());
    assert_eq!(body.inventory().health(), 100);
    assert_eq!(body.inventory().ready_weapon(), WeaponType::Pistol);
    body.toggle_power(BeholdPower::Strength);
    assert!(!body.inventory().powers().berserk());
    body.toggle_power(BeholdPower::ComputerMap);
    body.toggle_power(BeholdPower::ComputerMap);
    assert!(body.inventory().powers().computer_map());
}
