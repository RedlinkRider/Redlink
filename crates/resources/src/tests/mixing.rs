use super::*;

/// A palette of greys, each as light as its index.
fn greys() -> Vec<u8> {
    (0..=255).flat_map(|index| [index; 3]).collect()
}

/// A table that shows these shares of the front and the back color.
fn table(front_share: f32, back_share: f32) -> Vec<u8> {
    let mix = |back: u8, front: u8| {
        f32::from(front) * front_share + f32::from(back) * back_share
    };
    (0..=255)
        .flat_map(|back| (0..=255).map(move |front| mix(back, front) as u8))
        .collect()
}

fn store(lumps: &[(&str, &[u8])]) -> (ResourceStore, Palette) {
    let mut store = ResourceStore::new();
    let palettes = greys().repeat(14);
    store.mount_wad_bytes("base.wad", wad(&[("PLAYPAL", &palettes)])).unwrap();
    store.mount_wad_bytes("mix.wad", wad(lumps)).unwrap();
    let (_, palette) = store.decode_game_palettes().unwrap();
    (store, palette)
}

fn assert_close(measured: Translucency, [front, back]: [f32; 2]) {
    let off = [measured.front - front, measured.back - back];
    assert!(off.iter().all(|off| off.abs() < 0.01), "{measured:?}");
}

#[test]
fn a_mixing_table_is_measured_by_its_shares() {
    let (boom, glow) = (table(0.66, 0.34), table(0.3, 0.6));
    let (store, palette) = store(&[("BOOM", &boom), ("GLOW", &glow)]);
    let named =
        |name| store.translucency(LumpName::parse(name).unwrap(), &palette);
    assert_close(named("BOOM").unwrap(), [0.66, 0.34]);
    assert_close(named("GLOW").unwrap(), [0.3, 0.6]);
    assert_eq!(store.default_translucency(&palette), Translucency::default());
}

#[test]
fn a_wad_can_replace_the_usual_table() {
    let (store, palette) = store(&[("TRANMAP", &table(0.2, 0.7))]);
    assert_close(store.default_translucency(&palette), [0.2, 0.7]);
}

#[test]
fn what_is_no_mixing_table_is_not_used() {
    let (store, palette) = store(&[("TRANMAP", &[0; 100])]);
    for name in ["TRANMAP", "MISSING"] {
        let name = LumpName::parse(name).unwrap();
        assert_eq!(store.translucency(name, &palette), None);
    }
    assert_eq!(store.default_translucency(&palette), Translucency::default());
}
