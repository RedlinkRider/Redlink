use super::{
    DoomPickupKind, DoomThingKind, DoomThingSpawnHeight,
    doom_monster_definition, doom_pickup_kind, doom_thing_appearance,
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

    assert_eq!(doom_thing_appearance(2035), None);
    let barrel = doom_monster_definition(2035).unwrap();
    assert_eq!((barrel.sprite, barrel.frame), ("BAR1", 'A'));
    assert_eq!((barrel.radius, barrel.height), (10, 42));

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
    assert_eq!(doom_pickup_kind(2022), Some(DoomPickupKind::Invulnerability));
    assert_eq!(doom_pickup_kind(2023), Some(DoomPickupKind::Berserk));
    assert_eq!(doom_pickup_kind(2024), Some(DoomPickupKind::Invisibility));
    assert_eq!(doom_pickup_kind(2025), Some(DoomPickupKind::RadiationSuit));
    assert_eq!(doom_pickup_kind(2026), Some(DoomPickupKind::ComputerMap));
    assert_eq!(doom_pickup_kind(2046), Some(DoomPickupKind::RocketBox));
    assert_eq!(
        doom_pickup_kind(2045),
        Some(DoomPickupKind::LightAmplification)
    );
    assert_eq!(doom_pickup_kind(2049), Some(DoomPickupKind::ShellBox));
    assert_eq!(doom_pickup_kind(83), Some(DoomPickupKind::MegaSphere));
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
fn animated_decorations_keep_each_spawn_cycle_and_duration() {
    let cycles: &[(u16, &[&str], &[u8])] = &[
        (26, &["POL6A0", "POL6B0"], &[6, 8]),
        (29, &["POL3A0", "POL3B0"], &[6, 6]),
        (36, &["COL5A0", "COL5B0"], &[14, 14]),
        (41, &["CEYEA0", "CEYEB0", "CEYEC0", "CEYEB0"], &[6, 6, 6, 6]),
        (42, &["FSKUA0", "FSKUB0", "FSKUC0"], &[6, 6, 6]),
        (44, &["TBLUA0", "TBLUB0", "TBLUC0", "TBLUD0"], &[4, 4, 4, 4]),
        (45, &["TGRNA0", "TGRNB0", "TGRNC0", "TGRND0"], &[4, 4, 4, 4]),
        (46, &["TREDA0", "TREDB0", "TREDC0", "TREDD0"], &[4, 4, 4, 4]),
        (49, &["GOR1A0", "GOR1B0", "GOR1C0", "GOR1B0"], &[10, 15, 8, 6]),
        (55, &["SMBTA0", "SMBTB0", "SMBTC0", "SMBTD0"], &[4, 4, 4, 4]),
        (56, &["SMGTA0", "SMGTB0", "SMGTC0", "SMGTD0"], &[4, 4, 4, 4]),
        (57, &["SMRTA0", "SMRTB0", "SMRTC0", "SMRTD0"], &[4, 4, 4, 4]),
        (63, &["GOR1A0", "GOR1B0", "GOR1C0", "GOR1B0"], &[10, 15, 8, 6]),
        (85, &["TLMPA0", "TLMPB0", "TLMPC0", "TLMPD0"], &[4, 4, 4, 4]),
        (86, &["TLP2A0", "TLP2B0", "TLP2C0", "TLP2D0"], &[4, 4, 4, 4]),
    ];
    for (type_id, expected_lumps, expected_tics) in cycles {
        let appearance = doom_thing_appearance(*type_id).unwrap();
        assert_eq!(
            appearance
                .sprite_frames
                .iter()
                .map(|frame| frame.sprite_lump)
                .collect::<Vec<_>>(),
            *expected_lumps,
            "editor number {type_id} frame lumps"
        );
        assert_eq!(
            appearance
                .sprite_frames
                .iter()
                .map(|frame| frame.duration_tics)
                .collect::<Vec<_>>(),
            *expected_tics,
            "editor number {type_id} frame durations"
        );
    }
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

#[test]
fn doom_monsters_come_from_their_actor_definitions() {
    let shotgun_guy = doom_monster_definition(9).unwrap();
    assert_eq!(
        (shotgun_guy.sprite, shotgun_guy.frame, shotgun_guy.health),
        ("SPOS", 'A', 30)
    );
    let spectre = doom_monster_definition(58).unwrap();
    assert_eq!((spectre.sprite, spectre.radius), ("SARG", 30));
    for type_id in [3004, 9, 3001, 3002, 58, 3005, 3003, 3006, 7, 16] {
        let monster = doom_monster_definition(type_id).unwrap();
        let actor = redlink_definitions::GameDefinitions::builtin()
            .map_actor(type_id)
            .unwrap();
        assert_eq!(
            (
                i32::from(monster.health),
                f64::from(monster.radius),
                f64::from(monster.height)
            ),
            (actor.health, actor.radius, actor.height),
            "editor number {type_id}"
        );
    }
}

#[test]
fn doom_ii_monsters_keep_their_spawn_data() {
    let revenant = doom_monster_definition(66).unwrap();
    assert_eq!((revenant.sprite, revenant.health), ("SKEL", 300));
    assert_eq!(doom_monster_definition(2014), None);
}

#[test]
fn weapon_pickups_show_their_sprite_and_give_their_weapon() {
    use redlink_definitions::actors::WeaponType;
    for (editor_number, sprite, weapon) in [
        (82, "SGN2A0", WeaponType::SuperShotgun),
        (2001, "SHOTA0", WeaponType::Shotgun),
        (2002, "MGUNA0", WeaponType::Chaingun),
        (2003, "LAUNA0", WeaponType::RocketLauncher),
        (2004, "PLASA0", WeaponType::PlasmaRifle),
        (2005, "CSAWA0", WeaponType::Chainsaw),
        (2006, "BFUGA0", WeaponType::Bfg9000),
    ] {
        let appearance = doom_thing_appearance(editor_number).unwrap();
        assert_eq!(appearance.sprite_lump, sprite);
        assert_eq!(appearance.kind, DoomThingKind::Pickup);
        assert_eq!(
            doom_pickup_kind(editor_number),
            Some(DoomPickupKind::Weapon(weapon))
        );
    }
}

#[test]
fn bright_spawn_pictures_keep_their_full_brightness() {
    let bright_frames = |editor_number| {
        doom_thing_appearance(editor_number)
            .unwrap()
            .sprite_frames
            .iter()
            .map(|frame| frame.bright)
            .collect::<Vec<_>>()
    };
    assert_eq!(bright_frames(5), [false, true]);
    assert_eq!(bright_frames(2018), [false, true]);
    assert_eq!(bright_frames(2045), [true, false]);
    assert_eq!(bright_frames(29), [true, true]);
    assert_eq!(bright_frames(86), [true; 4]);
    assert!(bright_frames(2013).iter().all(|bright| *bright));
    assert!(bright_frames(2014).iter().all(|bright| !bright));
    for (editor_number, bright) in [(34, true), (2028, true), (2025, true)] {
        assert_eq!(
            doom_thing_appearance(editor_number).unwrap().bright,
            bright
        );
    }
    assert!(!doom_thing_appearance(2011).unwrap().bright);
}
