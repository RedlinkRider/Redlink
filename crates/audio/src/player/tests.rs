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

fn mus(events: &[u8]) -> Vec<u8> {
    let mut bytes = b"MUS\x1a".to_vec();
    bytes.extend_from_slice(&(events.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u16.to_le_bytes());
    bytes.extend_from_slice(events);
    bytes
}

fn bank_lump() -> Vec<u8> {
    let mut data = vec![0; 8 + 175 * 36 + 175 * 32];
    data[..8].copy_from_slice(b"#OPL_II#");
    let names = 8 + 175 * 36;
    for index in 0..175 {
        let record = 8 + index * 36;
        data[record + 2] = 128;
        data[record + 3] = 60;
        for voice in [record + 4, record + 20] {
            data[voice..voice + 6]
                .copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
            data[voice + 6] = 1;
            data[voice + 7..voice + 13]
                .copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
        }
        let name = format!("patch-{index:03}");
        let offset = names + index * 32;
        data[offset..offset + name.len()].copy_from_slice(name.as_bytes());
    }
    data
}

fn fixtures(events: &[u8]) -> (Arc<MusicScore>, Arc<GenmidiBank>) {
    let mut store = redlink_resources::ResourceStore::new();
    store
        .mount_wad_bytes(
            "music.wad",
            wad(&[("D_MUSIC", &mus(events)), ("GENMIDI", &bank_lump())]),
        )
        .unwrap();
    let music_id = store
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
    let source = store.decode_mus_score(music_id).unwrap();
    let score = MusicScore::from_mus(&source, 48_000).unwrap();
    (Arc::new(score), Arc::new(store.decode_genmidi(bank_id).unwrap()))
}

fn score_events() -> (Arc<MusicScore>, Arc<GenmidiBank>) {
    fixtures(&[0x91, 0xbc, 100, 4, 0x81, 60, 4, 0x60])
}

#[test]
fn rendering_is_identical_for_one_buffer_and_arbitrary_partitions() {
    let (score, bank) = score_events();
    let mut whole =
        MusicPlayer::opl(Arc::clone(&score), Arc::clone(&bank), false);
    let mut split = MusicPlayer::opl(score, bank, false);
    let mut expected = vec![[0.0; 2]; 3000];
    whole.render(&mut expected);
    let mut actual = Vec::new();
    for count in [1, 137, 511, 29, 1000, 1322] {
        let mut chunk = vec![[0.0; 2]; count];
        split.render(&mut chunk);
        actual.extend(chunk);
    }
    assert_eq!(actual, expected);
}

#[test]
fn looping_restarts_at_the_same_frame_and_empty_score_does_not_spin() {
    let (score, bank) = score_events();
    let duration = score.duration_frames() as usize;
    let mut player = MusicPlayer::opl(score, bank, true);
    let mut output = vec![[0.0; 2]; duration * 2];
    player.render(&mut output);
    assert_eq!(&output[..duration], &output[duration..]);
    assert_eq!(player.position_frames(), 0);
    assert!(!player.is_finished());

    let (empty_score, bank) = fixtures(&[0x60]);
    let mut empty = MusicPlayer::opl(empty_score, bank, true);
    let mut silence = [[1.0; 2]; 128];
    empty.render(&mut silence);
    assert!(silence.iter().flatten().all(|sample| *sample == 0.0));
    assert!(empty.is_finished());
}

#[test]
fn end_stop_and_restart_track_the_timeline_and_release_notes() {
    let (score, bank) = score_events();
    let duration = score.duration_frames() as usize;
    let mut player = MusicPlayer::opl(score, bank, false);
    let mut before_end = vec![[0.0; 2]; duration - 1];
    player.render(&mut before_end);
    assert!(!player.is_finished());
    let mut final_frame = [[0.0; 2]; 1];
    player.render(&mut final_frame);
    assert!(player.is_finished());
    player.stop();
    player.restart();
    assert_eq!(player.position_frames(), 0);
    assert!(!player.is_finished());
    player.render(&mut final_frame);
    player.stop();
    assert!(player.is_finished());
}
