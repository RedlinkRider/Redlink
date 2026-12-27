use super::*;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;

fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    let directory =
        12 + lumps.iter().map(|(_, data)| data.len()).sum::<usize>();
    bytes.extend_from_slice(&(directory as i32).to_le_bytes());
    let mut offset = 12_i32;
    for (_, data) in lumps {
        bytes.extend_from_slice(data);
    }
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
        let mut encoded = [0; 8];
        encoded[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&encoded);
        offset += data.len() as i32;
    }
    bytes
}

fn sound(sample_rate: u16, samples: &[u8]) -> Arc<DmxSound> {
    let mut samples = samples.to_vec();
    samples.resize(samples.len().max(17), 128);
    let mut lump = vec![3, 0];
    lump.extend_from_slice(&sample_rate.to_le_bytes());
    lump.extend_from_slice(&(samples.len() as u32 + 32).to_le_bytes());
    lump.extend_from_slice(&[0x80; 16]);
    lump.extend_from_slice(&samples);
    lump.extend_from_slice(&[0x80; 16]);
    let mut store = redlink_resources::ResourceStore::new();
    store.mount_wad_bytes("test.wad", wad(&[("DS_TEST", &lump)])).unwrap();
    let id = store
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse("DS_TEST").unwrap(),
        )
        .unwrap();
    Arc::new(store.decode_dmx_sound(id).unwrap())
}

#[test]
fn mixes_centered_pcm_with_independent_stereo_gains() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(1).unwrap(),
    );
    mixer.play(sound(8000, &[0, 128, 255]), [0.5, 1.0]).unwrap();
    let mut output = [[9.0; 2]; 3];
    mixer.render(&mut output);
    assert_eq!(output[0], [-0.5, -1.0]);
    assert_eq!(output[1], [0.0, 0.0]);
    assert_eq!(output[2], [127.0 / 128.0 * 0.5, 127.0 / 128.0]);
}

#[test]
fn resamples_linearly_at_rate_ratio_and_retires_ended_voices() {
    let mut mixer =
        Mixer::new(NonZeroU32::new(4).unwrap(), NonZeroUsize::new(1).unwrap());
    mixer.play(sound(2, &[128, 255]), [1.0; 2]).unwrap();
    let mut output = [[0.0; 2]; 35];
    mixer.render(&mut output);
    assert_eq!(output[0], [0.0, 0.0]);
    assert!((output[1][0] - 127.0 / 256.0).abs() < 0.0001);
    assert_eq!(output[2], [127.0 / 128.0; 2]);
    assert!((output[3][0] - 127.0 / 256.0).abs() < 0.0001);
    assert_eq!(output[34], [0.0, 0.0]);
    assert!(mixer.play(sound(4, &[128]), [1.0; 2]).is_ok());
}

#[test]
fn muted_voice_still_advances_to_completion() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(1).unwrap(),
    );
    mixer.play(sound(8000, &[255; 17]), [0.0; 2]).unwrap();
    let mut output = [[1.0; 2]; 17];
    mixer.render(&mut output);
    assert_eq!(output, [[0.0; 2]; 17]);
    assert!(mixer.play(sound(8000, &[128; 17]), [1.0; 2]).is_ok());
}

#[test]
fn stop_capacity_and_gain_validation_keep_mixer_bounded_and_silent() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(1).unwrap(),
    );
    let first = mixer.play(sound(8000, &[255; 17]), [1.0; 2]).unwrap();
    assert!(matches!(
        mixer.play(sound(8000, &[255; 17]), [1.0; 2]),
        Err(PlayError::CapacityReached)
    ));
    assert!(matches!(
        mixer.play(sound(8000, &[255; 17]), [f32::NAN, 1.0]),
        Err(PlayError::InvalidGain)
    ));
    assert!(matches!(
        mixer.play(sound(8000, &[255; 17]), [-0.1, 1.0]),
        Err(PlayError::InvalidGain)
    ));
    assert!(mixer.stop(first));
    assert!(!mixer.stop(first));
    let mut output = [[4.0; 2]; 2];
    mixer.render(&mut output);
    assert_eq!(output, [[0.0; 2]; 2]);
    mixer.stop_all();
    mixer.render(&mut output);
    assert_eq!(output, [[0.0; 2]; 2]);
}

#[test]
fn clamps_the_sum_of_overlapping_channels() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(2).unwrap(),
    );
    mixer.play(sound(8000, &[255; 17]), [1.0; 2]).unwrap();
    mixer.play(sound(8000, &[255; 17]), [1.0; 2]).unwrap();
    let mut output = [[0.0; 2]; 1];
    mixer.render(&mut output);
    assert_eq!(output[0], [1.0; 2]);
}

#[test]
fn gain_and_pitch_controls_change_active_voice_without_restarting_it() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(1).unwrap(),
    );
    let id = mixer
        .play(
            sound(
                8000,
                &[128, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            ),
            [1.0; 2],
        )
        .unwrap();
    let mut first = [[0.0; 2]; 1];
    mixer.render(&mut first);
    assert_eq!(first[0], [0.0; 2]);
    assert_eq!(mixer.set_gain(id, [0.5; 2]), Ok(true));
    let mut second = [[0.0; 2]; 1];
    mixer.render(&mut second);
    assert_eq!(second[0], [127.0 / 256.0; 2]);
    assert_eq!(mixer.set_pitch(id, 2.0), Ok(true));
    let mut remaining = [[0.0; 2]; 8];
    mixer.render(&mut remaining);
    assert!(mixer.play(sound(8000, &[128; 17]), [1.0; 2]).is_ok());
}

