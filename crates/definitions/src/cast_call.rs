//! Doom II's cast call: who walks on, in order, and the language string
//! naming each. Source: `castorder` in `F_StartCast`.

use crate::actors::ActorClass;
use crate::{SoundEffect, StateId};

/// One actor in the cast call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CastMember {
    /// Actor class whose death and attack states are shown for this cast member.
    pub class: ActorClass,
    /// GameMission string of the name shown beneath it.
    pub name: &'static str,
}

const fn member(class: ActorClass, name: &'static str) -> CastMember {
    CastMember { class, name }
}

/// The cast in the order it walks on; it starts over after the last.
pub const CAST_CALL: &[CastMember] = &[
    member(ActorClass::ZombieMan, "CC_ZOMBIE"),
    member(ActorClass::ShotgunGuy, "CC_SHOTGUN"),
    member(ActorClass::ChaingunGuy, "CC_HEAVY"),
    member(ActorClass::DoomImp, "CC_IMP"),
    member(ActorClass::Demon, "CC_DEMON"),
    member(ActorClass::LostSoul, "CC_LOST"),
    member(ActorClass::Cacodemon, "CC_CACO"),
    member(ActorClass::HellKnight, "CC_HELL"),
    member(ActorClass::BaronOfHell, "CC_BARON"),
    member(ActorClass::Arachnotron, "CC_ARACH"),
    member(ActorClass::PainElemental, "CC_PAIN"),
    member(ActorClass::Revenant, "CC_REVEN"),
    member(ActorClass::Fatso, "CC_MANCU"),
    member(ActorClass::Archvile, "CC_ARCH"),
    member(ActorClass::SpiderMastermind, "CC_SPIDER"),
    member(ActorClass::Cyberdemon, "CC_CYBER"),
    member(ActorClass::DoomPlayer, "CC_HERO"),
];

/// The sound the cast plays on entering a state, for the attacks that have
/// one. Source: the sounds in `F_CastTicker`.
///
/// ```
/// use redlink_definitions::{SoundEffect, StateId, cast_sound};
///
/// // S_POSS_ATK2, the zombieman's shot.
/// assert_eq!(cast_sound(StateId(185)), Some(SoundEffect::Pistol));
/// assert_eq!(cast_sound(StateId(184)), None);
/// ```
#[must_use]
pub const fn cast_sound(state: StateId) -> Option<SoundEffect> {
    Some(match state.0 {
        // S_PLAY_ATK1.
        154 => SoundEffect::SuperShotgun,
        // S_POSS_ATK2.
        185 => SoundEffect::Pistol,
        // S_SPOS_ATK2, S_CPOS_ATK2 to 4, S_SPID_ATK2 and 3.
        218 | 417..=419 | 616 | 617 => SoundEffect::Shotgun,
        // S_VILE_ATK2.
        256 => SoundEffect::Monster("DSVILATK"),
        // S_SKEL_FIST2, S_SKEL_FIST4 and S_SKEL_MISS2.
        336 => SoundEffect::Monster("DSSKESWG"),
        338 => SoundEffect::Monster("DSSKEPCH"),
        340 => SoundEffect::Monster("DSSKEATK"),
        // S_FATT_ATK2, 5 and 8, S_HEAD_ATK2, S_BOSS_ATK2 and S_BOS2_ATK2.
        377 | 380 | 383 | 505 | 538 | 567 => SoundEffect::Monster("DSFIRSHT"),
        // S_TROO_ATK3.
        454 => SoundEffect::Monster("DSCLAW"),
        // S_SARG_ATK2.
        486 => SoundEffect::Monster("DSSGTATK"),
        // S_SKULL_ATK2 and S_PAIN_ATK3.
        590 | 710 => SoundEffect::Monster("DSSKLATK"),
        // S_BSPI_ATK2.
        648 => SoundEffect::Plasma,
        // S_CYBER_ATK2, 4 and 6.
        685 | 687 | 689 => SoundEffect::Rocket,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::CAST_CALL;
    use crate::{GameDefinitions, StateId};

    #[test]
    fn every_member_is_named_and_can_walk_attack_and_die() {
        assert_eq!(CAST_CALL.len(), 17);
        for member in CAST_CALL {
            assert!(crate::GameMission::DoomII.string(member.name).is_some());
            let states = GameDefinitions::builtin().actor(member.class).states;
            assert!(![states.see, states.death].contains(&StateId::NULL));
            assert_ne!([states.melee, states.missile], [StateId::NULL; 2]);
        }
    }
}
