use super::*;

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn exit_switch_is_drawn_before_the_intermission_melt() {
    let Some(path) = std::env::var_os("REDLINK_TEST_FREEDOOM2") else {
        eprintln!("SKIPPED: REDLINK_TEST_FREEDOOM2 is unset");
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    check_exit_frames(
        &bytes,
        774,
        Some((redlink_engine::MapPoint { x: 216.0, y: -664.0 }, 90)),
    )
    .unwrap();
}

mod fixture;

#[test]
fn generated_room_draws_the_exit_switch_before_the_melt() {
    check_exit_frames(&fixture::exit_room(), 2, None).unwrap();
}

fn check_exit_frames(
    bytes: &[u8],
    exit_line: usize,
    approach: Option<(redlink_engine::MapPoint, u16)>,
) -> Result<(), Box<dyn std::error::Error>> {
    for (width, height) in [(640, 480), (640, 360)] {
        let mut phases =
            crate::timing::StartupPhases::new(web_time::Instant::now());
        let (startup, _) = crate::startup::load_startup_scene_from_bytes(
            bytes.to_vec(),
            &mut phases,
        )?;
        let mut renderer = match Renderer::new_headless(
            redlink_render::SurfaceSize::new(width, height),
            redlink_render::RendererSelection::Auto,
        ) {
            Ok(renderer) => renderer,
            Err(
                error @ (redlink_render::RenderError::RequestAdapter(_)
                | redlink_render::RenderError::RequestDevice(_)),
            ) if approach.is_none() => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };
        let mut session = Session::new(
            Some(crate::startup::Startup::Level(Box::new(startup))),
            false,
            false,
            f64::from(width) / f64::from(height),
            &mut phases,
            &mut renderer,
        )?;
        let mut input = InputState::default();
        session.update(
            &mut input,
            1.0 / 35.0,
            true,
            (width, height),
            &mut renderer,
        )?;
        if let Some((position, angle)) = approach {
            let level = renderer.screenshot()?;
            session.open_menu(MenuKind::Doom);
            session.update(
                &mut input,
                0.0,
                false,
                (width, height),
                &mut renderer,
            )?;
            assert_ne!(renderer.screenshot()?.rgba, level.rgba);
            session.close_menu();
            session.update(
                &mut input,
                0.0,
                false,
                (width, height),
                &mut renderer,
            )?;
            assert_eq!(renderer.screenshot()?.rgba, level.rgba);

            assert!(
                session
                    .runtime
                    .as_mut()
                    .ok_or("level runtime is missing")?
                    .place_player_for_test(position, angle)
            );
        }
        session.update(
            &mut input,
            1.0 / 35.0,
            true,
            (width, height),
            &mut renderer,
        )?;
        let before_switch = renderer.screenshot()?;
        input.set_action(redlink_input::Action::Use, true);
        session.update(
            &mut input,
            1.0 / 35.0,
            true,
            (width, height),
            &mut renderer,
        )?;
        assert_eq!(
            session.pending_exit,
            Some(redlink_engine::ExitKind::Normal)
        );
        assert_eq!(session.game_screen(), intermission::GameScreen::Level);
        assert!(
            session
                .runtime
                .as_ref()
                .ok_or("level runtime is missing")?
                .switch_toggled(exit_line)
        );
        let level = renderer.screenshot()?;
        session.update(
            &mut input,
            1.0 / 35.0,
            true,
            (width, height),
            &mut renderer,
        )?;
        assert_eq!(
            session.game_screen(),
            intermission::GameScreen::Intermission
        );
        assert!(
            before_switch.rgba != level.rgba,
            "the switch did not change the rendered frame"
        );
        assert!(renderer.has_wipe_start());
        assert!(session.runtime.is_none());
        renderer.set_wipe(Some(&[0.0; 320]));
        let first = renderer.screenshot_with_wipe()?;
        assert!(
            first.rgba == level.rgba,
            "the melt did not start with the exit frame"
        );
        renderer.set_wipe(None);
        let intermission = renderer.screenshot_with_wipe()?;
        assert_ne!(intermission.rgba, level.rgba);
        let (pixels, _) = intermission.rgba.as_chunks::<4>();
        assert!(
            pixels.iter().any(|&[r, g, b, _]| [r, g, b] != [0; 3]),
            "the first uncovered intermission frame was black"
        );
    }
    Ok(())
}
