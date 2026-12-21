use super::*;
use rtrb::RingBuffer;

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

fn sound(samples: &[u8]) -> Arc<DmxSound> {
    let mut lump = vec![3, 0];
    lump.extend_from_slice(&8000_u16.to_le_bytes());
    let samples_len = samples.len().max(17);
    lump.extend_from_slice(&(samples_len as u32 + 32).to_le_bytes());
    lump.extend_from_slice(&[0x80; 16]);
    lump.extend_from_slice(samples);
    lump.resize(24 + samples_len, 128);
    lump.extend_from_slice(&[0x80; 16]);
    let mut store = redlink_resources::ResourceStore::new();
    store.mount_wad_bytes("out.wad", wad(&[("DS_TEST", &lump)])).unwrap();
    let id = store
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse("DS_TEST").unwrap(),
        )
        .unwrap();
    Arc::new(store.decode_dmx_sound(id).unwrap())
}

fn music_player() -> Box<MusicPlayer> {
    let mut mus = b"MUS\x1a".to_vec();
    mus.extend_from_slice(&5_u16.to_le_bytes());
    mus.extend_from_slice(&16_u16.to_le_bytes());
    mus.extend_from_slice(&1_u16.to_le_bytes());
    mus.extend_from_slice(&0_u16.to_le_bytes());
    mus.extend_from_slice(&0_u16.to_le_bytes());
    mus.extend_from_slice(&0_u16.to_le_bytes());
    mus.extend_from_slice(&[0x91, 0xbc, 100, 100, 0x60]);

    let mut bank = vec![0; 8 + 175 * 36 + 175 * 32];
    bank[..8].copy_from_slice(b"#OPL_II#");
    let names = 8 + 175 * 36;
    for index in 0..175 {
        let record = 8 + index * 36;
        bank[record + 2] = 128;
        bank[record + 3] = 60;
        for voice in [record + 4, record + 20] {
            bank[voice..voice + 6]
                .copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
            bank[voice + 6] = 1;
            bank[voice + 7..voice + 13]
                .copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
        }
        let patch = format!("patch-{index:03}");
        let offset = names + index * 32;
        bank[offset..offset + patch.len()].copy_from_slice(patch.as_bytes());
    }
    let mut store = redlink_resources::ResourceStore::new();
    store
        .mount_wad_bytes(
            "music.wad",
            wad(&[("D_MUSIC", &mus), ("GENMIDI", &bank)]),
        )
        .unwrap();
    let score_id = store
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse("D_MUSIC").unwrap(),
        )
        .unwrap();
    let bank_id = store
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse("GENMIDI").unwrap(),
        )
        .unwrap();
    let score = crate::MusicScore::from_mus(
        &store.decode_mus_score(score_id).unwrap(),
        8000,
    )
    .unwrap();
    Box::new(MusicPlayer::opl(
        Arc::new(score),
        Arc::new(store.decode_genmidi(bank_id).unwrap()),
        false,
    ))
}

fn runtime(
    channels: u16,
    capacity: usize,
    initially_retired: Option<Box<MusicPlayer>>,
) -> (Runtime, Producer<Command>, Consumer<Box<MusicPlayer>>) {
    let (producer, consumer) = RingBuffer::new(1);
    let (mut retired, retired_consumer) = RingBuffer::new(1);
    if let Some(player) = initially_retired {
        retired.push(player).unwrap();
    }
    let runtime = Runtime::new(
        std::num::NonZeroU32::new(8000).unwrap(),
        channels,
        NonZeroUsize::new(capacity).unwrap(),
        consumer,
        retired,
    );
    (runtime, producer, retired_consumer)
}

#[test]
fn command_queue_is_bounded_and_render_applies_queued_controls() {
    let (mut runtime, mut producer, _) = runtime(2, 1, None);
    let origin = SoundOrigin::new(1);
    let asset = sound(&[255; 17]);
    producer
        .push(Command::Play {
            sound: Arc::clone(&asset),
            gain: [1.0; 2],
            origin,
            priority: 1,
            pitch: 1.0,
        })
        .unwrap();
    assert!(producer.push(Command::MasterGain(0.5)).is_err());
    let mut frames = [0.0; 2];
    runtime.render(&mut frames);
    assert_eq!(frames, [127.0 / 128.0; 2]);
    assert!(Arc::strong_count(&asset) >= 2);

    producer.push(Command::SetGain { origin, gain: [0.0; 2] }).unwrap();
    runtime.render(&mut frames);
    assert_eq!(frames, [0.0; 2]);
    producer.push(Command::Stop(origin)).unwrap();
    runtime.render(&mut frames);
    assert_eq!(Arc::strong_count(&asset), 1);
}

#[test]
fn callback_converts_stereo_to_mono_and_clears_extra_or_partial_channels() {
    let (mut mono, mut producer, _) = runtime(1, 1, None);
    producer
        .push(Command::Play {
            sound: sound(&[255; 17]),
            gain: [1.0, 0.0],
            origin: SoundOrigin::new(2),
            priority: 1,
            pitch: 1.0,
        })
        .unwrap();
    let mut output = [0.0_f32; 1];
    mono.render(&mut output);
    assert!((output[0] - 127.0 / 256.0).abs() < 0.0001);
    let (mut surround, _, _) = runtime(4, 1, None);
    let mut samples = [1.0_f32; 6];
    surround.render(&mut samples);
    assert_eq!(samples, [0.0; 6]);
}

