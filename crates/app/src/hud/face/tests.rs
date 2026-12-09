use std::f64::consts::FRAC_PI_2;

use super::{Expression, Face, FaceInput, StatusFace, pain_level};

fn calm() -> FaceInput {
    FaceInput {
        health: 100,
        damage_count: 0,
        attacker_angle: None,
        invulnerable: false,
        attack_held: false,
        weapons: 0b11,
    }
}

fn started() -> StatusFace {
    let mut face = StatusFace::default();
    face.advance_to(0, &calm());
    face
}

fn run(
    face: &mut StatusFace,
    tics: std::ops::RangeInclusive<u32>,
    input: FaceInput,
) {
    for tic in tics {
        face.advance_to(tic, &input);
    }
}

fn expression(face: &StatusFace) -> Option<Expression> {
    match face.face() {
        Face::Expression { expression, .. } => Some(expression),
        Face::God | Face::Dead => None,
    }
}

#[test]
fn pain_levels_follow_lost_health() {
    assert_eq!(
        [200, 100, 80, 79, 60, 59, 1, 0].map(pain_level),
        [0, 0, 0, 1, 1, 2, 4, 4]
    );
}

#[test]
fn calm_face_looks_straight_and_glances_every_17_tics() {
    let mut face = started();
    assert!(matches!(expression(&face), Some(Expression::Straight(_))));
    let mut glances = Vec::new();
    for tic in 1..=17 * 20 {
        face.advance_to(tic, &calm());
        if let Some(Expression::Straight(glance)) = expression(&face) {
            glances.push(glance);
        }
    }
    assert_eq!(glances.len(), 17 * 20);
    assert!((0..3).all(|glance| glances.contains(&glance)));
}

#[test]
fn face_turns_toward_the_attacker_until_35_tics_after_the_damage() {
    let hurt = |angle| FaceInput {
        health: 90,
        damage_count: 10,
        attacker_angle: Some(angle),
        ..calm()
    };
    for (angle, looks) in [
        (-FRAC_PI_2, Expression::TurnRight),
        (FRAC_PI_2, Expression::TurnLeft),
        (0.1, Expression::Rampage),
    ] {
        let mut face = started();
        face.advance_to(1, &hurt(angle));
        assert_eq!(expression(&face), Some(looks));
        let healed = FaceInput { health: 90, ..calm() };
        face.advance_to(35, &healed);
        assert_eq!(expression(&face), Some(looks));
        face.advance_to(36, &healed);
        assert!(matches!(expression(&face), Some(Expression::Straight(_))));
    }
}

#[test]
fn much_pain_shows_ouch_while_damage_continues() {
    let mut face = started();
    let hurt = FaceInput {
        health: 70,
        damage_count: 30,
        attacker_angle: Some(FRAC_PI_2),
        ..calm()
    };
    face.advance_to(1, &hurt);
    assert_eq!(expression(&face), Some(Expression::Ouch));
    face.advance_to(10, &hurt);
    assert_eq!(expression(&face), Some(Expression::Ouch));
    assert_eq!(
        face.face(),
        Face::Expression { expression: Expression::Ouch, pain_level: 1 }
    );
}

#[test]
fn damage_without_an_attacker_rages() {
    let mut face = started();
    face.advance_to(1, &FaceInput { health: 90, damage_count: 10, ..calm() });
    assert_eq!(expression(&face), Some(Expression::Rampage));
}

#[test]
fn a_new_weapon_shows_the_evil_grin_for_70_tics() {
    let mut face = started();
    let armed = FaceInput { weapons: 0b111, ..calm() };
    face.advance_to(1, &armed);
    assert_eq!(expression(&face), Some(Expression::EvilGrin));
    run(&mut face, 2..=70, armed);
    assert_eq!(expression(&face), Some(Expression::EvilGrin));
    face.advance_to(71, &armed);
    assert!(matches!(expression(&face), Some(Expression::Straight(_))));
}

#[test]
fn holding_attack_for_70_tics_rages() {
    let mut face = started();
    let firing = FaceInput { attack_held: true, ..calm() };
    run(&mut face, 1..=70, firing);
    assert!(matches!(expression(&face), Some(Expression::Straight(_))));
    face.advance_to(71, &firing);
    assert_eq!(expression(&face), Some(Expression::Rampage));
}

#[test]
fn invulnerable_and_dead_faces() {
    let mut face = started();
    face.advance_to(1, &FaceInput { invulnerable: true, ..calm() });
    assert_eq!(face.face(), Face::God);
    face.advance_to(2, &FaceInput { health: 0, ..calm() });
    assert_eq!(face.face(), Face::Dead);
}

#[test]
fn going_back_in_tics_starts_over_without_a_grin() {
    let mut face = started();
    face.advance_to(500, &calm());
    face.advance_to(0, &FaceInput { weapons: 0b111, ..calm() });
    assert!(matches!(expression(&face), Some(Expression::Straight(_))));
}
