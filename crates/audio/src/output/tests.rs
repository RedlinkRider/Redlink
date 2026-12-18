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
    store.mount_wad_bytes("out.wad", wad("DS_TEST", &lump)).unwrap();
    let id = store
        .find(
            redlink_resources::Namespace::Global,
            redlink_resources::LumpName::parse("DS_TEST").unwrap(),
        )
        .unwrap();
    Arc::new(store.decode_dmx_sound(id).unwrap())
}

fn runtime(channels: u16, capacity: usize) -> (Runtime, Producer<Command>) {
    let (producer, consumer) = RingBuffer::new(1);
    let runtime = Runtime::new(
        std::num::NonZeroU32::new(8000).unwrap(),
        channels,
        NonZeroUsize::new(capacity).unwrap(),
        consumer,
    );
    (runtime, producer)
}

#[test]
fn command_queue_is_bounded_and_render_applies_queued_controls() {
    let (mut runtime, mut producer) = runtime(2, 1);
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
    let (mut mono, mut producer) = runtime(1, 1);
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
    let (mut surround, _) = runtime(4, 1);
    let mut samples = [1.0_f32; 6];
    surround.render(&mut samples);
    assert_eq!(samples, [0.0; 6]);
}

#[test]
fn callback_converts_float_mix_to_integer_device_samples() {
    let (mut runtime, mut producer) = runtime(2, 1);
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
