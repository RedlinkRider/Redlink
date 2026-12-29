use super::{
    CompatLevel, CompatOption, CompatOptions, CompatibilityProfile,
    CompatibilityStandard, GameFamily, is_boom_line_special,
    is_boom_sector_special,
};

#[test]
fn historical_doom_levels_are_vanilla_standard_variants() {
    for level in [
        CompatLevel::Doom12,
        CompatLevel::Doom1666,
        CompatLevel::Doom19,
        CompatLevel::UltimateDoom,
        CompatLevel::FinalDoom,
    ] {
        assert_eq!(level.standard(), CompatibilityStandard::Vanilla);
    }
}

#[test]
fn later_feature_standards_remain_distinct() {
    assert_eq!(CompatLevel::Boom.standard(), CompatibilityStandard::Boom);
    assert_eq!(CompatLevel::Mbf.standard(), CompatibilityStandard::Mbf);
    assert_eq!(CompatLevel::Mbf21.standard(), CompatibilityStandard::Mbf21);
    assert_eq!(CompatLevel::Id24.standard(), CompatibilityStandard::Id24);
}

#[test]
fn id24_has_everything_of_the_standards_before_it() {
    let profile =
        CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Id24);
    assert!(profile.has_doom_1666_specials());
    assert!(profile.has_generalized_specials());
    assert!(profile.has_texture_definition_lumps());
    assert!(profile.has_mbf21_specials());
}

#[test]
fn default_profile_selects_vanilla_doom_19() {
    assert_eq!(CompatibilityProfile::DEFAULT.level, CompatLevel::Doom19);
    assert_eq!(
        CompatibilityProfile::DEFAULT.level.standard(),
        CompatibilityStandard::Vanilla
    );
}

#[test]
fn mover_slot_ownership_and_zero_tag_targeting_keep_their_classic_rules() {
    for (level, classic) in [
        (CompatLevel::Doom12, true),
        (CompatLevel::Doom1666, true),
        (CompatLevel::Doom19, true),
        (CompatLevel::UltimateDoom, true),
        (CompatLevel::FinalDoom, true),
        (CompatLevel::Boom, false),
        (CompatLevel::Mbf, false),
        (CompatLevel::Mbf21, false),
        (CompatLevel::Id24, false),
    ] {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        assert_eq!(profile.shares_sector_mover_slot(), classic, "{level:?}");
        assert_eq!(
            profile.zero_tag_selects_untagged_sectors(),
            classic,
            "{level:?}"
        );
    }
}

#[test]
fn boom_specials_leave_out_every_classic_number() {
    for raw in (0..=77).chain(79..=84).chain(86..=141) {
        assert!(!is_boom_line_special(raw), "{raw}");
    }
    for raw in [78, 85, 142, 269, 271, 272, 0x2F80, 0x7FFF] {
        assert!(is_boom_line_special(raw), "{raw}");
    }
    for raw in [270, 273, 0x2F7F, 0x8000, 0xFFFF] {
        assert!(!is_boom_line_special(raw), "{raw}");
    }
    for (raw, boom) in [(17, false), (31, false), (32, true), (1023, true)] {
        assert_eq!(is_boom_sector_special(raw), boom, "{raw}");
    }
    assert!(!is_boom_sector_special(1024));
}

#[test]
fn options_restore_and_remove_doom_rules_from_boom_on() {
    let on = CompatOptions::default().with(CompatOption::Floors, true);
    let off = CompatOptions::default().with(CompatOption::Telefrag, false);
    for (level, classic, telefrag) in [
        (CompatLevel::Doom19, true, true),
        (CompatLevel::Boom, false, true),
        (CompatLevel::Mbf, false, false),
        (CompatLevel::Mbf21, false, false),
    ] {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        assert_eq!(profile.planes_hold_at_obstacles(), !classic, "{level:?}");
        assert_eq!(profile.only_cube_monsters_telefrag(), !telefrag);
        let restored = profile.with_options(on);
        assert!(!restored.planes_hold_at_obstacles(), "{level:?}");
        assert!(restored.changing_platforms_retry(), "{level:?}");
        // Doom's own rules ignore the lump.
        assert_eq!(
            profile.with_options(off).only_cube_monsters_telefrag(),
            !classic,
            "{level:?}"
        );
    }
}

#[test]
fn a_wad_sets_options_only_from_the_level_that_brought_them() {
    let options = CompatOptions::default()
        .with(CompatOption::HelpFriends, true)
        .with(CompatOption::MonsterInfighting, false)
        .with(CompatOption::MonstersRemember, false);
    for (level, remember, infight, help) in [
        (CompatLevel::Doom19, false, true, false),
        (CompatLevel::Boom, false, true, false),
        (CompatLevel::Mbf, false, false, true),
        (CompatLevel::Mbf21, false, false, true),
    ] {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        assert!(profile.monsters_infight(), "{level:?}");
        assert!(!profile.monsters_help_friends(), "{level:?}");
        let remembers = level != CompatLevel::Doom19;
        assert_eq!(profile.monsters_remember_enemies(), remembers);
        let set = profile.with_options(options);
        assert_eq!(set.monsters_remember_enemies(), remember, "{level:?}");
        assert_eq!(set.monsters_infight(), infight, "{level:?}");
        assert_eq!(set.monsters_help_friends(), help, "{level:?}");
    }
}

#[test]
fn a_wad_can_give_the_reserved_line_flag_no_meaning() {
    let kept =
        CompatOptions::default().with(CompatOption::ReservedLineFlag, false);
    for (level, flags) in
        [(CompatLevel::Boom, 0xA04), (CompatLevel::Mbf21, 0x3A04)]
    {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        assert_eq!(profile.line_flags(0x3A04), 0x4, "{level:?}");
        let profile = profile.with_options(kept);
        assert_eq!(profile.line_flags(0x3A04), flags, "{level:?}");
    }
}
