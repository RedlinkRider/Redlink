use super::*;

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn exit_switch_is_drawn_before_the_intermission_melt() {
    let Some(path) = std::env::var_os("REDLINK_TEST_FREEDOOM2") else {
        eprintln!("SKIPPED: REDLINK_TEST_FREEDOOM2 is unset");
        return;
    };
    for (width, height) in [(640, 480), (640, 360)] {
        let bytes = std::fs::read(&path).unwrap();
        let mut phases =
            crate::timing::StartupPhases::new(web_time::Instant::now());
        let (startup, _) =
            crate::startup::load_startup_scene_from_bytes(bytes, &mut phases)
                .unwrap();
        let mut renderer = Renderer::new_headless(
            redlink_render::SurfaceSize::new(width, height),
            redlink_render::RendererSelection::Auto,
        )
        .unwrap();
        let mut session = Session::new(
            Some(crate::startup::Startup::Level(Box::new(startup))),
            false,
            false,
            f64::from(width) / f64::from(height),
            &mut phases,
            &mut renderer,
        )
        .unwrap();
        let mut input = InputState::default();
        session
            .update(
                &mut input,
                1.0 / 35.0,
                true,
                (width, height),
                &mut renderer,
            )
            .unwrap();
        let level = renderer.screenshot().unwrap();
        session.open_menu(MenuKind::Doom);
        session
            .update(&mut input, 0.0, false, (width, height), &mut renderer)
            .unwrap();
        assert_ne!(renderer.screenshot().unwrap().rgba, level.rgba);
        session.close_menu();
        session
            .update(&mut input, 0.0, false, (width, height), &mut renderer)
            .unwrap();
        assert_eq!(renderer.screenshot().unwrap().rgba, level.rgba);

        // Freedoom 0.13.0 Phase 2 MAP01, facing linedef 774 from its front.
        assert!(session.runtime.as_mut().unwrap().place_player_for_test(
            redlink_engine::MapPoint { x: 216.0, y: -664.0 },
            90,
        ));
        session
            .update(
                &mut input,
                1.0 / 35.0,
                true,
                (width, height),
                &mut renderer,
            )
            .unwrap();
        let before_switch = renderer.screenshot().unwrap();
        input.set_action(redlink_input::Action::Use, true);
        session
            .update(
                &mut input,
                1.0 / 35.0,
                true,
                (width, height),
                &mut renderer,
            )
            .unwrap();
        assert_eq!(
            session.pending_exit,
            Some(redlink_engine::ExitKind::Normal)
        );
        assert_eq!(session.game_screen(), intermission::GameScreen::Level);
        assert!(session.runtime.as_ref().unwrap().switch_toggled(774));
        let level = renderer.screenshot().unwrap();
        session
            .update(
                &mut input,
                1.0 / 35.0,
                true,
                (width, height),
                &mut renderer,
            )
            .unwrap();
        assert_eq!(
            session.game_screen(),
            intermission::GameScreen::Intermission
        );
        assert_ne!(before_switch.rgba, level.rgba);
        assert!(renderer.has_wipe_start());
        assert!(session.runtime.is_none());
        renderer.set_wipe(Some(&[0.0; 320]));
        let first = renderer.screenshot_with_wipe().unwrap();
        assert_eq!(first.rgba, level.rgba);
        renderer.set_wipe(None);
        let intermission = renderer.screenshot_with_wipe().unwrap();
        assert_ne!(intermission.rgba, level.rgba);
        let (pixels, _) = intermission.rgba.as_chunks::<4>();
        assert!(
            pixels.iter().any(|&[r, g, b, _]| [r, g, b] != [0; 3]),
            "the first uncovered intermission frame was black"
        );
    }
}