#[test]
fn callback_converts_float_mix_to_integer_device_samples() {
    let (mut runtime, mut producer, _) = runtime(2, 1, None);
    producer
        .push(Command::Play {
            sound: sound(&[255; 17]),
            gain: [1.0; 2],
            origin: SoundOrigin::new(3),
            priority: 1,
            pitch: 1.0,
        })
        .unwrap();
    let mut output = [0_i16; 2];
    runtime.render(&mut output);
    assert!(output[0] > 0);
    assert_eq!(output[0], output[1]);
}

#[test]
fn stop_music_retires_the_player_for_main_thread_destruction() {
    let (mut runtime, mut commands, mut retired) = runtime(2, 1, None);
    commands.push(Command::StartMusic(music_player())).unwrap();
    runtime.render(&mut [0.0_f32; 2]);
    assert!(runtime.music.is_some());
    commands.push(Command::StopMusic).unwrap();
    runtime.render(&mut [0.0_f32; 2]);
    assert!(runtime.music.is_none());
    assert!(retired.pop().is_ok());
}

#[test]
fn full_retirement_queue_keeps_current_music_until_space_is_available() {
    let filler = music_player();
    let (mut runtime, mut commands, mut retired) = runtime(2, 1, Some(filler));
    commands.push(Command::StartMusic(music_player())).unwrap();
    runtime.render(&mut [0.0_f32; 2]);
    let before = runtime.music.as_ref().unwrap().position_frames();
    commands.push(Command::StopMusic).unwrap();
    runtime.render(&mut [0.0_f32; 2]);
    assert!(runtime.music.is_some());
    assert!(runtime.music.as_ref().unwrap().position_frames() > before);
    assert!(retired.pop().is_ok());
    runtime.render(&mut [0.0_f32; 2]);
    assert!(runtime.music.is_none());
    assert!(retired.pop().is_ok());
}

#[test]
fn muted_music_and_stopped_effects_keep_their_buses_independent() {
    let (mut runtime, mut commands, _) = runtime(2, 1, None);
    commands.push(Command::StartMusic(music_player())).unwrap();
    let mut frame = [0.0_f32; 2];
    runtime.render(&mut frame);
    commands.push(Command::MusicGain(0.0)).unwrap();
    let mut silent = vec![1.0_f32; 1024];
    runtime.render(&mut silent);
    assert!(silent.iter().all(|sample| *sample == 0.0));
    assert_eq!(runtime.music.as_ref().unwrap().position_frames(), 513);

    commands
        .push(Command::Play {
            sound: sound(&[255; 17]),
            gain: [1.0; 2],
            origin: SoundOrigin::new(20),
            priority: 1,
            pitch: 1.0,
        })
        .unwrap();
    runtime.render(&mut frame);
    assert!(frame[0] > 0.0);
    commands.push(Command::StopAll).unwrap();
    runtime.render(&mut frame);
    assert!(runtime.music.as_ref().unwrap().position_frames() > 513);

    commands.push(Command::EffectsGain(0.0)).unwrap();
    let mut muted = vec![1.0_f32; 32];
    runtime.render(&mut muted);
    assert!(muted.iter().all(|sample| *sample == 0.0));
    assert!(runtime.music.as_ref().unwrap().position_frames() > 514);
}

#[test]
fn music_and_effects_are_audible_together_and_replacement_retires_old_player() {
    let (mut runtime, mut commands, mut retired) = runtime(2, 1, None);
    commands.push(Command::StartMusic(music_player())).unwrap();
    runtime.render(&mut [0.0_f32; 2]);
    commands
        .push(Command::Play {
            sound: sound(&[255; 17]),
            gain: [1.0; 2],
            origin: SoundOrigin::new(21),
            priority: 1,
            pitch: 1.0,
        })
        .unwrap();
    let mut output = vec![0.0_f32; 8192];
    runtime.render(&mut output);
    assert!(output.iter().any(|sample| sample.abs() > 0.0001));
    commands.push(Command::StartMusic(music_player())).unwrap();
    runtime.render(&mut [0.0_f32; 2]);
    assert!(runtime.music.is_some());
    assert!(retired.pop().is_ok());
}

#[test]
fn only_errors_that_stop_the_stream_mark_it_failed() {
    assert!(!ends_stream(cpal::ErrorKind::Xrun));
    assert!(!ends_stream(cpal::ErrorKind::DeviceChanged));
    assert!(!ends_stream(cpal::ErrorKind::RealtimeDenied));
    assert!(!ends_stream(cpal::ErrorKind::BackendError));
    assert!(ends_stream(cpal::ErrorKind::DeviceNotAvailable));
    assert!(ends_stream(cpal::ErrorKind::StreamInvalidated));
}
