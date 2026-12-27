use super::*;

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn pending_exit_changes_screen_on_the_next_update() {
    let Some(path) = std::env::var_os("REDLINK_TEST_IWAD") else {
        eprintln!("SKIPPED: REDLINK_TEST_IWAD is unset");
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

        // Supply the exit request produced by the preceding level tic.
        session.pending_exit = Some(redlink_engine::ExitKind::Normal);
        assert_eq!(session.game_screen(), intermission::GameScreen::Level);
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
