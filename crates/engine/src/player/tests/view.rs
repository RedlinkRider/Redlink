//! The eye, palette and colormap.

use super::super::movement::FRICTION;
use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::SkillLevel;
use crate::things::DoomPickupKind;

#[test]
fn eye_stays_below_the_top_of_the_body() {
    let map = level(&[]);
    let body = PlayerBody::spawn(&map).unwrap();
    let (_, eye_z) = body.eye_position();
    assert_eq!(eye_z, body.feet_z() + 41.0);
    assert!(eye_z < body.feet_z() + PLAYER_HEIGHT);
}

#[test]
fn the_view_pose_lies_between_the_last_two_tics_and_leaves_the_mouse_alone() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let forward = PlayerCommand { forward: 1., ..Default::default() };
    b.run_tics(&map, forward, 3);
    let end = b.position;
    assert_eq!(b.view_pose(0.0).0, b.tic_start_position);
    b.run_tics(&map, forward, 0);
    let (half, _, _) = b.view_pose(0.5);
    let start = b.tic_start_position;
    assert!((half.x - (start.x + end.x) * 0.5).abs() < 1e-9);
    assert_eq!(b.position, end);
    let mouse = PlayerCommand { yaw_delta_radians: 0.25, ..Default::default() };
    let yaw = b.view_pose(0.5).2;
    b.run_tics(&map, mouse, 0);
    assert!((b.view_pose(0.5).2 - yaw - 0.25).abs() < 1e-9);
}

#[test]
fn only_the_players_own_moves_bob_the_view_under_boom_rules() {
    let bob = |rules: CompatLevel, command: PlayerCommand| {
        let mut map = level(&[wall(300.)]);
        map.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        let mut b = PlayerBody::spawn(&map).unwrap();
        for _ in 0..10 {
            b.thrust([1.0, 0.0]);
            b.run_tics(&map, command, 1);
        }
        b.bob
    };
    let still = PlayerCommand::default();
    let walking = PlayerCommand { forward: 0.5, ..still };
    assert!(bob(CompatLevel::Doom19, still) > 5.0);
    assert_eq!(bob(CompatLevel::Boom, still), 0.0);
    // Ten moves of 25, as if nothing pushed.
    let walked = bob(CompatLevel::Boom, walking);
    let kept = (1.0 - FRICTION.powi(10)) / (1.0 - FRICTION);
    assert!((walked - (kept * 25.0 / 32.0).powi(2) / 4.0).abs() < 1e-9);
}

#[test]
fn a_wall_stops_the_bob_of_a_player_walking_into_it() {
    for classic in [false, true] {
        let mut map = level(&[wall(40.)]);
        map.set_classic_wall_sliding(classic);
        let mut b = PlayerBody::spawn(&map).unwrap();
        let forward = PlayerCommand { forward: 1., ..Default::default() };
        b.run_tics(&map, forward, 35);
        assert!(b.own_velocity.x.abs() <= b.velocity.x.abs() + 1e-9);
    }
}

#[test]
fn a_teleport_is_not_interpolated_and_a_keyboard_turn_is() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let forward = PlayerCommand { forward: 1., ..Default::default() };
    b.run_tics(&map, forward, 5);
    assert!(b.teleport_to(&map, p(50., 0.), 90));
    assert_eq!(b.view_pose(0.5).0, p(50., 0.));
    for _ in 0..18 {
        b.run_tics(&map, PlayerCommand::default(), 1);
    }
    let turning = PlayerCommand {
        input: TicInput { turn_left: true, ..TicInput::default() },
        ..Default::default()
    };
    b.run_tics(&map, turning, 1);
    let (_, _, yaw) = b.view_pose(0.5);
    assert!((b.yaw_radians - yaw - b.tic_turn_radians * 0.5).abs() < 1e-9);
    assert!(b.tic_turn_radians > 0.0);
}

#[test]
fn a_hard_landing_squats_the_view_and_it_recovers_to_standing_height() {
    let mut map = level(&[]);
    let mut sounds = Vec::new();
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 100.0;
    b.grounded = false;
    let mut lowest = f64::MAX;
    for _ in 0..80 {
        b.tic_with_items(
            &mut map,
            Some(PlayerCommand::default()),
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );
        sounds.extend(map.take_sound_events().map(|event| event.effect));
        lowest = lowest.min(b.view_height);
    }
    assert!(lowest < PLAYER_EYE_HEIGHT - 4.0, "{lowest}");
    assert!(lowest >= PLAYER_EYE_HEIGHT / 2.0);
    assert_eq!(b.view_height, PLAYER_EYE_HEIGHT);
    assert_eq!(b.feet_z, 0.0);
    assert_eq!(sounds, [redlink_definitions::SoundEffect::Grunt]);

    let mut soft = PlayerBody::spawn(&map).unwrap();
    soft.feet_z = 10.0;
    soft.grounded = false;
    for _ in 0..10 {
        soft.tic_with_items(
            &mut map,
            Some(PlayerCommand::default()),
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );
        assert!(map.take_sound_events().next().is_none());
        assert_eq!(soft.view_height, PLAYER_EYE_HEIGHT);
    }
}

