use super::*;
use crate::compat::CompatLevel;
use crate::specials::*;
use redlink_definitions::is_boom_line_special;

fn line(raw: i32, level: CompatLevel) -> LineSpecial {
    decode_line_special(
        raw,
        MapFormat::Doom,
        CompatibilityProfile::new(GameFamily::Doom, level),
    )
}

fn sector(raw: i32, level: CompatLevel) -> SectorSpecial {
    decode_sector_special(
        raw,
        MapFormat::Doom,
        CompatibilityProfile::new(GameFamily::Doom, level),
    )
}

fn door(special: LineSpecial) -> DoorAction {
    match special.action {
        LineAction::Door(door) => door,
        other => panic!("{} is not a door: {other:?}", special.raw),
    }
}

fn trigger(special: LineSpecial) -> (Activation, bool) {
    let trigger = special.trigger.unwrap();
    (trigger.activation, trigger.repeatable)
}

#[test]
fn every_classic_special_except_the_unused_two_is_defined() {
    assert_eq!(line(0, CompatLevel::Doom19), LineSpecial::NONE);
    for raw in 1..=141 {
        let unknown =
            line(raw, CompatLevel::Doom19).action == LineAction::Unknown;
        assert_eq!(unknown, matches!(raw, 78 | 85), "special {raw}");
    }
    assert_eq!(line(142, CompatLevel::Doom19).action, LineAction::Unknown);
}

#[test]
fn doom_1_2_lacks_the_specials_added_in_1_666() {
    for raw in 1..=141 {
        let old = line(raw, CompatLevel::Doom12);
        let new = line(raw, CompatLevel::Doom1666);
        if raw >= 99 {
            assert_eq!(old.action, LineAction::Unknown, "special {raw}");
        } else {
            assert_eq!(old, new, "special {raw}");
        }
    }
}

#[test]
fn classic_triggers_follow_the_released_source() {
    use Activation::{Gun, Manual, Switch, Walk};
    let cases = [
        (1, Manual, true),
        (31, Manual, false),
        (2, Walk, false),
        (105, Walk, true),
        (108, Walk, false),
        (111, Switch, false),
        (114, Switch, true),
        (46, Gun, true),
        (24, Gun, false),
        (52, Walk, true),
        (99, Switch, true),
        (133, Switch, false),
    ];
    for (raw, activation, repeatable) in cases {
        assert_eq!(
            trigger(line(raw, CompatLevel::Doom19)),
            (activation, repeatable),
            "special {raw}"
        );
    }
    let monsters =
        |raw| line(raw, CompatLevel::Doom19).trigger.unwrap().monsters;
    assert!(monsters(1) && monsters(4) && monsters(10) && monsters(39));
    // 46 is the only special a monster's attack can trigger.
    assert!(monsters(46) && !monsters(24) && !monsters(47));
    assert!(!monsters(26) && !monsters(29) && !monsters(31));
    let stall =
        |raw| line(raw, CompatLevel::Doom19).trigger.unwrap().monsters_stall;
    assert!(stall(32) && stall(33) && stall(34));
    assert!(!stall(1) && !stall(26) && !stall(99));
    let teleport = line(125, CompatLevel::Doom19).trigger.unwrap();
    assert!(teleport.monsters && !teleport.players);
}

