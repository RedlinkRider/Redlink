use super::*;

fn dmx(rate: u16, declared: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![3, 0];
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&declared.to_le_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

fn sound_store(name: &str, bytes: &[u8]) -> (ResourceStore, ResourceId) {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("sounds.wad", wad(&[(name, bytes)])).unwrap();
    let id =
        store.find(Namespace::Global, LumpName::parse(name).unwrap()).unwrap();
    (store, id)
}

#[test]
fn minimum_playable_body_excludes_both_pads_and_trailing_bytes() {
    let samples =
        [0, 1, 2, 3, 4, 5, 6, 7, 128, 249, 250, 251, 252, 253, 254, 255, 0];
    let mut payload = vec![0x80; 16];
    payload.extend_from_slice(&samples);
    payload.extend_from_slice(&[0x80; 16]);
    payload.push(99);
    let (store, id) = sound_store("DSPISTOL", &dmx(11025, 49, &payload));
    let sound = store.decode_dmx_sound(id).unwrap();
    drop(store);
    assert_eq!(sound.sample_rate(), 11025);
    assert_eq!(sound.samples(), samples);

    let rejected = dmx(8000, 48, &[0; 48]);
    let (store, id) = sound_store("DSBAD", &rejected);
    assert!(matches!(
        store.decode_dmx_sound(id),
        Err(ResourceError::AudioDecode { .. })
    ));
}

#[test]
fn debug_summarizes_the_sound_without_dumping_samples() {
    let data = dmx(22050, 1056, &[137; 1056]);
    let (store, id) = sound_store("DSOUND", &data);
    let sound = store.decode_dmx_sound(id).unwrap();
    let summary = format!("{sound:?}");
    assert!(summary.contains("22050"));
    assert!(summary.contains("1024"));
    assert!(!summary.contains("137"));
}

#[test]
fn malformed_dmx_has_source_aware_errors() {
    for data in [
        dmx(0, 49, &[0; 49]),
        {
            let mut bytes = dmx(8000, 49, &[0; 49]);
            bytes[0] = 4;
            bytes
        },
        dmx(8000, 49, &[0; 48]),
        dmx(8000, u32::MAX, &[0; 49]),
        vec![3, 0, 0],
    ] {
        let (store, id) = sound_store("DSBAD", &data);
        let error = store.decode_dmx_sound(id).unwrap_err();
        assert!(std::error::Error::source(&error).is_some());
        assert!(matches!(
            error,
            ResourceError::AudioDecode { source_label, entry: 0, name, .. }
                if source_label == "sounds.wad" && name.as_str() == "DSBAD"
        ));
    }
}

#[test]
fn overriding_sound_does_not_fall_back_when_override_is_invalid() {
    let (mut store, base) = sound_store("DSPISTOL", &dmx(11025, 49, &[1; 49]));
    store
        .mount_wad_bytes("patch.wad", wad(&[("DSPISTOL", b"broken")]))
        .unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("DSPISTOL").unwrap())
        .unwrap();
    assert!(matches!(
        store.decode_dmx_sound(id),
        Err(ResourceError::AudioDecode { source_label, .. }) if source_label == "patch.wad"
    ));
    assert_eq!(store.decode_dmx_sound(base).unwrap().samples(), &[1; 17]);
    let foreign = ResourceStore::new();
    assert!(matches!(
        foreign.decode_dmx_sound(id),
        Err(ResourceError::InvalidResourceId(_))
    ));
}
