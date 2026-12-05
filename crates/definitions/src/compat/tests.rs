use super::{
    CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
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