#[test]
fn stepping_up_keeps_the_eye_steady_and_lets_it_rise_back() {
    let step = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
    let back_wall = (p(40., -100.), p(40., 100.), Some(1), None, 0);
    let map = levels(&[(0., 128.), (16., 128.)], &[step, back_wall]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    let forward = PlayerCommand { forward: 1., ..Default::default() };
    let mut eye = b.eye_position().1;
    let mut stepped = false;
    for _ in 0..60 {
        b.run_tics(&map, forward, 1);
        let next = b.eye_position().1;
        assert!((next - eye).abs() < 4.0, "eye jumped from {eye} to {next}");
        stepped |= b.view_height < PLAYER_EYE_HEIGHT;
        eye = next;
    }
    assert!(stepped);
    assert_eq!(b.feet_z, 16.0);
    assert_eq!(eye, 16.0 + PLAYER_EYE_HEIGHT);
}

#[test]
fn the_view_height_is_drawn_between_tics() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.feet_z = 100.0;
    b.grounded = false;
    for _ in 0..3 {
        b.run_tics(&map, PlayerCommand::default(), 1);
    }
    let (_, z, _) = b.view_pose(0.5);
    let expected = (b.tic_start_view_z + b.feet_z + b.view_height) / 2.0;
    assert!((z - expected).abs() < 1e-9);
    assert!(b.tic_start_view_z > b.feet_z + b.view_height);
}

fn view_z_range(map: &mut RuntimeLevel, command: PlayerCommand) -> (f64, f64) {
    let mut b = PlayerBody::spawn(map).unwrap();
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for tic in 0..60 {
        map.set_level_tics(tic);
        b.run_tics(map, command, 1);
        if tic >= 20 {
            low = low.min(b.view_z - b.feet_z);
            high = high.max(b.view_z - b.feet_z);
        }
    }
    (low, high)
}

#[test]
fn running_bobs_the_view_by_up_to_eight_units_each_way() {
    let mut map = level(&[]);
    let run = PlayerCommand { forward: 1., ..Default::default() };
    let (low, high) = view_z_range(&mut map, run);
    assert!((high - (PLAYER_EYE_HEIGHT + 8.0)).abs() < 0.05, "{high}");
    assert!((low - (PLAYER_EYE_HEIGHT - 8.0)).abs() < 0.05, "{low}");
    let (still_low, still_high) =
        view_z_range(&mut map, PlayerCommand::default());
    assert_eq!((still_low, still_high), (PLAYER_EYE_HEIGHT, PLAYER_EYE_HEIGHT));
}

#[test]
fn the_view_bob_can_be_scaled_down_without_changing_the_player() {
    let mut map = level(&[]);
    let run = PlayerCommand { forward: 1., ..Default::default() };
    let mut b = PlayerBody::spawn(&map).unwrap();
    let mut bobbed = false;
    for tic in 0..60 {
        map.set_level_tics(tic);
        b.run_tics(&map, run, 1);
        let steady = b.feet_z + b.view_height;
        let (_, full, _) = b.view_pose(0.5);
        let (_, half, _) = b.view_pose_with_bob(0.5, 0.5);
        let (_, none, _) = b.view_pose_with_bob(0.0, 0.5);
        assert!((none - steady).abs() < 1e-9, "{none}");
        assert!((half - (full + steady) / 2.0).abs() < 1e-9, "{half}");
        assert_eq!(b.view_pose_with_bob(1.0, 0.5), b.view_pose(0.5));
        bobbed |= (full - steady).abs() > 4.0;
    }
    assert!(bobbed);
}

#[test]
fn weaker_tints_show_fainter_palettes_until_none() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let palette = |body: &PlayerBody, damage, pickup| {
        body.view_palette_with(TintStrength { damage, pickup })
    };
    body.bonus_count = 24;
    assert_eq!(palette(&body, 0.0, 1.0), body.view_palette());
    assert_eq!(palette(&body, 1.0, 0.1), 10);
    assert_eq!(palette(&body, 1.0, 0.0), 0);
    body.damage_count = 64;
    assert_eq!(palette(&body, 1.0, 0.0), body.view_palette());
    assert_eq!(palette(&body, 0.5, 0.0), 5);
    assert_eq!(palette(&body, 0.1, 0.0), 2);
    // Without the red, the pickup under it shows.
    assert_eq!(palette(&body, 0.0, 1.0), 12);
    assert_eq!(palette(&body, 0.0, 0.0), 0);
}

#[test]
fn invulnerability_can_keep_normal_colours_without_blinking() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert_eq!(body.fixed_colormap_without_inverse(), None);
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::Invulnerability,
        SkillLevel::Medium,
        false
    ));
    let mut blinked = false;
    while body.inventory.powers().invulnerability_tics() > 0 {
        assert_eq!(body.fixed_colormap_without_inverse(), Some(1));
        blinked |= body.fixed_colormap().is_none();
        body.inventory.powers.advance(1);
    }
    assert!(blinked);
    assert_eq!(body.fixed_colormap_without_inverse(), None);
}