#[test]
fn classic_doors_carry_their_target_speed_wait_and_lock() {
    let normal = door(line(1, CompatLevel::Doom19));
    assert_eq!(normal.target, SectorTarget::BackSector);
    assert_eq!(normal.kind, DoorKind::OpenWaitClose);
    assert_eq!(normal.speed, 70.0);
    assert_eq!(normal.wait_seconds, 150.0 / 35.0);
    assert_eq!(normal.reuse, ActiveDoorUse::Reverse);
    assert_eq!(door(line(117, CompatLevel::Doom19)).speed, 280.0);
    assert_eq!(
        door(line(31, CompatLevel::Doom19)).reuse,
        ActiveDoorUse::Restart
    );

    let timed = door(line(16, CompatLevel::Doom19));
    assert_eq!(timed.kind, DoorKind::CloseWaitOpen);
    assert_eq!(timed.wait_seconds, 30.0);
    assert_eq!(timed.target, SectorTarget::Tagged);
    assert_eq!(
        door(line(46, CompatLevel::Doom19)).target,
        SectorTarget::Tagged
    );

    let lock = |raw| door(line(raw, CompatLevel::Doom19)).lock;
    let either = |color| Some(KeyLock::Color { color, item: KeyItem::Either });
    assert_eq!(lock(26), either(KeyColor::Blue));
    assert_eq!(lock(27), either(KeyColor::Yellow));
    assert_eq!(lock(28), either(KeyColor::Red));
    assert_eq!(lock(32), either(KeyColor::Blue));
    assert_eq!(lock(33), either(KeyColor::Red));
    assert_eq!(lock(34), either(KeyColor::Yellow));
    assert_eq!(lock(99), either(KeyColor::Blue));
    assert_eq!(lock(135), either(KeyColor::Red));
    assert_eq!(lock(137), either(KeyColor::Yellow));
}

/// The triggers in Boom's reference (`BOOMREF.TXT`).
#[test]
fn numbered_boom_specials_have_the_triggers_of_its_reference() {
    use Activation::{Switch, Walk};
    let groups: [(_, _, &[_]); 4] = [
        (Walk, false, &[40, 142, 143, 144, 145, 146, 199, 200, 219]),
        (
            Walk,
            true,
            &[
                147, 148, 149, 150, 151, 152, 155, 156, 157, 201, 202, 220,
                256, 257,
            ],
        ),
        (
            Switch,
            false,
            &[
                158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169,
                170, 171, 172, 173, 175, 203, 204, 221,
            ],
        ),
        (
            Switch,
            true,
            &[
                176, 177, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187,
                188, 191, 192, 193, 194, 196, 205, 206, 222, 258, 259,
            ],
        ),
    ];
    for (activation, repeatable, numbers) in groups {
        for &raw in numbers {
            let special = line(raw, CompatLevel::Boom);
            assert_eq!(special.raw, raw);
            assert_ne!(special.action, LineAction::Unknown, "special {raw}");
            assert_eq!(trigger(special), (activation, repeatable), "{raw}");
            assert!(!special.trigger.unwrap().monsters, "special {raw}");
            if raw > 141 {
                let doom = line(raw, CompatLevel::Doom19);
                assert_eq!(doom.action, LineAction::Unknown);
            }
        }
    }
}

/// The teleporters in Boom's reference and whom they take.
#[test]
fn numbered_boom_teleporters_take_monsters_or_only_monsters() {
    use Activation::{Switch, Walk};
    use TeleportAction::{Classic, Silent, SilentLine};
    let to_front = SilentLine { reversed: false };
    let to_back = SilentLine { reversed: true };
    for (raw, triggered, players, action) in [
        (174, (Switch, false), true, Classic),
        (195, (Switch, true), true, Classic),
        (207, (Walk, false), true, Silent),
        (208, (Walk, true), true, Silent),
        (209, (Switch, false), true, Silent),
        (210, (Switch, true), true, Silent),
        (243, (Walk, false), true, to_front),
        (244, (Walk, true), true, to_front),
        (262, (Walk, false), true, to_back),
        (263, (Walk, true), true, to_back),
        (264, (Walk, false), false, to_back),
        (265, (Walk, true), false, to_back),
        (266, (Walk, false), false, to_front),
        (267, (Walk, true), false, to_front),
        (268, (Walk, false), false, Silent),
        (269, (Walk, true), false, Silent),
    ] {
        let special = line(raw, CompatLevel::Boom);
        assert_eq!(special.action, LineAction::Teleport(action), "{raw}");
        assert_eq!(trigger(special), triggered, "{raw}");
        let trigger = special.trigger.unwrap();
        assert_eq!((trigger.players, trigger.monsters), (players, true));
        let doom = line(raw, CompatLevel::Doom19);
        assert_eq!(doom.action, LineAction::Unknown);
    }
}