#[test]
fn invalid_controls_leave_active_voice_unchanged() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(1).unwrap(),
    );
    let id = mixer.play(sound(8000, &[255; 17]), [1.0; 2]).unwrap();
    assert_eq!(
        mixer.set_gain(id, [f32::INFINITY, 0.0]),
        Err(PlayError::InvalidGain)
    );
    assert_eq!(mixer.set_pitch(id, f64::NAN), Err(PlayError::InvalidPitch));
    assert_eq!(mixer.set_pitch(id, 8.0), Err(PlayError::InvalidPitch));
    assert_eq!(mixer.set_pitch(id, 0.25), Ok(true));
    let mut frame = [[0.0; 2]; 1];
    mixer.render(&mut frame);
    assert_eq!(frame[0], [127.0 / 128.0; 2]);
    assert_eq!(mixer.set_gain(id, [0.0; 2]), Ok(true));
    mixer.render(&mut frame);
    assert_eq!(frame[0], [0.0; 2]);
}

#[test]
fn spatial_gains_pan_attenuate_and_reject_invalid_or_distant_sources() {
    let center = spatial_gains([0.0, 0.0], 0.0, [0.0, 0.0]).unwrap();
    assert!((center[0] - 0.70710677).abs() < 0.0001);
    assert_eq!(center, spatial_gains([0.0, 0.0], 0.0, [160.0, 0.0]).unwrap());
    assert_eq!(center, spatial_gains([0.0, 0.0], 1.5, [0.0, 0.0]).unwrap());
    let left = spatial_gains([0.0, 0.0], 0.0, [0.0, 100.0]).unwrap();
    let right = spatial_gains([0.0, 0.0], 0.0, [0.0, -100.0]).unwrap();
    assert!(left[0] > left[1]);
    assert!(right[1] > right[0]);
    let attenuated = spatial_gains([0.0, 0.0], 0.0, [400.0, 0.0]).unwrap();
    assert!(attenuated[0] < center[0]);
    assert!(spatial_gains([0.0, 0.0], 0.0, [1200.0, 0.0]).is_none());
    assert!(spatial_gains([f64::NAN, 0.0], 0.0, [0.0, 0.0]).is_none());
}

#[test]
fn origin_priority_replaces_the_least_important_voice_deterministically() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(2).unwrap(),
    );
    let important = SoundOrigin::new(1);
    let other = SoundOrigin::new(2);
    let incoming = SoundOrigin::new(3);
    mixer.play_from(sound(8000, &[255; 17]), [1.0; 2], important, 5).unwrap();
    mixer.play_from(sound(8000, &[0; 17]), [1.0; 2], other, 30).unwrap();
    mixer.play_from(sound(8000, &[128; 17]), [1.0; 2], incoming, 10).unwrap();
    assert!(mixer.stop_origin(important));
    assert!(!mixer.stop_origin(other));
    let mut output = [[0.0; 2]; 1];
    mixer.render(&mut output);
    assert_eq!(output[0], [0.0; 2]);

    mixer.play_from(sound(8000, &[255; 17]), [1.0; 2], important, 5).unwrap();
    mixer.play_from(sound(8000, &[0; 17]), [1.0; 2], important, 5).unwrap();
    let mut replaced = [[0.0; 2]; 1];
    mixer.render(&mut replaced);
    assert_eq!(replaced[0], [-1.0; 2]);
    assert!(mixer.stop_origin(important));
    assert!(!mixer.stop_origin(important));
}

#[test]
fn origin_controls_are_scoped_and_invalid_updates_preserve_playback() {
    let mut mixer = Mixer::new(
        NonZeroU32::new(8000).unwrap(),
        NonZeroUsize::new(2).unwrap(),
    );
    let quieted = SoundOrigin::new(10);
    let retained = SoundOrigin::new(11);
    mixer.play_from(sound(8000, &[255; 17]), [1.0; 2], quieted, 10).unwrap();
    mixer.play_from(sound(8000, &[255; 17]), [1.0; 2], retained, 10).unwrap();
    assert_eq!(mixer.set_origin_gain(quieted, [0.0; 2]), Ok(true));
    assert_eq!(
        mixer.set_origin_gain(retained, [f32::INFINITY, 1.0]),
        Err(PlayError::InvalidGain)
    );
    assert_eq!(
        mixer.set_origin_pitch(retained, f64::NAN),
        Err(PlayError::InvalidPitch)
    );
    let mut output = [[0.0; 2]; 1];
    mixer.render(&mut output);
    assert_eq!(output[0], [127.0 / 128.0; 2]);
    assert!(mixer.stop_origin(quieted));
    mixer.render(&mut output);
    assert_eq!(output[0], [127.0 / 128.0; 2]);
    assert!(mixer.stop_origin(retained));
}

#[test]
fn map_eight_keeps_distant_sounds_audible() {
    let near =
        crate::spatial_gains_for_level([0.0, 0.0], 0.0, [100.0, 0.0], true)
            .unwrap();
    let far =
        crate::spatial_gains_for_level([0.0, 0.0], 0.0, [2000.0, 0.0], true)
            .unwrap();
    let edge =
        crate::spatial_gains_for_level([0.0, 0.0], 0.0, [1200.0, 0.0], true)
            .unwrap();
    assert!(near[0] > far[0] && far[0] > 0.0);
    assert_eq!(edge, far);
    assert!(
        crate::spatial_gains_for_level([0.0, 0.0], 0.0, [2000.0, 0.0], false)
            .is_none()
    );
}
