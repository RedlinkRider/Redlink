use super::*;

fn wad(data: &[u8]) -> Vec<u8> {
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&1_i32.to_le_bytes());
    bytes.extend_from_slice(&(12_i32 + data.len() as i32).to_le_bytes());
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(&12_i32.to_le_bytes());
    bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
    let mut name = [0; 8];
    name[..7].copy_from_slice(b"GENMIDI");
    bytes.extend_from_slice(&name);
    bytes
}

fn bank() -> Arc<GenmidiBank> {
    let mut data = vec![0; 8 + 175 * 36 + 175 * 32];
    data[..8].copy_from_slice(b"#OPL_II#");
    let records = 8;
    for index in 0..175 {
        let record = records + index * 36;
        data[record + 2] = 128;
        data[record + 3] = 60;
        for voice in [record + 4, record + 20] {
            data[voice..voice + 6]
                .copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
            data[voice + 6] = 1;
            data[voice + 7..voice + 13]
                .copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
            data[voice + 14..voice + 16].copy_from_slice(&12_i16.to_le_bytes());
        }
    }
    data[8..10].copy_from_slice(&1_u16.to_le_bytes());
    data[44..46].copy_from_slice(&4_u16.to_le_bytes());
    let percussion = records + 128 * 36;
    data[percussion..percussion + 2].copy_from_slice(&2_u16.to_le_bytes());
    let names = records + 175 * 36;
    for index in 0..175 {
        let name = format!("patch-{index:03}");
        let offset = names + index * 32;
        data[offset..offset + name.len()].copy_from_slice(name.as_bytes());
    }
    let mut resources = redlink_resources::ResourceStore::new();
    resources.mount_wad_bytes("bank.wad", wad(&data)).unwrap();
    let id = resources
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse("GENMIDI").unwrap(),
        )
        .unwrap();
    Arc::new(resources.decode_genmidi(id).unwrap())
}

fn synth() -> OplSynth {
    OplSynth::new(bank(), NonZeroU32::new(48_000).unwrap())
}

#[test]
fn note_on_generates_finite_audible_stereo_and_invalid_channels_are_ignored() {
    let mut synth = synth();
    synth.handle(16, MidiChannelMessage::NoteOn { key: 60, velocity: 127 });
    assert!(synth.voices.iter().all(Option::is_none));
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 127 });
    assert_eq!(synth.voices.iter().flatten().count(), 1);
    let mut output = [[0.0; 2]; 4096];
    synth.render(&mut output);
    assert!(output.iter().flatten().all(|sample| sample.is_finite()));
    assert!(output.iter().flatten().any(|sample| sample.abs() > 0.0001));
}

#[test]
fn program_selection_double_voice_and_percussion_use_expected_patches() {
    let mut synth = synth();
    synth.handle(0, MidiChannelMessage::ProgramChange { program: 1 });
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    let voices: Vec<_> = synth.voices.iter().flatten().collect();
    assert_eq!(voices.len(), 2);
    assert!(voices.iter().all(|voice| voice.instrument.flags == 4));
    assert_eq!(
        voices.iter().map(|voice| voice.voice_index).collect::<Vec<_>>(),
        [0, 1]
    );

    synth.handle(9, MidiChannelMessage::NoteOn { key: 35, velocity: 100 });
    assert!(
        synth
            .voices
            .iter()
            .flatten()
            .any(|voice| voice.channel == 9 && voice.instrument.flags == 2)
    );
}

#[test]
fn note_off_and_sustain_update_voice_lifetime_and_reset_clears_state() {
    let mut synth = synth();
    synth.handle(
        0,
        MidiChannelMessage::Controller { controller: 64, value: 127 },
    );
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    synth.handle(0, MidiChannelMessage::NoteOff { key: 60, velocity: 0 });
    assert!(synth.voices.iter().flatten().any(|voice| !voice.key_down));
    synth
        .handle(0, MidiChannelMessage::Controller { controller: 64, value: 0 });
    let mut output = [[0.0; 2]; 4096];
    synth.render(&mut output);
    synth.reset();
    assert!(synth.voices.iter().all(Option::is_none));
}

#[test]
fn fixed_pitch_uses_declared_note_despite_instrument_base_offset() {
    let mut synth = synth();
    synth.handle(0, MidiChannelMessage::NoteOn { key: 48, velocity: 100 });
    let voice = synth.voices.iter().flatten().next().unwrap();
    assert_eq!(voice.key, 60);
}