#[test]
fn a_dead_player_sinks_and_turns_to_face_the_killer() {
    let map = level(&[]);
    let mut b = PlayerBody::spawn(&map).unwrap();
    b.yaw_radians = 0.0;
    b.apply_damage_from(200, Some(p(0., 100.)));
    assert!(!b.is_alive());
    let flash = b.damage_count();
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert_eq!(b.view_height, PLAYER_EYE_HEIGHT - 1.0);
    assert!((b.yaw_radians - 5f64.to_radians()).abs() < 1e-9);
    assert_eq!(b.damage_count(), flash);
    for _ in 0..17 {
        b.run_tics(&map, PlayerCommand::default(), 1);
    }
    assert!((b.yaw_radians - 90f64.to_radians()).abs() < 1e-9);
    assert_eq!(b.damage_count(), flash);
    b.run_tics(&map, PlayerCommand::default(), 1);
    assert_eq!(b.damage_count(), flash - 1);
    for _ in 0..40 {
        b.run_tics(&map, PlayerCommand::default(), 1);
    }
    assert_eq!(b.view_height, 6.0);
    assert!((b.view_pose(1.0).1 - (b.feet_z + 6.0)).abs() < 1e-9);
}

#[test]
fn a_crushed_player_stays_on_the_floor_with_the_eye_above_it() {
    for dead in [false, true] {
        let mut map = level(&[]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        if dead {
            b.apply_damage(200);
        }
        let sector = map.sector_id(0).unwrap();
        for ceiling in (0..=128).rev() {
            let ceiling = f64::from(ceiling);
            map.sector_mut(sector).unwrap().ceiling_height = ceiling;
            b.run_tics(&map, PlayerCommand::default(), 1);
            assert_eq!(b.feet_z, 0.0, "ceiling {ceiling}");
            assert!(b.grounded);
            let limit = (ceiling - 4.0).max(1.0);
            assert!((1.0..=limit).contains(&b.view_z), "{}", b.view_z);
        }
        let standing = if dead { 6.0 } else { PLAYER_EYE_HEIGHT };
        assert_eq!(b.view_height, standing);
    }
}

#[test]
fn the_view_palette_follows_damage_berserk_pickups_and_the_suit() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert_eq!(body.view_palette(), 0);
    body.bonus_count = 6;
    assert_eq!(body.view_palette(), 10);
    body.bonus_count = 30;
    assert_eq!(body.view_palette(), 12);
    body.damage_count = 1;
    assert_eq!(body.view_palette(), 2, "the first red palette is skipped");
    body.damage_count = 100;
    assert_eq!(body.view_palette(), 8);
    body.damage_count = 0;
    body.bonus_count = 0;
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::Berserk,
        SkillLevel::default(),
        false
    ));
    assert_eq!(body.view_palette(), 3);
    body.inventory.powers.advance(700);
    assert_eq!(body.view_palette(), 2);
    body.inventory.powers.advance(68);
    assert_eq!(body.view_palette(), 0);
    for (suit_tics, palette) in [(200, 13), (100, 0), (104, 13)] {
        body.inventory.powers.radiation_suit_tics = suit_tics;
        assert_eq!(body.view_palette(), palette, "{suit_tics} suit tics");
    }
}

#[test]
fn invulnerability_and_light_amplification_fix_the_colormap_and_blink_out() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert_eq!(body.fixed_colormap(), None);
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::LightAmplification,
        SkillLevel::default(),
        false
    ));
    assert_eq!(body.fixed_colormap(), Some(1));
    body.inventory.powers.invulnerability_tics = 200;
    assert_eq!(body.fixed_colormap(), Some(32));
    for (tics, colormap) in [(128, None), (120, Some(32)), (112, None)] {
        body.inventory.powers.invulnerability_tics = tics;
        assert_eq!(body.fixed_colormap(), colormap, "{tics} tics left");
    }
}

#[test]
fn an_invisible_player_draws_the_weapon_as_fuzz_until_it_blinks_out() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(!body.weapon_fuzz());
    assert!(body.inventory.apply_pickup(
        DoomPickupKind::Invisibility,
        SkillLevel::default(),
        false
    ));
    assert!(body.weapon_fuzz());
    body.inventory.powers.advance(60 * 35 - 120);
    assert!(body.weapon_fuzz(), "120 tics left blink on");
    body.inventory.powers.advance(8);
    assert!(!body.weapon_fuzz(), "112 tics left blink off");
}

#[test]
fn an_airborne_eye_stays_below_a_ceiling_that_squeezes_the_body() {
    let map = levels(&[(0.0, 128.0)], &[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    // The ceiling pushes the body down to fit, so the eye, at most 41 above
    // the feet, cannot reach 4 below it even where the original would not
    // clamp it.
    body.feet_z = 88.0;
    body.grounded = false;
    body.advance(&map, 1.0 / 35.0);
    assert_eq!(body.feet_z, 128.0 - 56.0);
    assert!(body.view_z <= 124.0 - 11.0, "{}", body.view_z);
}
