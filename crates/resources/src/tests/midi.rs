use super::*;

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

fn score_store(name: &str, data: &[u8]) -> (ResourceStore, ResourceId) {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("midi.wad", wad(&[(name, data)])).unwrap();
    let id =
        store.find(Namespace::Global, LumpName::parse(name).unwrap()).unwrap();
    (store, id)
}

#[test]
fn type_zero_preserves_timing_tempo_running_status_and_track_end() {
    // Tempo 500,000 µs/beat; note-on followed by running-status note-on at 128 ticks.
    let track = [
        0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20, 0, 0x90, 60, 100, 0x81, 0, 61, 90,
        0, 0x80, 60, 0, 0, 0xff, 0x2f, 0,
    ];
    let (store, id) = score_store("D_MIDI0", &midi(0, 96, &[&track]));
    let score = store.decode_midi_score(id).unwrap();
    assert_eq!(score.format(), MidiFormat::SingleTrack);
    assert_eq!(score.timing(), MidiTiming::Metrical { ticks_per_beat: 96 });
    assert_eq!(score.tracks().len(), 1);
    let events = &score.tracks()[0];
    assert!(events.iter().any(|event| event.kind
        == MidiEventKind::Tempo { microseconds_per_beat: 500_000 }));
    let notes: Vec<_> = events
        .iter()
        .filter(|event| matches!(event.kind, MidiEventKind::Channel { .. }))
        .collect();
    assert_eq!(notes[0].delta_ticks, 0);
    assert_eq!(notes[1].delta_ticks, 128);
    assert!(events.iter().any(|event| event.kind == MidiEventKind::EndOfTrack));
}

#[test]
fn type_one_keeps_tracks_and_tempo_events_separate() {
    let tempo = [0, 0xff, 0x51, 3, 0x06, 0x1a, 0x80, 0, 0xff, 0x2f, 0];
    let notes = [0, 0x91, 64, 110, 24, 0x81, 64, 0, 0, 0xff, 0x2f, 0];
    let (store, id) = score_store("D_MIDI1", &midi(1, 480, &[&tempo, &notes]));
    let score = store.decode_midi_score(id).unwrap();
    assert_eq!(score.format(), MidiFormat::Parallel);
    assert_eq!(score.tracks().len(), 2);
    assert_eq!(
        score.tracks()[0][0].kind,
        MidiEventKind::Tempo { microseconds_per_beat: 400_000 }
    );
    assert_eq!(score.tracks()[1][1].delta_ticks, 24);
}

#[test]
fn pitch_bend_preserves_raw_unsigned_extremes_and_center() {
    let track = [
        0, 0xe0, 0x00, 0x00, 0, 0xe0, 0x00, 0x40, 0, 0xe0, 0x7f, 0x7f, 0, 0xff,
        0x2f, 0,
    ];
    let (store, id) = score_store("D_BEND", &midi(0, 96, &[&track]));
    let score = store.decode_midi_score(id).unwrap();
    let values: Vec<_> = score.tracks()[0]
        .iter()
        .filter_map(|event| match event.kind {
            MidiEventKind::Channel {
                message: MidiChannelMessage::PitchBend { value },
                ..
            } => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(values, [0, 8192, 16383]);
}

#[test]
fn malformed_midi_has_source_error_and_invalid_override_does_not_fall_back() {
    let valid = midi(0, 96, &[&[0, 0xff, 0x2f, 0]]);
    let (mut store, base) = score_store("D_MIDI0", &valid);
    store.mount_wad_bytes("patch.wad", wad(&[("D_MIDI0", b"bad")])).unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("D_MIDI0").unwrap())
        .unwrap();
    let error = store.decode_midi_score(id).unwrap_err();
    assert!(std::error::Error::source(&error).is_some());
    assert!(
        matches!(error, ResourceError::AudioDecode { source_label, .. } if source_label == "patch.wad")
    );
    assert_eq!(store.decode_midi_score(base).unwrap().tracks().len(), 1);

    let mut wrong_magic = valid.clone();
    wrong_magic[0] = b'X';
    let mut truncated = valid;
    truncated.pop();
    for bytes in [wrong_magic, truncated] {
        let (store, id) = score_store("D_BADMID", &bytes);
        assert!(matches!(
            store.decode_midi_score(id),
            Err(ResourceError::AudioDecode { .. })
        ));
    }
}
