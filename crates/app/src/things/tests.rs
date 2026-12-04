use super::{SpriteFrame, image_for_tick, object_base_height, world_position};
use redlink_engine::doom_thing_appearance;

#[test]
fn map_positions_flip_map_y_into_render_z() {
    assert_eq!(world_position(12.0, -7.0, 24.0), Some([12.0, 24.0, 7.0]));
}

#[test]
fn unrepresentable_map_positions_are_not_uploaded() {
    assert_eq!(world_position(f64::MAX, 0.0, 0.0), None);
}

#[test]
fn ceiling_spawned_objects_use_their_source_height() {
    let appearance = doom_thing_appearance(73).unwrap();
    assert_eq!(object_base_height(appearance, 0.0, 128.0, 0.0), 40.0);
}

#[test]
fn spawn_animation_uses_level_tics_and_loops_after_its_frame_durations() {
    let frames = [
        SpriteFrame { image: 3, duration_tics: 6 },
        SpriteFrame { image: 8, duration_tics: 4 },
    ];
    assert_eq!(image_for_tick(&frames, 1, 0), 3);
    assert_eq!(image_for_tick(&frames, 1, 5), 3);
    assert_eq!(image_for_tick(&frames, 1, 6), 8);
    assert_eq!(image_for_tick(&frames, 1, 10), 3);
    assert_eq!(image_for_tick(&[], 1, 10), 1);
}