#[test]
fn immediate_retrigger_waits_for_the_key_on_delay() {
    let mut synth = synth();
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    let delay = key_on_delay(48_000) as usize;
    let mut initial = vec![[0.0; 2]; delay];
    synth.render(&mut initial);
    assert!(synth.chip.channel_state(0).unwrap().key_on);
    synth.handle(0, MidiChannelMessage::NoteOff { key: 60, velocity: 0 });
    assert!(!synth.chip.channel_state(0).unwrap().key_on);
    synth.handle(0, MidiChannelMessage::NoteOn { key: 62, velocity: 100 });
    assert!(!synth.chip.channel_state(0).unwrap().key_on);
    let mut before_key_on = vec![[0.0; 2]; delay - 1];
    synth.render(&mut before_key_on);
    assert!(!synth.chip.channel_state(0).unwrap().key_on);
    let mut key_on = [[0.0; 2]; 1];
    synth.render(&mut key_on);
    assert!(synth.chip.channel_state(0).unwrap().key_on);
}

#[test]
fn volume_and_aftertouch_updates_preserve_held_key_on() {
    let mut synth = synth();
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    let mut frames = vec![[0.0; 2]; key_on_delay(48_000) as usize];
    synth.render(&mut frames);
    assert!(synth.chip.channel_state(0).unwrap().key_on);
    synth
        .handle(0, MidiChannelMessage::Controller { controller: 7, value: 64 });
    synth.handle(0, MidiChannelMessage::Aftertouch { key: 60, velocity: 80 });
    synth.handle(0, MidiChannelMessage::ChannelAftertouch { velocity: 70 });
    assert!(synth.chip.channel_state(0).unwrap().key_on);
}

#[test]
fn odd_fine_tuning_bytes_share_the_same_integer_semitone_step() {
    let mut first = bank().instruments()[0];
    let mut second = first;
    first.fine_tuning = 128;
    second.fine_tuning = 129;
    let voice = |instrument| VoiceState {
        channel: 0,
        key: 60,
        midi_key: 60,
        velocity: 100,
        instrument,
        voice_index: 1,
        key_down: true,
        age: 0,
    };
    assert_eq!(
        frequency_values(1, voice(first), 8192, true),
        frequency_values(1, voice(second), 8192, true)
    );
}

#[test]
fn reset_controllers_releases_notes_held_by_sustain() {
    let mut synth = synth();
    synth.handle(
        0,
        MidiChannelMessage::Controller { controller: 64, value: 127 },
    );
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    synth.handle(0, MidiChannelMessage::NoteOff { key: 60, velocity: 0 });
    assert!(
        synth
            .voices
            .iter()
            .flatten()
            .any(|voice| voice.channel == 0 && !voice.key_down)
    );
    synth.handle(
        0,
        MidiChannelMessage::Controller { controller: 121, value: 0 },
    );
    assert!(!synth.voices.iter().flatten().any(|voice| voice.channel == 0));
}

#[test]
fn all_sound_off_silences_carrier_and_pitch_bend_note_off_preserves_frequency()
{
    let mut synth = synth();
    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    synth.handle(
        0,
        MidiChannelMessage::Controller { controller: 120, value: 0 },
    );
    assert!(synth.voices.iter().all(Option::is_none));
    assert_eq!(synth.chip.operator_state(3).unwrap().total_level, 63);

    synth.handle(0, MidiChannelMessage::NoteOn { key: 60, velocity: 100 });
    synth.handle(0, MidiChannelMessage::PitchBend { value: 12_000 });
    let before = synth.chip.channel_state(0).unwrap();
    synth.handle(0, MidiChannelMessage::NoteOff { key: 60, velocity: 0 });
    let after = synth.chip.channel_state(0).unwrap();
    assert_eq!((after.f_number, after.block), (before.f_number, before.block));
    assert!(!after.key_on);
}

#[test]
fn dmx_pitch_is_one_octave_above_midi_concert_pitch() {
    let voice = VoiceState {
        channel: 0,
        key: 69,
        midi_key: 69,
        velocity: 100,
        instrument: bank().instruments()[0],
        voice_index: 0,
        key_down: true,
        age: 0,
    };
    let (_, low, _, high) = frequency_values(0, voice, 8192, true).unwrap();
    let fnum = u16::from(low) | (u16::from(high & 3) << 8);
    let block = (high >> 2) & 7;
    let hz = f32::from(fnum)
        * CHIP_SAMPLE_RATE as f32
        * 2.0f32.powi(i32::from(block) - 20);
    assert!((hz - 880.0).abs() < 1.0, "{hz}");
}

#[test]
fn operator_levels_follow_dmx_attenuation() {
    assert_eq!(adjust_level(0, 1.0), 0);
    assert_eq!(adjust_level(0, 0.5), 16);
    assert_eq!(adjust_level(30, 0.5), 30);
    assert_eq!(adjust_level(0, 0.0), 63);
}
