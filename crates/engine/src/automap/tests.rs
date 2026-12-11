use super::*;

fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

const WALL: usize = 0;
const FLOOR_STEP: usize = 1;
const CEILING_STEP: usize = 2;
const UNCHANGED: usize = 3;
const SECRET: usize = 4;
const NEVER_DRAWN: usize = 5;
const TELEPORTER: usize = 6;

/// One line of each classification, inside a 1000 by 500 bounding box.
fn level() -> RuntimeLevel {
    let mut level = RuntimeLevel::test_level(
        &[(0.0, 128.0), (24.0, 128.0), (0.0, 96.0)],
        &[
            (p(0.0, 0.0), p(1000.0, 0.0), Some(0), None, 0),
            (p(100.0, 0.0), p(100.0, 100.0), Some(0), Some(1), 0),
            (p(200.0, 0.0), p(200.0, 100.0), Some(0), Some(2), 0),
            (p(300.0, 0.0), p(300.0, 100.0), Some(0), Some(0), 0),
            (p(400.0, 0.0), p(400.0, 100.0), Some(0), Some(1), SECRET_LINE),
            (p(0.0, 500.0), p(1000.0, 500.0), Some(0), None, NEVER_DRAWN_LINE),
            (p(600.0, 0.0), p(600.0, 100.0), Some(0), Some(0), 0),
        ],
        p(500.0, 250.0),
    );
    level.set_test_line_special(TELEPORTER, 39);
    level
}

fn styles(
    state: &AutomapState,
    level: &RuntimeLevel,
) -> Vec<(usize, AutomapLineStyle)> {
    let mut found: Vec<_> = state
        .lines(level)
        .map(|line| {
            let index = level
                .lines()
                .position(|candidate| candidate.start == line.start)
                .unwrap();
            (index, line.style)
        })
        .collect();
    found.sort_by_key(|&(index, _)| index);
    found
}

#[test]
fn unmapped_lines_are_not_drawn() {
    let level = level();
    assert!(styles(&AutomapState::new(&level), &level).is_empty());
}

#[test]
fn mapped_lines_follow_classic_classification() {
    let level = level();
    let mut state = AutomapState::new(&level);
    state.mark_all_mapped();
    assert_eq!(
        styles(&state, &level),
        [
            (WALL, AutomapLineStyle::Wall),
            (FLOOR_STEP, AutomapLineStyle::FloorStep),
            (CEILING_STEP, AutomapLineStyle::CeilingStep),
            (SECRET, AutomapLineStyle::Wall),
            (TELEPORTER, AutomapLineStyle::Teleporter),
        ]
    );
}

#[test]
fn the_cheat_reveals_hidden_and_unchanged_lines() {
    let level = level();
    let mut state = AutomapState::new(&level);
    state.cheat = AutomapCheat::Lines;
    let found = styles(&state, &level);
    assert!(found.contains(&(UNCHANGED, AutomapLineStyle::Unchanged)));
    assert!(found.contains(&(SECRET, AutomapLineStyle::Secret)));
    assert!(found.contains(&(NEVER_DRAWN, AutomapLineStyle::Wall)));
    assert_eq!(found.len(), level.lines().len());
}

#[test]
fn the_computer_map_shows_unmapped_lines_except_never_drawn_ones() {
    let level = level();
    let mut state = AutomapState::new(&level);
    state.computer_map = true;
    state.mark_mapped(WALL);
    let found = styles(&state, &level);
    assert_eq!(found[0], (WALL, AutomapLineStyle::Wall));
    assert!(
        found[1..]
            .iter()
            .all(|&(_, style)| style == AutomapLineStyle::Unmapped)
    );
    assert!(!found.iter().any(|&(index, _)| index == NEVER_DRAWN));
}

#[test]
fn classification_follows_current_sector_heights() {
    let mut level = level();
    let mut state = AutomapState::new(&level);
    state.mark_mapped(FLOOR_STEP);
    let step = level.line(FLOOR_STEP).and_then(|line| line.back).unwrap();
    level.sector_mut(step).unwrap().floor_height = 0.0;
    assert!(styles(&state, &level).is_empty());
    level.sector_mut(step).unwrap().ceiling_height = 64.0;
    assert_eq!(
        styles(&state, &level),
        [(FLOOR_STEP, AutomapLineStyle::CeilingStep)]
    );
}

#[test]
fn mapping_ignores_out_of_range_lines() {
    let level = level();
    let mut state = AutomapState::new(&level);
    state.mark_mapped(64);
    state.mark_mapped(usize::MAX);
    assert_eq!(state, AutomapState::new(&level));
}

