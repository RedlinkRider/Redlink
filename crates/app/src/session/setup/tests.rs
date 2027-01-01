use super::*;
use redlink_definitions::{
    GameDefinitions, MapData, MapFormat, MapLinedef, MapSector, MapSeg,
    MapSidedef, MapSubsector, MapThing, MapVertex,
};
use redlink_engine::{
    CompatibilityProfile, LevelOptions, PlayerBody, RuntimeLevel, World,
};
use redlink_input::{Action, InputState};
use winit::keyboard::KeyCode;

mod pages;

fn square_map() -> MapData {
    let vertices = [
        MapVertex { x: -128.0, y: -128.0 },
        MapVertex { x: 128.0, y: -128.0 },
        MapVertex { x: 128.0, y: 128.0 },
        MapVertex { x: -128.0, y: 128.0 },
    ];
    MapData {
        name: "MAP01".into(),
        format: MapFormat::Doom,
        strife: false,
        vertices: vertices.into_iter().rev().collect(),
        linedefs: (0..4)
            .map(|index| MapLinedef {
                start: index,
                end: (index + 1) % 4,
                front: Some(index),
                back: None,
                flags: 0,
                special: 0,
                tag: 0,
            })
            .collect(),
        sidedefs: (0..4)
            .map(|_| MapSidedef {
                sector: 0,
                x_offset: 0,
                y_offset: 0,
                upper: None,
                lower: None,
                middle: None,
            })
            .collect(),
        sectors: vec![MapSector {
            floor_height: 0,
            ceiling_height: 128,
            floor_flat: None,
            ceiling_flat: None,
            light_level: 160,
            special: 5,
            tag: 0,
        }],
        segs: (0..4)
            .map(|index| MapSeg {
                start: index,
                end: (index + 1) % 4,
                linedef: Some(index),
                direction: 0,
            })
            .collect(),
        subsectors: vec![MapSubsector { first_seg: 0, seg_count: 4 }],
        nodes: Vec::new(),
        things: vec![MapThing {
            x: 0.0,
            y: 0.0,
            height: 0.0,
            angle: 0,
            type_id: 1,
            flags: 7,
        }],
        reject: Vec::new(),
        blockmap_origin: None,
    }
}

#[test]
fn automap_closes_on_death_and_can_reopen_until_level_restart() {
    for aspect in [4.0 / 3.0, 16.0 / 9.0] {
        let level = RuntimeLevel::start(
            &square_map(),
            CompatibilityProfile::DEFAULT,
            GameDefinitions::builtin(),
            &|_| None,
            &[],
            LevelOptions::default(),
            None,
        )
        .unwrap();
        let mut body = PlayerBody::spawn(&level).unwrap();
        assert_eq!(body.apply_damage(99), 99);
        let runtime =
            RuntimeController::new(Box::new(World::new(level, body)), false)
                .unwrap();
        let automap = {
            let (level, body) = runtime.player().unwrap();
            AutomapController::new(
                level,
                body,
                aspect,
                [None; MARK_DIGITS.len()],
            )
            .unwrap()
        };
        let mut setup = SessionSetup::empty();
        setup.runtime = Some(runtime);
        setup.automap = Some(automap);
        let mut session = setup.into_session();
        let mut input = InputState::default();
        let automap = session.automap.as_mut().unwrap();
        automap.set_key(KeyCode::Tab, true);
        assert!(automap.is_open());

        session.advance_level(&mut input, 0.0, true);
        assert!(session.map_open());
        session.advance_level(&mut input, 1.0 / 35.0, true);
        assert!(
            !session.runtime.as_ref().unwrap().player().unwrap().1.is_alive()
        );
        assert!(!session.map_open());

        session.automap.as_mut().unwrap().set_key(KeyCode::Tab, true);
        assert!(session.map_open());
        session.advance_level(&mut input, 1.0 / 35.0, true);
        assert!(session.map_open());

        input.set_action(Action::Use, true);
        session.advance_level(&mut input, 1.0 / 35.0, true);
        assert!(
            session.runtime.as_ref().unwrap().player().unwrap().1.is_alive()
        );
        assert!(!session.map_open());
    }
}

