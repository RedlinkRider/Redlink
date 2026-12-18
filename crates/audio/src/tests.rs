use super::*;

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