/// The scrolling lines of Boom's reference: what scrolls, and when.
#[test]
fn numbered_boom_scrollers_come_in_three_series() {
    let floor = |scrolls, carries| ScrollEffect::Floor { scrolls, carries };
    let effects = [
        ScrollEffect::Ceiling,
        floor(true, false),
        floor(false, true),
        floor(true, true),
        ScrollEffect::Walls,
    ];
    let mut scrollers = vec![
        (85, ScrollAction::Wall { texels_per_tic: -1, both_sides: false }),
        (255, ScrollAction::WallByOffsets),
    ];
    for (first, drive) in [
        (214, ScrollDrive::Accelerative),
        (245, ScrollDrive::Displacement),
        (250, ScrollDrive::Constant),
    ] {
        scrollers.extend(
            (first..).zip(
                effects.map(|effect| ScrollAction::Tagged { effect, drive }),
            ),
        );
    }
    assert_eq!(scrollers.len(), 17);
    for (raw, action) in scrollers {
        let special = line(raw, CompatLevel::Boom);
        assert_eq!(special.action, LineAction::Scroll(action), "{raw}");
        assert_eq!(special.trigger, None);
        let doom = line(raw, CompatLevel::Doom19);
        assert_eq!(doom.action, LineAction::Unknown, "{raw}");
    }
}

#[test]
fn numbered_boom_specials_give_dooms_actions_new_triggers() {
    for (raw, classic) in [
        (142, 140),
        (155, 9),
        (163, 54),
        (175, 16),
        (184, 25),
        (194, 104),
        (257, 100),
    ] {
        let boom = line(raw, CompatLevel::Boom).action;
        assert_eq!(boom, line(classic, CompatLevel::Doom19).action, "{raw}");
    }
}

#[test]
fn generalized_specials_exist_only_from_boom() {
    // Push-many (DR), fast, open-wait-close, 4 s delay, monsters allowed.
    let raw = 0x3C00 | (1 << 8) | 0x80 | (2 << 3) | 7;
    assert_eq!(line(raw, CompatLevel::FinalDoom).action, LineAction::Unknown);
    let special = line(raw, CompatLevel::Boom);
    assert_eq!(trigger(special), (Activation::Manual, true));
    assert!(special.trigger.unwrap().monsters);
    let action = door(special);
    assert_eq!(action.target, SectorTarget::BackSector);
    assert_eq!(action.kind, DoorKind::OpenWaitClose);
    assert_eq!(action.speed, 8.0 * 35.0);
    assert_eq!(action.wait_seconds, 150.0 / 35.0);
    assert_eq!(action.reuse, ActiveDoorUse::Ignore);

    // Switch-once, slow, close-wait-open, 30 s delay.
    let close = door(line(0x3C00 | (3 << 8) | (2 << 5) | 2, CompatLevel::Boom));
    assert_eq!(close.kind, DoorKind::CloseWaitOpen);
    assert_eq!(close.target, SectorTarget::Tagged);
    assert_eq!(close.wait_seconds, 30.0);
    assert_eq!(close.speed, 70.0);
}

#[test]
fn generalized_locks_distinguish_skulls_unless_told_otherwise() {
    let blue_skull = 0x3800 | (5 << 6) | 0x20 | 2;
    let strict = door(line(blue_skull, CompatLevel::Boom));
    assert_eq!(strict.kind, DoorKind::OpenStay);
    assert_eq!(
        strict.lock,
        Some(KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Skull })
    );
    let lenient = door(line(blue_skull | 0x200, CompatLevel::Boom));
    assert_eq!(
        lenient.lock,
        Some(KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Either })
    );
    assert_eq!(
        door(line(0x3800 | (7 << 6), CompatLevel::Boom)).lock,
        Some(KeyLock::All { by_color: false })
    );
    assert_eq!(door(line(0x3800, CompatLevel::Boom)).lock, Some(KeyLock::Any));
}

#[test]
fn generalized_families_decode_triggers_and_monster_permission() {
    let floor = line(0x6000 | 0x20 | 1, CompatLevel::Mbf21);
    assert!(matches!(floor.action, LineAction::Floor(_)));
    assert_eq!(trigger(floor), (Activation::Walk, true));
    assert!(floor.trigger.unwrap().monsters);
    // A floor that changes textures never admits monsters.
    let changer = line(0x6000 | 0x400 | 0x20, CompatLevel::Mbf21);
    assert!(!changer.trigger.unwrap().monsters);
}

