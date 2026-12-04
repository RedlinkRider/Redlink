use super::{
    DoomPickupKind, DoomThingKind, DoomThingSpawnHeight, doom_pickup_kind,
    doom_thing_appearance,
};

#[test]
fn classic_decorations_and_pickups_keep_their_blocking_classification() {
    let pillar = doom_thing_appearance(48).unwrap();
    assert_eq!(pillar.sprite_lump, "ELECA0");
    assert_eq!(pillar.kind, DoomThingKind::Decoration);
    assert!(pillar.blocking);

    let column = doom_thing_appearance(2028).unwrap();
    assert_eq!(column.sprite_lump, "COLUA0");
    assert!(column.blocking);
    assert_eq!((column.blocking_radius, column.blocking_height), (16, 16));

    let barrel = doom_thing_appearance(2035).unwrap();
    assert_eq!(barrel.sprite_lump, "BAR1A0");
    assert!(barrel.blocking);
    assert_eq!((barrel.blocking_radius, barrel.blocking_height), (10, 42));

    let tree = doom_thing_appearance(54).unwrap();
    assert_eq!((tree.blocking_radius, tree.blocking_height), (32, 16));

    let pickup = doom_thing_appearance(2014).unwrap();
    assert_eq!(pickup.sprite_lump, "BON1A0");
    assert_eq!(pickup.kind, DoomThingKind::Pickup);
    assert!(!pickup.blocking);
    assert_eq!((pickup.blocking_radius, pickup.blocking_height), (0, 0));

    let candle = doom_thing_appearance(34).unwrap();
    assert_eq!(candle.sprite_lump, "CANDA0");
    assert_eq!(candle.kind, DoomThingKind::Decoration);
    assert!(!candle.blocking);
}

#[test]
fn unsupported_actor_ids_remain_unclassified_for_the_static_renderer() {
    assert_eq!(doom_thing_appearance(3001), None);
}

#[test]
fn basic_nonweapon_pickups_keep_their_universal_effect_kind() {
    assert_eq!(doom_pickup_kind(2011), Some(DoomPickupKind::Stimpack));
    assert_eq!(doom_pickup_kind(2019), Some(DoomPickupKind::BlueArmor));
    assert_eq!(doom_pickup_kind(2046), Some(DoomPickupKind::RocketBox));
    assert_eq!(doom_pickup_kind(2049), Some(DoomPickupKind::ShellBox));
    assert_eq!(doom_pickup_kind(2025), None);
    assert_eq!(doom_pickup_kind(3001), None);
}

#[test]
fn animated_spawn_pictures_keep_their_source_frames_and_timing() {
    let bonus = doom_thing_appearance(2014).unwrap();
    assert_eq!(bonus.sprite_frames.len(), 6);
    assert_eq!(bonus.sprite_frames[0].sprite_lump, "BON1A0");
    assert_eq!(bonus.sprite_frames[0].duration_tics, 6);
    assert_eq!(bonus.sprite_frames[5].sprite_lump, "BON1B0");

    let barrel = doom_thing_appearance(70).unwrap();
    assert_eq!(barrel.sprite_frames.len(), 3);
    assert_eq!(barrel.sprite_frames[1].sprite_lump, "FCANB0");
    assert_eq!(barrel.sprite_frames[1].duration_tics, 4);

    let static_decoration = doom_thing_appearance(48).unwrap();
    assert!(static_decoration.sprite_frames.is_empty());

    let invulnerability = doom_thing_appearance(2022).unwrap();
    assert_eq!(invulnerability.sprite_lump, "PINVA0");
    assert_eq!(invulnerability.sprite_frames.len(), 4);
    assert_eq!(invulnerability.sprite_frames[3].sprite_lump, "PINVD0");

    let partial_invisibility = doom_thing_appearance(2024).unwrap();
    assert_eq!(partial_invisibility.sprite_lump, "PINSA0");
    assert_eq!(partial_invisibility.sprite_frames.len(), 4);
    assert_eq!(partial_invisibility.sprite_frames[3].sprite_lump, "PINSD0");

    let mega_sphere = doom_thing_appearance(83).unwrap();
    assert_eq!(mega_sphere.sprite_lump, "MEGAA0");
    assert_eq!(mega_sphere.sprite_frames.len(), 4);
    assert_eq!(mega_sphere.sprite_frames[3].sprite_lump, "MEGAD0");
}

#[test]
fn ceiling_decorations_keep_their_source_spawn_height_and_blocking() {
    let hanging_body = doom_thing_appearance(73).unwrap();
    assert_eq!(hanging_body.sprite_lump, "HDB1A0");
    assert!(hanging_body.blocking);
    assert_eq!(
        hanging_body.spawn_height,
        DoomThingSpawnHeight::Ceiling { object_height: 88 }
    );

    let hanging_gibs = doom_thing_appearance(79).unwrap();
    assert!(!hanging_gibs.blocking);
    assert_eq!(hanging_gibs.spawn_height, DoomThingSpawnHeight::Floor);
}
