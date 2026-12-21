//! Guards warmed-up effect and OPL rendering against heap activity.

use std::alloc::System;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;

use redlink_audio::{Mixer, MusicPlayer, MusicScore};
use redlink_resources::{LumpName, Namespace, ResourceStore};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn wad(lumps: &[(&str, &[u8])]) -> Vec<u8> {
    let data_len: usize = lumps.iter().map(|(_, data)| data.len()).sum();
    let directory = 12 + data_len;
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&(lumps.len() as i32).to_le_bytes());
    bytes.extend_from_slice(&(directory as i32).to_le_bytes());
    let mut offset = 12_i32;
    for (_, data) in lumps {
        bytes.extend_from_slice(data);
    }
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as i32).to_le_bytes());
        let mut encoded = [0; 8];
        if let Some(name_bytes) = encoded.get_mut(..name.len()) {
            name_bytes.copy_from_slice(name.as_bytes());
        }
        bytes.extend_from_slice(&encoded);
        offset += data.len() as i32;
    }
    bytes
}

fn generated_bank() -> Vec<u8> {
    let mut bytes = vec![0; 8 + 175 * 36 + 175 * 32];
    if let Some(magic) = bytes.get_mut(..8) {
        magic.copy_from_slice(b"#OPL_II#");
    }
    for index in 0..175 {
        let record = 8 + index * 36;
        if let Some(byte) = bytes.get_mut(record + 2) {
            *byte = 128;
        }
        if let Some(byte) = bytes.get_mut(record + 3) {
            *byte = 60;
        }
        for voice in [record + 4, record + 20] {
            if let Some(operator) = bytes.get_mut(voice..voice + 6) {
                operator.copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
            }
            if let Some(byte) = bytes.get_mut(voice + 6) {
                *byte = 1;
            }
            if let Some(operator) = bytes.get_mut(voice + 7..voice + 13) {
                operator.copy_from_slice(&[0x21, 0xf2, 0x74, 0, 0, 0]);
            }
        }
    }
    bytes
}

fn generated_sound() -> Vec<u8> {
    let mut bytes = 3_u16.to_le_bytes().to_vec();
    bytes.extend_from_slice(&11_025_u16.to_le_bytes());
    bytes.extend_from_slice(&(20_032_u32).to_le_bytes());
    bytes.extend_from_slice(&[0x80; 16]);
    bytes.extend((0..20_000).map(|index| (index % 256) as u8));
    bytes.extend_from_slice(&[0x80; 16]);
    bytes
}

fn generated_mus() -> Vec<u8> {
    let events = [0x91, 0xbc, 110, 4, 0x81, 60, 4, 0x60];
    let mut bytes = b"MUS\x1a".to_vec();
    bytes.extend_from_slice(&(events.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 6]);
    bytes.extend_from_slice(&events);
    bytes
}

#[test]
fn warmed_up_mixer_and_looping_music_render_without_heap_activity() {
    let wad = wad(&[
        ("GENMIDI", &generated_bank()),
        ("D_MUSIC", &generated_mus()),
        ("DSOUND", &generated_sound()),
    ]);
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("generated.wad", wad).unwrap();
    let lump = |name| LumpName::parse(name).unwrap();
    let bank_id = store.find(Namespace::Global, lump("GENMIDI")).unwrap();
    let music_id = store.find(Namespace::Global, lump("D_MUSIC")).unwrap();
    let sound_id = store.find(Namespace::Global, lump("DSOUND")).unwrap();
    let bank = Arc::new(store.decode_genmidi(bank_id).unwrap());
    let source = store.decode_mus_score(music_id).unwrap();
    let score = Arc::new(MusicScore::from_mus(&source, 48_000).unwrap());
    let sound = Arc::new(store.decode_dmx_sound(sound_id).unwrap());

    let mut player = MusicPlayer::opl(score, bank, true);
    let mut mixer = Mixer::new(
        NonZeroU32::new(48_000).unwrap(),
        NonZeroUsize::new(4).unwrap(),
    );
    mixer.play(Arc::clone(&sound), [0.5, 0.5]).unwrap();
    let mut music_frames = [[0.0; 2]; 257];
    let mut effect_frames = [[0.0; 2]; 257];

    player.render(&mut music_frames);
    mixer.render(&mut effect_frames);
    // The counts cover the whole process, and the test harness allocates on
    // another thread. The renderers' own heap activity is in every round.
    let quietest = (0..8)
        .map(|_| {
            let region = Region::new(ALLOCATOR);
            for _ in 0..32 {
                player.render(&mut music_frames);
                mixer.render(&mut effect_frames);
            }
            let stats = region.change();
            stats.allocations + stats.reallocations + stats.deallocations
        })
        .min();
    assert_eq!(quietest, Some(0));
}
