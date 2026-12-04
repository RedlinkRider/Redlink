use super::{object_base_height, world_position};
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