#[test]
fn classic_sector_types_translate_their_effects() {
    let secret = sector(9, CompatLevel::Doom19);
    assert!(secret.secret && secret.recognized);
    let slime = sector(4, CompatLevel::Doom19);
    assert_eq!(slime.light, Some(LightEffect::StrobeFast));
    assert_eq!(
        slime.damage,
        Some(SectorDamage {
            amount: 20,
            suit: SuitProtection::Partial,
            ends_level: false
        })
    );
    assert!(sector(11, CompatLevel::Doom19).damage.unwrap().ends_level);
    assert_eq!(
        sector(14, CompatLevel::Doom19).timed_door,
        Some(TimedDoor::RaiseAfter5Minutes)
    );
    assert!(!sector(18, CompatLevel::Doom19).recognized);
    assert!(!sector(0xC1, CompatLevel::Doom19).recognized);
}

#[test]
fn line_223_sets_friction_under_boom_rules() {
    let friction = line(223, CompatLevel::Boom);
    assert_eq!(friction.action, LineAction::Friction);
    assert_eq!(friction.trigger, None);
    assert_eq!(line(223, CompatLevel::Doom19).action, LineAction::Unknown);
}

#[test]
fn lines_213_and_261_transfer_light_under_boom_rules() {
    for (number, plane) in [(213, LitPlane::Floor), (261, LitPlane::Ceiling)] {
        let light = line(number, CompatLevel::Boom);
        assert_eq!(light.action, LineAction::TransferLight(plane));
        assert_eq!(light.trigger, None);
        let doom = line(number, CompatLevel::Doom19);
        assert_eq!(doom.action, LineAction::Unknown);
    }
}

#[test]
fn every_line_special_of_boom_has_an_action() {
    for number in (0..0x8000).filter(|&raw| is_boom_line_special(raw)) {
        let boom = line(number, CompatLevel::Boom);
        assert_ne!(boom.action, LineAction::Unknown, "{number}");
        let doom = line(number, CompatLevel::Doom19);
        assert_eq!(doom.action, LineAction::Unknown, "{number}");
    }
}

#[test]
fn line_242_transfers_heights_from_the_start() {
    let boom = line(242, CompatLevel::Boom);
    assert_eq!(boom.action, LineAction::TransferHeights);
    assert_eq!(boom.trigger, None);
}

#[test]
fn line_260_is_translucent_under_boom_rules() {
    let boom = line(260, CompatLevel::Boom);
    assert_eq!(boom.action, LineAction::Translucent);
    assert_eq!(boom.trigger, None);
    assert_eq!(line(260, CompatLevel::Doom19).action, LineAction::Unknown);
}

#[test]
fn lines_271_and_272_transfer_the_sky_under_boom_rules() {
    for (number, mirrored) in [(271, false), (272, true)] {
        let boom = line(number, CompatLevel::Boom);
        assert_eq!(boom.action, LineAction::TransferSky { mirrored });
        assert_eq!(boom.trigger, None);
        let doom = line(number, CompatLevel::Doom19);
        assert_eq!(doom.action, LineAction::Unknown);
    }
}

#[test]
fn lines_1024_to_1026_scroll_under_mbf21_s_rules() {
    for (number, drive) in [
        (1024, ScrollDrive::Constant),
        (1025, ScrollDrive::Displacement),
        (1026, ScrollDrive::Accelerative),
    ] {
        let scroll =
            ScrollAction::TaggedWallsByOffsets { drive, both_sides: false };
        let mbf21 = line(number, CompatLevel::Mbf21);
        assert_eq!(mbf21.action, LineAction::Scroll(scroll));
        assert_eq!(mbf21.trigger, None);
        let mbf = line(number, CompatLevel::Mbf);
        assert_eq!(mbf.action, LineAction::Unknown);
    }
}