#[test]
fn either_alt_key_strafes_with_the_mouse_without_turning() {
    for key in [KeyCode::AltLeft, KeyCode::AltRight] {
        let level = RuntimeLevel::start(
            &square_map(),
            CompatibilityProfile::DEFAULT,
            GameDefinitions::builtin(),
            &|_| None,
            &[],
            LevelOptions::default(),
            None,
        )
        .unwrap();
        let body = PlayerBody::spawn(&level).unwrap();
        let mut setup = SessionSetup::empty();
        setup.runtime = Some(
            RuntimeController::new(Box::new(World::new(level, body)), false)
                .unwrap(),
        );
        let mut session = setup.into_session();
        let mut input = crate::window::input::WindowInput::default();
        input.set_key(key, true);
        input.gameplay.add_look_delta(8.0, 0.0);
        session.advance_level(&mut input.gameplay, 0.0, true);
        input.set_key(key, false);
        session.advance_level(&mut input.gameplay, 1.0 / 35.0, true);
        let (_, player) = session.runtime.as_ref().unwrap().player().unwrap();
        assert_eq!(player.yaw_radians(), body.yaw_radians());
        assert_eq!(player.position().y, -0.5);
    }
}

#[test]
fn a_map_can_keep_the_view_level() {
    use redlink_definitions::{MapEntry, Permission};

    let pitch = |free_aim, mouselook| {
        let level = RuntimeLevel::start(
            &square_map(),
            CompatibilityProfile::DEFAULT,
            GameDefinitions::builtin(),
            &|_| None,
            &[],
            LevelOptions::default(),
            None,
        )
        .unwrap();
        let body = PlayerBody::spawn(&level).unwrap();
        let world = Box::new(World::new(level, body));
        let mut runtime = RuntimeController::new(world, false).unwrap();
        let entry = MapEntry { free_aim, ..MapEntry::default() };
        runtime.follow_map_entry(Some(&entry));
        runtime.restore_view_pitch(0.5);
        let restored = runtime.view_pitch() > 0.0;
        runtime.set_mouselook(mouselook);
        let mut setup = SessionSetup::empty();
        setup.runtime = Some(runtime);
        let mut session = setup.into_session();
        let mut input = InputState::default();
        input.add_look_delta(0.0, -40.0);
        session.advance_level(&mut input, 1.0 / 35.0, true);
        let moved = session.runtime.as_ref().unwrap().view_pitch() != 0.0;
        [restored, moved]
    };
    for free in [None, Some(Permission::Allow), Some(Permission::Require)] {
        assert_eq!(pitch(free, true), [true, true], "{free:?}");
        assert_eq!(pitch(free, false), [true, false], "{free:?}");
    }
    for mouselook in [true, false] {
        let forbidden = pitch(Some(Permission::Disallow), mouselook);
        assert_eq!(forbidden, [false, false]);
    }
}

#[test]
fn a_session_goes_on_where_it_was_saved() {
    let level = RuntimeLevel::start(
        &square_map(),
        CompatibilityProfile::DEFAULT,
        GameDefinitions::builtin(),
        &|_| None,
        &[],
        LevelOptions::default(),
        None,
    )
    .unwrap();
    let body = PlayerBody::spawn(&level).unwrap();
    let mut automap =
        AutomapController::new(&level, &body, 1.0, [None; MARK_DIGITS.len()])
            .unwrap();
    // A line the map lacks is left out.
    automap.restore_mapped(&[1, 3, 99]);
    let world = Box::new(World::new(level, body));
    let mut runtime = RuntimeController::new(world, false).unwrap();
    runtime.restore_view_pitch(9.0);
    let highest = 89_f32.to_radians();
    assert_eq!(runtime.view_pitch(), highest);

    let mut setup = SessionSetup::empty();
    setup.runtime = Some(runtime);
    setup.automap = Some(automap);
    setup.progress.did_secret = true;
    let mut session = setup.into_session();
    // The map before adds to what the game remembers.
    let finished = redlink_resources::LumpName::parse("E1M1").unwrap();
    session.keep_progress(crate::session::Progress {
        did_secret: false,
        finished_maps: [finished].into(),
    });
    let input = &mut InputState::default();
    let camera = session.advance_level(input, 0.0, true).unwrap();
    assert!((camera.forward.y - highest.sin()).abs() < 1.0e-6);

    let saved = session.save_play().unwrap().session;
    assert_eq!(saved.mapped_lines, [1, 3]);
    assert_eq!(saved.view_pitch, highest);
    assert!(saved.progress.did_secret);
    assert!(saved.progress.finished_maps.contains(&finished));
    // Outside a level there is nothing to save.
    assert!(SessionSetup::empty().into_session().save_play().is_none());
}
