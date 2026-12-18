use super::*;

const INSTRUMENTS: usize = 175;
const RECORD_SIZE: usize = 36;
const NAME_SIZE: usize = 32;

fn genmidi() -> Vec<u8> {
    let names_start = 8 + INSTRUMENTS * RECORD_SIZE;
    let mut bytes = vec![0; names_start + INSTRUMENTS * NAME_SIZE];
    bytes[..8].copy_from_slice(b"#OPL_II#");
    // Distinct fields in the first record expose signedness and byte offsets.
    bytes[8..10].copy_from_slice(&0x0005_u16.to_le_bytes());
    bytes[10] = 0xfe;
    bytes[11] = 60;
    let voice = 12;
    bytes[voice..voice + 6].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
    bytes[voice + 6] = 7;
    bytes[voice + 7..voice + 13].copy_from_slice(&[8, 9, 10, 11, 12, 13]);
    bytes[voice + 13] = 14;
    bytes[voice + 14..voice + 16].copy_from_slice(&(-123_i16).to_le_bytes());
    let second_voice = 8 + 4 + 16;
    bytes[second_voice + 14..second_voice + 16]
        .copy_from_slice(&321_i16.to_le_bytes());
    for index in 0..INSTRUMENTS {
        let name = format!("instrument-{index:03}");
        let start = names_start + index * NAME_SIZE;
        bytes[start..start + name.len()].copy_from_slice(name.as_bytes());
    }
    bytes
}

fn store_for(name: &str, data: &[u8]) -> (ResourceStore, ResourceId) {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("bank.wad", wad(&[(name, data)])).unwrap();
    let id =
        store.find(Namespace::Global, LumpName::parse(name).unwrap()).unwrap();
    (store, id)
}

#[test]
fn decodes_instrument_counts_names_flags_and_signed_voice_offsets() {
    let (store, id) = store_for("GENMIDI", &genmidi());
    let bank = store.decode_genmidi(id).unwrap();
    assert_eq!(bank.instruments().len(), 128);
    assert_eq!(bank.percussion().len(), 47);
    assert_eq!(bank.instrument_names().len(), 128);
    assert_eq!(bank.percussion_names().len(), 47);
    let instrument = &bank.instruments()[0];
    assert_eq!(instrument.flags, 5);
    assert_eq!(instrument.fine_tuning, 0xfe);
    assert_eq!(instrument.fixed_note, 60);
    assert!(instrument.is_fixed_pitch());
    assert!(instrument.is_double_voice());
    assert_eq!(instrument.voices[0].base_note_offset, -123);
    assert_eq!(instrument.voices[1].base_note_offset, 321);
    assert_eq!(instrument.voices[0].modulator.tremolo, 1);
    assert_eq!(instrument.voices[0].carrier.level, 13);
    assert_eq!(bank.instrument_names()[0], "instrument-000");
    assert_eq!(bank.percussion_names()[0], "instrument-128");
}

#[test]
fn malformed_or_wrong_magic_bank_has_source_error_and_override_wins() {
    let valid = genmidi();
    let (mut store, base) = store_for("GENMIDI", &valid);
    let mut bad = valid.clone();
    bad[0] = b'X';
    store.mount_wad_bytes("patch.wad", wad(&[("GENMIDI", &bad)])).unwrap();
    let id = store
        .find(Namespace::Global, LumpName::parse("GENMIDI").unwrap())
        .unwrap();
    let error = store.decode_genmidi(id).unwrap_err();
    assert!(std::error::Error::source(&error).is_some());
    assert!(
        matches!(error, ResourceError::AudioDecode { source_label, .. } if source_label == "patch.wad")
    );
    assert_eq!(
        store.decode_genmidi(base).unwrap().instrument_names()[0],
        "instrument-000"
    );

    let (store, id) = store_for("GENMIDI", &valid[..valid.len() - 1]);
    assert!(matches!(
        store.decode_genmidi(id),
        Err(ResourceError::AudioDecode { .. })
    ));
}