#[test]
fn id24_s_exits_reset_the_inventory_under_mbf21_s_rules_too() {
    use Activation::{Gun, Switch, Walk};
    for (first, kind) in [(2069, ExitKind::Normal), (2072, ExitKind::Secret)] {
        for (number, activation) in (first..).zip([Walk, Switch, Gun]) {
            for level in [CompatLevel::Mbf21, CompatLevel::Id24] {
                let exit = line(number, level);
                assert_eq!(exit.action, LineAction::ResetExit(kind));
                let trigger = exit.trigger.unwrap();
                assert_eq!(trigger.activation, activation, "line {number}");
                assert!(!trigger.repeatable && !trigger.monsters);
            }
            let mbf = line(number, CompatLevel::Mbf);
            assert_eq!(mbf.action, LineAction::Unknown);
        }
    }
}

#[test]
fn id24_s_music_lines_loop_or_reset_and_count_through_the_triggers() {
    use Activation::{Gun, Switch, Walk};
    for (first, looping, resets) in [
        (2057, true, false),
        (2063, false, false),
        (2087, true, true),
        (2093, false, true),
    ] {
        let triggers = [Walk, Switch, Gun]
            .into_iter()
            .flat_map(|activation| [(activation, false), (activation, true)]);
        for (number, (activation, repeatable)) in (first..).zip(triggers) {
            for level in [CompatLevel::Mbf21, CompatLevel::Id24] {
                let song = line(number, level);
                let change = SongChange { looping, resets };
                assert_eq!(song.action, LineAction::ChangeMusic(change));
                let trigger = song.trigger.unwrap();
                assert_eq!(trigger.activation, activation, "line {number}");
                assert_eq!(trigger.repeatable, repeatable, "line {number}");
                assert!(!trigger.monsters);
            }
            let mbf = line(number, CompatLevel::Mbf);
            assert_eq!(mbf.action, LineAction::Unknown);
        }
    }
}

#[test]
fn id24_s_first_colormap_line_works_from_the_start_and_the_others_when_set_off()
{
    use Activation::{Gun, Switch, Walk};
    let triggers = [Walk, Switch, Gun]
        .into_iter()
        .flat_map(|by| [Some((by, false)), Some((by, true))]);
    for (number, expected) in (2075..).zip([None].into_iter().chain(triggers)) {
        for level in [CompatLevel::Mbf21, CompatLevel::Id24] {
            let colormap = line(number, level);
            assert_eq!(colormap.action, LineAction::SetColormap);
            let trigger = colormap.trigger;
            let when = trigger.map(|it| (it.activation, it.repeatable));
            assert_eq!(when, expected, "line {number}");
        }
        let mbf = line(number, CompatLevel::Mbf);
        assert_eq!(mbf.action, LineAction::Unknown);
    }
}

#[test]
fn lines_224_to_226_push_under_boom_rules() {
    for (number, action) in [
        (224, PushAction::Wind),
        (225, PushAction::Current),
        (226, PushAction::Point),
    ] {
        let push = line(number, CompatLevel::Boom);
        assert_eq!(push.action, LineAction::Push(action));
        assert_eq!(push.trigger, None);
        let doom = line(number, CompatLevel::Doom19);
        assert_eq!(doom.action, LineAction::Unknown);
    }
}

#[test]
fn boom_sector_bits_add_damage_secret_friction_and_pushers() {
    // Flicker light, 10-point damage, secret.
    let mixed = sector(0x80 | (2 << 5) | 1, CompatLevel::Boom);
    assert!(mixed.recognized && mixed.secret);
    assert_eq!(mixed.light, Some(LightEffect::Flicker));
    assert_eq!(mixed.damage.map(|damage| damage.amount), Some(10));
    // Values below 32 keep their classic meaning.
    assert!(sector(9, CompatLevel::Boom).secret);
    // Above 32, low type 9 is not a secret without bit 7.
    assert!(!sector(32 | 9, CompatLevel::Boom).secret);
    // Low type 4 always carries 20-point damage.
    assert_eq!(
        sector(32 | 4, CompatLevel::Boom).damage.map(|d| d.amount),
        Some(20)
    );
    let movers = sector(0x100 | 0x200, CompatLevel::Boom);
    assert!(movers.friction && movers.pushers);
}