#[test]
fn the_cheat_cycles_through_its_three_states() {
    let cheat = AutomapCheat::Off.next();
    assert_eq!(cheat, AutomapCheat::Lines);
    assert_eq!(cheat.next(), AutomapCheat::LinesAndThings);
    assert_eq!(cheat.next().next(), AutomapCheat::Off);
}

#[test]
fn the_player_arrow_points_along_the_yaw() {
    let arrow = player_arrow(p(10.0, 20.0), std::f64::consts::FRAC_PI_2);
    let tip = arrow[0].end;
    let radius = 8.0 * PLAYER_RADIUS / 7.0;
    assert!((tip.x - 10.0).abs() < 1e-9);
    assert!((tip.y - (20.0 + radius)).abs() < 1e-9);
    assert!(arrow.iter().all(|line| line.style == AutomapLineStyle::Player));
}

fn view() -> AutomapView {
    AutomapView::new(&level(), p(500.0, 250.0), 2.0).unwrap()
}

const fn input(pan_x: f64, pan_y: f64, zoom: f64) -> AutomapViewInput {
    AutomapViewInput { pan_x, pan_y, zoom }
}

#[test]
fn the_initial_scale_is_the_classic_zoom_out_of_the_whole_map() {
    // The 1000-unit-wide map fills a 2:1 frame's width at 1/500.
    assert!((view().scale() - 1.0 / 500.0 / 0.7).abs() < 1e-12);
}

#[test]
fn zooming_in_for_a_second_matches_35_classic_tics() {
    let mut view = view();
    let before = view.scale();
    view.update(input(0.0, 0.0, 1.0), p(500.0, 250.0), 1.0);
    assert!((view.scale() / before - 1.02_f64.powi(35)).abs() < 1e-9);
}

#[test]
fn zoom_is_clamped_between_whole_map_and_two_player_radii() {
    let mut view = view();
    view.update(input(0.0, 0.0, 1.0), p(500.0, 250.0), 60.0);
    assert!((view.scale() - 1.0 / 32.0).abs() < 1e-12);
    view.update(input(0.0, 0.0, -1.0), p(500.0, 250.0), 60.0);
    assert!((view.scale() - 1.0 / 500.0).abs() < 1e-12);
}

#[test]
fn following_centres_on_the_player_and_ignores_pan() {
    let mut view = view();
    view.update(input(1.0, 1.0, 0.0), p(120.0, 80.0), 1.0);
    assert_eq!(view.center(), p(120.0, 80.0));
    assert_eq!(view.to_frame(p(120.0, 80.0)), [0.0, 0.0]);
}

#[test]
fn panning_moves_a_classic_distance_in_frame_heights() {
    let mut view = view();
    view.toggle_follow();
    let scale = view.scale();
    view.update(input(-1.0, 0.0, 0.0), p(0.0, 0.0), 0.5);
    let moved = 500.0 - view.center().x;
    assert!((moved * scale - 4.0 / 168.0 * 35.0 * 0.5).abs() < 1e-9);
}

#[test]
fn the_centre_stays_within_the_map_bounds() {
    let mut view = view();
    view.update(AutomapViewInput::default(), p(-5000.0, 9000.0), 0.1);
    assert_eq!(view.center(), p(0.0, 500.0));
}

#[test]
fn the_whole_map_toggle_restores_the_previous_view() {
    let mut view = view();
    view.toggle_follow();
    let before = view;
    view.toggle_whole_map();
    assert!((view.scale() - 1.0 / 500.0).abs() < 1e-12);
    assert_eq!(view.to_frame(p(1000.0, 250.0)), [1.0, 0.0]);
    view.toggle_whole_map();
    assert_eq!(view, before);
}

#[test]
fn frame_coordinates_span_one_frame_height_per_unit_scale() {
    let view = view();
    let half_height = 0.5 / view.scale();
    let [x, y] = view.to_frame(p(500.0, 250.0 + half_height));
    assert!(x.abs() < 1e-12 && (y - 1.0).abs() < 1e-12);
}

#[test]
fn the_grid_toggles_and_aligns_to_the_classic_blockmap_origin() {
    let mut view = view();
    assert_eq!(view.grid(), None);
    view.toggle_grid();
    assert_eq!(view.grid(), Some((p(-8.0, -8.0), 128.0)));
    view.toggle_grid();
    assert_eq!(view.grid(), None);
    // A map's own BLOCKMAP header moves the grid with it.
    let mut level = level();
    level.set_test_blockmap_origin(p(-40.0, 16.0));
    let mut view = AutomapView::new(&level, p(500.0, 250.0), 1.0).unwrap();
    view.toggle_grid();
    assert_eq!(view.grid(), Some((p(-40.0, 16.0), 128.0)));
}

