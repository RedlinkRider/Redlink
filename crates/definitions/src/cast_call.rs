//! Doom II's cast call: who walks on, in order, and the language string
//! naming each. Source: `castorder` in `F_StartCast`.

use crate::actors::ActorClass;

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

#[cfg(test)]
mod tests {
    use super::CAST_CALL;

    #[test]
    fn every_member_is_named_and_can_walk_attack_and_die() {
        assert_eq!(CAST_CALL.len(), 17);
        for member in CAST_CALL {
            assert!(crate::GameMission::DoomII.string(member.name).is_some());
            let states = member.class.definition().states;
            assert!(states.see.is_some() && states.death.is_some());
            assert!(states.melee.is_some() || states.missile.is_some());
        }
    }
}