#[test]
fn mbf21_sector_bits_add_floors_that_kill() {
    for (bits, floor) in [
        (0, DeadlyFloor::Unprotected),
        (0x20, DeadlyFloor::Always),
        (0x40, DeadlyFloor::Exit(ExitKind::Normal)),
        (0x60, DeadlyFloor::Exit(ExitKind::Secret)),
    ] {
        let raw = 0x1000 | bits | 1;
        let mbf21 = sector(raw, CompatLevel::Mbf21);
        assert_eq!(mbf21.deadly_floor, Some(floor));
        assert_eq!(mbf21.light, Some(LightEffect::Flicker));
        assert!(mbf21.recognized && mbf21.damage.is_none());
        let mbf = sector(raw, CompatLevel::Mbf);
        assert!(!mbf.recognized && mbf.deadly_floor.is_none());
    }
    assert!(sector(0x2000, CompatLevel::Mbf21).kills_monsters);
    assert!(!sector(0x2000, CompatLevel::Mbf).kills_monsters);
}

#[test]
fn other_games_and_formats_have_no_translator_yet() {
    let strife =
        CompatibilityProfile::new(GameFamily::Strife, CompatLevel::Doom19);
    assert_eq!(
        decode_line_special(1, MapFormat::Doom, strife).action,
        LineAction::Unknown
    );
    assert_eq!(
        decode_line_special(1, MapFormat::Hexen, CompatibilityProfile::DEFAULT)
            .action,
        LineAction::Unknown
    );
    assert!(
        !decode_sector_special(
            9,
            MapFormat::Udmf,
            CompatibilityProfile::DEFAULT
        )
        .recognized
    );
}

#[test]
fn classic_runtime_gaps_match_the_inventory() {
    let mut undefined = Vec::new();
    let mut monster_only = Vec::new();
    let mut shot = Vec::new();
    let mut exits = Vec::new();
    for raw in 1..=141 {
        let special = line(raw, CompatLevel::Doom19);
        match special.action {
            LineAction::Unknown => undefined.push(raw),
            LineAction::Teleport(_) if !special.trigger.unwrap().players => {
                monster_only.push(raw)
            }
            LineAction::Exit(_) => exits.push(raw),
            _ if special.trigger.is_some_and(|trigger| {
                trigger.activation == Activation::Gun
            }) =>
            {
                shot.push(raw);
            }
            _ => {}
        }
    }
    assert_eq!(undefined, [78, 85]);
    assert_eq!(monster_only, [125, 126]);
    assert_eq!(shot, [24, 46, 47]);
    assert_eq!(exits, [11, 51, 52, 124]);
}

#[test]
fn specials_44_and_72_lower_the_ceiling_without_damage() {
    for raw in [44, 72] {
        assert_eq!(
            line(raw, CompatLevel::Doom19).action,
            LineAction::Ceiling(CeilingAction::Move(CeilingMove {
                slows: true,
                ..CeilingMove::lower(CeilingTarget::AboveFloor)
            }))
        );
    }
}

#[test]
fn crushers_start_from_walked_lines_except_special_49() {
    for (raw, activation, repeatable) in [
        (6, Activation::Walk, false),
        (25, Activation::Walk, false),
        (49, Activation::Switch, false),
        (73, Activation::Walk, true),
        (77, Activation::Walk, true),
        (141, Activation::Walk, false),
    ] {
        let trigger = line(raw, CompatLevel::Doom19).trigger.unwrap();
        assert_eq!(
            (trigger.activation, trigger.repeatable),
            (activation, repeatable)
        );
    }
}

#[test]
fn classic_crusher_specials_translate_to_damaging_movers() {
    let action = |raw| line(raw, CompatLevel::Doom19).action;
    assert_eq!(
        action(6),
        LineAction::Ceiling(CeilingAction::Crush(CrusherAction::FAST))
    );
    assert_eq!(
        action(25),
        LineAction::Ceiling(CeilingAction::Crush(CrusherAction::CLASSIC))
    );
    assert_eq!(
        action(56),
        LineAction::Floor(
            FloorAction::raise(FloorTarget::BelowLowestCeiling).crushing()
        )
    );
    assert_eq!(
        action(94),
        LineAction::Floor(
            FloorAction::raise(FloorTarget::BelowLowestCeiling).crushing()
        )
    );
}
