use super::{
    CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
    is_boom_line_special, is_boom_sector_special,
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
fn unconfigured_standards_have_no_runtime_parameters() {
    for level in [CompatLevel::Mbf, CompatLevel::Mbf21, CompatLevel::Id24] {
        let profile = CompatibilityProfile::new(GameFamily::Doom, level);
        assert!(!profile.level.has_parameters());
    }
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