#[test]
fn visible_lines_are_mapped_once() {
    let level = level();
    let mut state = AutomapState::new(&level);
    let visible = [WALL, TELEPORTER];
    assert!(state.mark_visible_lines(visible));
    assert_eq!(
        styles(&state, &level),
        [
            (WALL, AutomapLineStyle::Wall),
            (TELEPORTER, AutomapLineStyle::Teleporter)
        ]
    );
    // Nothing new the second time.
    assert!(!state.mark_visible_lines(visible));
}

#[test]
fn a_visible_floor_maps_every_line_of_its_subsector() {
    let mut level = level();
    level.set_test_subsector_lines(&[&[WALL], &[FLOOR_STEP, CEILING_STEP]]);
    let mut state = AutomapState::new(&level);
    assert!(state.mark_visible_lines(level.subsector_lines(1)));
    assert!(!state.is_mapped(WALL));
    assert!(state.is_mapped(FLOOR_STEP) && state.is_mapped(CEILING_STEP));
}

#[test]
fn unknown_lines_are_ignored() {
    let level = level();
    let mut state = AutomapState::new(&level);
    let visible = [30, usize::MAX];
    assert!(!state.mark_visible_lines(visible));
    assert_eq!(state, AutomapState::new(&level));
}

#[test]
fn marks_take_slots_in_turn_and_overwrite_the_oldest() {
    let mut marks = AutomapMarks::default();
    for index in 0..AUTOMAP_MARK_SLOTS {
        assert_eq!(marks.add(p(index as f64, 0.0)), index);
    }
    assert_eq!(marks.add(p(99.0, 0.0)), 0);
    let set: Vec<_> = marks.iter().collect();
    assert_eq!(set.len(), AUTOMAP_MARK_SLOTS);
    assert_eq!(set[0], (0, p(99.0, 0.0)));
    assert_eq!(set[1], (1, p(1.0, 0.0)));
}

#[test]
fn clearing_marks_restarts_at_the_first_slot() {
    let mut marks = AutomapMarks::default();
    marks.add(p(1.0, 2.0));
    marks.add(p(3.0, 4.0));
    marks.clear();
    assert_eq!(marks.iter().count(), 0);
    assert_eq!(marks.add(p(5.0, 6.0)), 0);
    assert_eq!(marks.iter().collect::<Vec<_>>(), [(0, p(5.0, 6.0))]);
}

#[test]
fn a_thing_triangle_points_along_its_angle() {
    let lines = thing_triangle(p(100.0, 50.0), std::f64::consts::FRAC_PI_2);
    let tip = lines[0].start;
    assert!((tip.x - 100.0).abs() < 1e-9);
    assert!((tip.y - 66.0).abs() < 1e-9);
    let [left, right] = [lines[1].start, lines[1].end];
    assert!((left.y - 42.0).abs() < 1e-9 && (right.y - 42.0).abs() < 1e-9);
    assert!(((left.x - right.x).abs() - 22.4).abs() < 1e-9);
    assert!(lines.iter().all(|line| line.style == AutomapLineStyle::Thing));
}

#[test]
fn zooming_keeps_the_whole_map_toggle_to_restore() {
    let mut view = view();
    view.toggle_follow();
    let before = view;
    view.toggle_whole_map();
    view.update(input(0.0, 0.0, 1.0), p(0.0, 0.0), 0.1);
    view.toggle_whole_map();
    assert_eq!(view, before);
}

#[test]
fn reopening_centres_on_the_player_and_forgets_the_whole_map() {
    let mut view = view();
    view.toggle_follow();
    view.toggle_whole_map();
    let scale = view.scale();
    view.reopen(p(100.0, 50.0));
    assert_eq!(view.center(), p(100.0, 50.0));
    assert!((view.scale() - scale).abs() < 1e-12);
    view.toggle_whole_map();
    assert!((view.scale() - scale).abs() < 1e-12);
    assert_eq!(view.center(), p(500.0, 250.0));
}

#[test]
fn the_things_display_includes_the_player_and_the_crosshair_is_a_point() {
    let level = level();
    let lines: Vec<_> = thing_triangles(&level, p(10.0, 20.0), 0.0).collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].start, p(26.0, 20.0));
    let point = crosshair(p(3.0, 4.0));
    assert_eq!((point.start, point.end), (p(3.0, 4.0), p(3.0, 4.0)));
    assert_eq!(point.style, AutomapLineStyle::Crosshair);
}
