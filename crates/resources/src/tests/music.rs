use super::*;

fn mus(events: &[u8]) -> Vec<u8> {
    let start = 18_u16;
    let mut bytes = b"MUS\x1a".to_vec();
    bytes.extend_from_slice(&(events.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&start.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&0xeeee_u16.to_le_bytes());
    bytes.extend_from_slice(&7_u16.to_le_bytes());
    bytes.extend_from_slice(events);
    bytes
}

fn score_store(name: &str, data: &[u8]) -> (ResourceStore, ResourceId) {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("music.wad", wad(&[(name, data)])).unwrap();
    let id =
        store.find(Namespace::Global, LumpName::parse(name).unwrap()).unwrap();
    (store, id)
}

#[test]
fn decodes_score_metadata_and_channel_event_semantics() {
    // Channel 3 note-on, followed by a release on channel 2 and score end.
    let data = mus(&[0x93, 0xBC, 100, 3, 0x02, 34, 0x60]);
    let (store, id) = score_store("D_RUNNIN", &data);
    let score = store.decode_mus_score(id).unwrap();
    assert_eq!((score.score_length(), score.score_start()), (7, 18));
    assert_eq!((score.primary_channels(), score.secondary_channels()), (2, 1));
    assert_eq!(score.instruments(), &[7]);
    assert_eq!(score.reserved(), 0xeeee);
    assert_eq!(score.events().len(), 3);
    assert_eq!(score.events()[0].channel, 3);
    assert_eq!(
        score.events()[0].kind,
        MusEventKind::PressKey { note: 60, velocity: Some(100) }
    );
    assert_eq!(score.events()[0].delay, 3);
    assert_eq!(score.events()[1].channel, 2);
    assert_eq!(score.events()[1].kind, MusEventKind::ReleaseKey { note: 34 });
    assert_eq!(score.events()[2].kind, MusEventKind::ScoreEnd);
}

#[test]
fn decodes_optional_velocity_and_multibyte_delay() {
    let data = mus(&[0x91, 60, 0x81, 0x02, 0x60]);
    let (store, id) = score_store("D_DELAY", &data);
    let score = store.decode_mus_score(id).unwrap();
    assert_eq!(
        score.events()[0].kind,
        MusEventKind::PressKey { note: 60, velocity: None }
    );
    assert_eq!(score.events()[0].delay, 130);
}

#[test]
fn unreadable_instrument_table_is_empty_but_score_decodes() {
    let mut data = mus(&[0x60]);
    data[6..8].copy_from_slice(&16_u16.to_le_bytes());
    data[16] = 0x60;
    let (store, id) = score_store("D_NOTABL", &data);
    let score = store.decode_mus_score(id).unwrap();
    assert!(score.instruments().is_empty());
    assert_eq!(score.events().len(), 1);
}

#[test]
fn decodes_pitch_wheel_system_controller_and_controller_change() {
    let data = mus(&[0x20, 64, 0x30, 10, 0x40, 7, 0, 0x60]);
    let (store, id) = score_store("D_TEST", &data);
    let score = store.decode_mus_score(id).unwrap();
    assert_eq!(score.events()[0].kind, MusEventKind::PitchWheel { value: 64 });
    assert_eq!(
        score.events()[1].kind,
        MusEventKind::SystemEvent { controller: 10 }
    );
    assert_eq!(
        score.events()[2].kind,
        MusEventKind::ChangeController { controller: 7, value: 0 }
    );
}

#[test]
fn malformed_score_reports_source_and_does_not_fall_back_from_override() {
    let (mut store, base) = score_store("D_RUNNIN", &mus(&[0x60]));
    store.mount_wad_bytes("patch.wad", wad(&[("D_RUNNIN", b"bad")])).unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("D_RUNNIN").unwrap())
        .unwrap();
    let error = store.decode_mus_score(id).unwrap_err();
    assert!(std::error::Error::source(&error).is_some());
    assert!(
        matches!(error, ResourceError::AudioDecode { source_label, .. } if source_label == "patch.wad")
    );
    assert_eq!(store.decode_mus_score(base).unwrap().events().len(), 1);
}

#[test]
fn rejects_truncated_header_event_stream_and_bad_signature() {
    let valid = mus(&[0x60]);
    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    let short_events = mus(&[0x91, 60]);
    let mut out_of_bounds = valid;
    out_of_bounds[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
    for data in [vec![0; 15], bad_magic, short_events, out_of_bounds] {
        let (store, id) = score_store("D_BAD", &data);
        assert!(matches!(
            store.decode_mus_score(id),
            Err(ResourceError::AudioDecode { .. })
        ));
    }
}
