//! Places a sound by its distance and direction from the listener.

/// Calculates stereo gains for a sound source in Doom map coordinates.
///
/// Uses Doom's approximate distance, `max(dx, dy) + min(dx, dy) / 2`, with
/// full volume through 160 map units and linear attenuation to silence at
/// 1200 units. Relative azimuth uses equal-power stereo panning. A wall does
/// not alter the result. Callers own gameplay sound propagation rules.
/// Facing is counterclockwise from positive X, and positive Y lies to the
/// listener's left when facing positive X. A coincident source is centered.
/// Returns `None` for non-finite inputs or a source at or beyond the cutoff.
#[must_use]
pub fn spatial_gains(
    listener: [f64; 2],
    facing_radians: f64,
    source: [f64; 2],
) -> Option<[f32; 2]> {
    spatial_gains_for_level(listener, facing_radians, source, false)
}

/// Calculates gains with the original map 8 minimum hearing volume.
/// When enabled, distant sounds remain audible at 15/127 of full volume.
#[must_use]
pub fn spatial_gains_for_level(
    listener: [f64; 2],
    facing_radians: f64,
    source: [f64; 2],
    map_eight: bool,
) -> Option<[f32; 2]> {
    if !facing_radians.is_finite()
        || !listener.into_iter().chain(source).all(f64::is_finite)
    {
        return None;
    }
    let dx = (source[0] - listener[0]).abs();
    let dy = (source[1] - listener[1]).abs();
    let distance = dx.max(dy) + dx.min(dy) * 0.5;
    if !distance.is_finite() || (!map_eight && distance >= 1200.0) {
        return None;
    }
    let attenuation = if distance <= 160.0 {
        1.0
    } else {
        let distance_gain = ((1200.0 - distance) / 1040.0).max(0.0);
        // QUIRK: S_AdjustSoundParams keeps distant sounds audible on map 8.
        if map_eight {
            15.0 / 127.0 + (112.0 / 127.0) * distance_gain
        } else {
            distance_gain
        }
    };
    let azimuth = (source[1] - listener[1]).atan2(source[0] - listener[0])
        - facing_radians;
    let pan =
        if distance == 0.0 { 0.0 } else { azimuth.sin().clamp(-1.0, 1.0) };
    let left = ((1.0 + pan) * 0.5).sqrt() * attenuation;
    let right = ((1.0 - pan) * 0.5).sqrt() * attenuation;
    Some([left as f32, right as f32])
}
