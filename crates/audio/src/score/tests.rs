use super::*;

fn wad(name: &str, data: &[u8]) -> Vec<u8> {
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&1_i32.to_le_bytes());
    bytes.extend_from_slice(&(12_i32 + data.len() as i32).to_le_bytes());
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(&12_i32.to_le_bytes());
    bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
    let mut encoded = [0; 8];
    encoded[..name.len()].copy_from_slice(name.as_bytes());
    bytes.extend_from_slice(&encoded);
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

fn midi(format: u16, division: u16, tracks: &[&[u8]]) -> Vec<u8> {
    let mut bytes = b"MThd".to_vec();
    bytes.extend_from_slice(&6_u32.to_be_bytes());
    bytes.extend_from_slice(&format.to_be_bytes());
    bytes.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&division.to_be_bytes());
    for track in tracks {
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
        bytes.extend_from_slice(track);
    }
    bytes
}

fn store_score(
    name: &str,
    data: &[u8],
) -> (redlink_resources::ResourceStore, redlink_resources::ResourceId) {
    let mut store = redlink_resources::ResourceStore::new();
    store.mount_wad_bytes("score.wad", wad(name, data)).unwrap();
    let id = store
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse(name).unwrap(),
        )
        .unwrap();
    (store, id)
}

#[test]
fn mus_delays_convert_at_140_hz_and_map_drum_channel() {
    let data = mus(&[
        0x9f, 0xbc, 100, 3, // press on MUS channel 15
        0x1f, 61, // omitted velocity reuses the previous note-on velocity
        0x6f,
    ]);
    let (store, id) = store_score("D_MUS", &data);
    let source = store.decode_mus_score(id).unwrap();
    let score = MusicScore::from_mus(&source, 140).unwrap();
    assert_eq!(score.sample_rate(), 140);
    assert_eq!(score.events().len(), 2);
    assert_eq!(score.events()[0].frame, 0);
    assert_eq!(score.events()[0].channel, 9);
    assert_eq!(
        score.events()[0].message,
        MidiChannelMessage::NoteOn { key: 60, velocity: 100 }
    );
    assert_eq!(score.events()[1].frame, 3);
    assert_eq!(
        score.events()[1].message,
        MidiChannelMessage::NoteOn { key: 61, velocity: 100 }
    );
    assert_eq!(score.duration_frames(), 3);
}

#[test]
fn midi_tempo_changes_merge_tracks_by_tick_and_preserve_order() {
    let tempo = [
        0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20, 0, 0x90, 65, 100, 0x83, 0x60, 0xff,
        0x51, 3, 0x03, 0xd0, 0x90, 0, 0x90, 67, 100, 0, 0xff, 0x2f, 0,
    ];
    let notes = [
        0, 0x90, 60, 100, 0x83, 0x60, 0x80, 60, 0, 0x83, 0x60, 0x90, 62, 100,
        0, 0xff, 0x2f, 0,
    ];
    let (store, id) = store_score("D_TEMPO", &midi(1, 480, &[&tempo, &notes]));
    let source = store.decode_midi_score(id).unwrap();
    let score = MusicScore::from_midi(&source, 48_000).unwrap();
    assert_eq!(score.events()[0].frame, 0);
    assert_eq!(score.events()[1].frame, 0);
    assert_eq!(score.events()[2].frame, 24_000);
    assert_eq!(score.events()[3].frame, 24_000);
    assert_eq!(score.events()[4].frame, 36_000);
    assert_eq!(score.duration_frames(), 36_000);
}

#[test]
fn smpte_2997_uses_its_exact_rational_rate() {
    let track = [0x92, 0x60, 0x90, 60, 100, 0, 0xff, 0x2f, 0];
    let (store, id) = store_score("D_SMPTE", &midi(0, 0xe350, &[&track]));
    let source = store.decode_midi_score(id).unwrap();
    let score = MusicScore::from_midi(&source, 30_000).unwrap();
    assert_eq!(score.events()[0].frame, 30_030);
    assert_eq!(score.duration_frames(), 30_030);
}

#[test]
fn rejects_zero_rate_invalid_clock_and_sequential_format() {
    let mus_source = {
        let (store, id) = store_score("D_MUS", &mus(&[0x60]));
        store.decode_mus_score(id).unwrap()
    };
    assert_eq!(
        MusicScore::from_mus(&mus_source, 0).unwrap_err(),
        MusicScoreError::ZeroSampleRate
    );
    let sequential = midi(2, 96, &[&[0, 0xff, 0x2f, 0]]);
    let (store, id) = store_score("D_SEQ", &sequential);
    let source = store.decode_midi_score(id).unwrap();
    assert_eq!(
        MusicScore::from_midi(&source, 0).unwrap_err(),
        MusicScoreError::ZeroSampleRate
    );
    assert_eq!(
        MusicScore::from_midi(&source, 48_000).unwrap_err(),
        MusicScoreError::UnsupportedFormat
    );

    let invalid_tempo =
        midi(0, 96, &[&[0, 0xff, 0x51, 3, 0, 0, 0, 0, 0xff, 0x2f, 0]]);
    let (store, id) = store_score("D_TEMPO0", &invalid_tempo);
    let source = store.decode_midi_score(id).unwrap();
    assert_eq!(
        MusicScore::from_midi(&source, 48_000).unwrap_err(),
        MusicScoreError::InvalidClock
    );
}

#[test]
fn rejects_a_timeline_whose_output_frame_does_not_fit_u64() {
    let track = [
        0, 0xff, 0x51, 3, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0x90, 60,
        100, 0, 0xff, 0x2f, 0,
    ];
    let (store, id) = store_score("D_LONG", &midi(0, 1, &[&track]));
    let source = store.decode_midi_score(id).unwrap();
    assert_eq!(
        MusicScore::from_midi(&source, u32::MAX).unwrap_err(),
        MusicScoreError::FrameOverflow
    );
}
