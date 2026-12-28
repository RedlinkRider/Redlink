//! Classic action functions that actor states run on entry.

use super::fatso::FatVolley;
use super::flags::FlagWords;
use super::jumps::is_jump;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeActor, RuntimeLevel,
    SightBody, SoundEvent, SoundOrigin, approx_distance,
};
use redlink_definitions::actors::{
    ActionFunction, ActorClass, Mbf21Flag, StateLabel,
};
use redlink_definitions::{
    ActorSounds, GameDefinitions, SoundEffect, SoundId, StateId,
};

/// `Chase` calls a monster that found the player keeps after it, in MBF.
/// Source: `P_LookForPlayers`.
const PLAYER_THRESHOLD: u8 = 60;
/// Distance within which a monster notices a player behind it, in map units.
const MELEE_RANGE: f64 = 64.0;

impl RuntimeLevel {
    pub(super) fn call_action(
        &mut self,
        id: ActorId,
        action: ActionFunction,
        player: Option<SightBody>,
    ) {
        match action {
            ActionFunction::Pain => {
                // A hit on a voodoo doll already sounds at the player.
                if !self.actor(id).is_some_and(RuntimeActor::is_voodoo_doll) {
                    self.actor_sound(
                        id,
                        class_sound(self.definitions(), |sounds| sounds.pain),
                    );
                }
            }
            ActionFunction::Scream => self.effect_sound(
                id,
                |sounds| sounds.death,
                SoundId::death_variants,
            ),
            ActionFunction::XScream => self.monster_sound(id, "DSSLOP"),
            ActionFunction::Look => self.look(id, player),
            ActionFunction::Chase => self.chase(id, player),
            ActionFunction::FaceTarget => {
                self.face_target(id, player);
            }
            ActionFunction::SPosAttack => self.shotgun_pos_attack(id, player),
            ActionFunction::TroopAttack => self.troop_attack(id, player),
            ActionFunction::SargAttack => self.sarg_attack(id, player),
            ActionFunction::HeadAttack => self.head_attack(id, player),
            ActionFunction::BruisAttack => self.bruis_attack(id, player),
            ActionFunction::BossDeath => self.boss_death(id, player),
            ActionFunction::SkullAttack => self.skull_attack(id, player),
            ActionFunction::CyberAttack | ActionFunction::BspiAttack => {
                if let Some(class) = action.missile_class() {
                    self.missile_attack(id, player, class);
                }
            }
            ActionFunction::PosAttack => {
                self.pos_attack(id, player, "DSPISTOL");
            }
            ActionFunction::CPosAttack => {
                self.pos_attack(id, player, "DSSHOTGN");
            }
            ActionFunction::FatRaise => {
                self.face_target(id, player);
                self.monster_sound(id, "DSMANATK");
            }
            ActionFunction::FatAttack1 => {
                self.fat_attack(id, player, FatVolley::First);
            }
            ActionFunction::FatAttack2 => {
                self.fat_attack(id, player, FatVolley::Second);
            }
            ActionFunction::FatAttack3 => {
                self.fat_attack(id, player, FatVolley::Third);
            }
            ActionFunction::PainAttack => self.pain_attack(id, player),
            ActionFunction::PainDie => self.pain_die(id, player),
            ActionFunction::SkelWhoosh => {
                if self.face_target(id, player).is_some() {
                    self.actor_sound(id, |_| {
                        Some(SoundEffect::Monster("DSSKESWG"))
                    });
                }
            }
            ActionFunction::SkelFist => self.skel_fist(id, player),
            ActionFunction::SkelMissile => self.skel_missile(id, player),
            ActionFunction::Tracer => self.tracer(id, player),
            ActionFunction::KeenDie => self.keen_die(id),
            ActionFunction::BrainScream => self.brain_scream(id),
            ActionFunction::BrainPain => {
                self.emit_centered_sound(SoundEffect::Monster("DSBOSPN"))
            }
            ActionFunction::BrainExplode => self.brain_explode(id),
            ActionFunction::BrainDie => self.brain_die(),
            ActionFunction::BrainAwake => self.brain_awake(),
            ActionFunction::BrainSpit => self.brain_spit(id, player),
            ActionFunction::Hoof => {
                self.actor_sound(id, |_| Some(SoundEffect::Monster("DSHOOF")));
                self.chase(id, player);
            }
            ActionFunction::Metal => {
                self.actor_sound(id, |_| Some(SoundEffect::Monster("DSMETAL")));
                self.chase(id, player);
            }
            ActionFunction::BabyMetal => {
                self.actor_sound(id, |_| {
                    Some(SoundEffect::Monster("DSBSPWLK"))
                });
                self.chase(id, player);
            }
            ActionFunction::SpawnSound => {
                self.actor_sound(id, |_| {
                    Some(SoundEffect::Monster("DSBOSCUB"))
                });
                self.spawn_fly(id, player);
            }
            ActionFunction::SpawnFly => self.spawn_fly(id, player),
            ActionFunction::VileStart => {
                self.actor_sound(id, |_| Some(SoundEffect::Monster("DSVILATK")))
            }
            ActionFunction::StartFire => {
                self.actor_sound(id, |_| {
                    Some(SoundEffect::Monster("DSFLAMST"))
                });
                self.fire(id, player);
            }
            ActionFunction::FireCrackle => {
                self.actor_sound(id, |_| Some(SoundEffect::Monster("DSFLAME")));
                self.fire(id, player);
            }
            ActionFunction::VileChase => self.vile_chase(id, player),
            ActionFunction::VileTarget => self.vile_target(id, player),
            ActionFunction::VileAttack => self.vile_attack(id, player),
            ActionFunction::Fire => self.fire(id, player),
            ActionFunction::SpidRefire => self.refire(id, player, 10),
            ActionFunction::CPosRefire => self.refire(id, player, 40),
            ActionFunction::Explode => self.explode(id, player),
            ActionFunction::BfgSpray => self.bfg_spray(id, player),
            ActionFunction::Fall => {
                if let Some(actor) = self.actor_mut(id) {
                    actor.flags.solid = false;
                }
            }
            ActionFunction::Detonate
            | ActionFunction::Spawn
            | ActionFunction::Turn
            | ActionFunction::Face
            | ActionFunction::Scratch
            | ActionFunction::PlaySound
            | ActionFunction::Die
            | ActionFunction::LineEffect
            | ActionFunction::Mushroom => {
                self.call_state_action(id, action, player);
            }
            ActionFunction::MonsterMeleeAttack
            | ActionFunction::MonsterBulletAttack
            | ActionFunction::RadiusDamage
            | ActionFunction::NoiseAlert
            | ActionFunction::HealChase
            | ActionFunction::AddFlags
            | ActionFunction::RemoveFlags
            | ActionFunction::SpawnObject
            | ActionFunction::MonsterProjectile
            | ActionFunction::SeekTracer
            | ActionFunction::FindTracer
            | ActionFunction::ClearTracer => {
                self.call_with_arguments(id, action, player);
            }
            _ => {}
        }
    }

    /// Runs one of MBF21's action functions with what the state gives it.
    fn call_with_arguments(
        &mut self,
        id: ActorId,
        action: ActionFunction,
        player: Option<SightBody>,
    ) {
        let Some(state) = self.actor(id).and_then(|actor| actor.state) else {
            return;
        };
        let arguments = state.arguments();
        match action {
            ActionFunction::HealChase => {
                self.heal_chase(id, arguments, player);
            }
            ActionFunction::AddFlags | ActionFunction::RemoveFlags => {
                let flags = FlagWords::from_arguments(arguments, 0);
                self.change_flags(
                    id,
                    flags,
                    action == ActionFunction::AddFlags,
                );
            }
            ActionFunction::SpawnObject => self.spawn_object(id, arguments),
            ActionFunction::MonsterProjectile => {
                self.custom_projectile(id, arguments, player);
            }
            ActionFunction::SeekTracer => {
                self.seek_tracer(id, arguments, player);
            }
            ActionFunction::FindTracer => {
                self.find_tracer(id, arguments, player);
            }
            ActionFunction::ClearTracer => {
                if let Some(actor) = self.actor_mut(id) {
                    actor.seek(None);
                }
            }
            _ => self.custom_attack(id, action, arguments, player),
        }
    }

    /// Enters the state with this number; 0 removes the actor. Does nothing
    /// for a number no state has.
    pub(super) fn enter_number(
        &mut self,
        id: ActorId,
        number: i32,
        player: Option<SightBody>,
    ) {
        let Ok(number) = u32::try_from(number).map(StateId) else { return };
        if number == StateId::NULL {
            self.remove_actor(id);
            return;
        }
        let state = self
            .actor(id)
            .and_then(|actor| actor.state?.enter_numbered(number));
        if let Some(state) = state {
            self.enter_state(id, state, player);
        }
    }

    /// Enters the first state under `label`, if the actor has one.
    pub(super) fn enter_label(
        &mut self,
        id: ActorId,
        label: StateLabel,
        player: Option<SightBody>,
    ) {
        let state =
            self.actor(id).and_then(|actor| actor.state?.enter_label(label));
        if let Some(state) = state {
            self.enter_state(id, state, player);
        }
    }

    /// Enters `state` and runs its action function, as classic state
    /// changes do.
    fn enter_state(
        &mut self,
        id: ActorId,
        state: ActorState,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor_mut(id) else { return };
        actor.state = Some(state);
        self.run_entered_state(id, state, player);
    }

    /// Runs the action function of `state`, just entered, and passes straight
    /// through the states that last no tics. It stops before one it already
    /// passed, as a patch can make them follow each other forever. Source:
    /// `P_SetMobjState`, with MBF's end of such a cycle.
    pub(super) fn run_entered_state(
        &mut self,
        id: ActorId,
        mut state: ActorState,
        player: Option<SightBody>,
    ) {
        let mut passed = Vec::new();
        loop {
            let mut jump = None;
            match state.action() {
                Some(action) if is_jump(action) => {
                    jump = self.jump(id, state, action, player);
                }
                Some(action) => self.call_action(id, action, player),
                None => {}
            }
            let current = self.actor(id).and_then(|actor| actor.state);
            if jump.is_none() && state.tics() != 0 || current != Some(state) {
                return;
            }
            // A jump that may fail can go back until it does.
            if jump.as_ref().is_some_and(|jump| !jump.certain) {
                passed.clear();
            } else {
                passed.push(state.id());
            }
            let next = match jump {
                Some(jump) => state.enter_numbered(jump.state),
                None => state.following(),
            };
            let Some(next) = next else {
                self.remove_actor(id);
                return;
            };
            if passed.contains(&next.id()) {
                return;
            }
            let Some(actor) = self.actor_mut(id) else { return };
            actor.state = Some(next);
            state = next;
        }
    }

    /// `Look`: targets the player heard as [`Self::hears_player`] allows or
    /// someone seen as [`Self::look_for_target`] allows, and enters the `See`
    /// state. A friend does not listen.
    fn look(&mut self, id: ActorId, player: Option<SightBody>) {
        if !self.is_friend(id) && self.hears_player(id, player)
            || self.look_for_target(id, player, false)
        {
            self.effect_sound(id, |sounds| sounds.see, SoundId::sight_variants);
            self.enter_label(id, StateLabel::See, player);
        }
    }

    /// Plays the monster sound `lump` at the position of actor `id`.
    pub(super) fn monster_sound(&mut self, id: ActorId, lump: &'static str) {
        self.actor_sound(id, |_| Some(SoundEffect::Monster(lump)));
    }

    /// Plays the sight or death sound of actor `id` as classic `A_Look` and
    /// `A_Scream` do: a sound with variants draws one at random, and some
    /// monsters, such as the Cyberdemon, play theirs centered at full volume.
    fn effect_sound(
        &mut self,
        id: ActorId,
        select: fn(&ActorSounds) -> SoundId,
        variants: fn(SoundId) -> &'static [SoundId],
    ) {
        let Some(actor) = self.actor(id) else { return };
        let Some(class) = actor.state().map(|state| state.class()) else {
            return;
        };
        let flags = actor.flags().mbf21;
        let everywhere = flags.has(Mbf21Flag::FullVolumeSounds)
            || flags.has(Mbf21Flag::Boss);
        let game = self.definitions();
        let mut sound = select(&game.actor(class).sounds);
        let variants = variants(sound);
        if !variants.is_empty() {
            let index = usize::from(self.random_mut().byte()) % variants.len();
            sound = variants.get(index).copied().unwrap_or(sound);
        }
        let Some(effect) = game.sound(sound) else { return };
        if everywhere {
            self.emit_centered_sound(effect);
        } else {
            self.actor_sound(id, |_| Some(effect));
        }
    }

    pub(super) fn actor_sound(
        &mut self,
        id: ActorId,
        select: impl FnOnce(ActorClass) -> Option<SoundEffect>,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let Some(effect) =
            actor.state().and_then(|state| select(state.class()))
        else {
            return;
        };
        let position = actor.position();
        self.emit_sound(SoundEvent {
            effect,
            origin: SoundOrigin::Actor(id),
            position: Some(position),
        });
    }

    /// Classic `P_LookForPlayers`: targets a live player the actor sees.
    /// Unless `all_around`, the player must also be in front of the actor or
    /// behind it within melee range.
    pub(super) fn look_for_player(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        all_around: bool,
    ) -> bool {
        let (Some(player), Some(actor)) = (player, self.actor(id)) else {
            return false;
        };
        if !all_around
            && !notices(actor.position(), actor.angle_degrees, player.position)
            || !self.check_sight(actor.sight_body(), player)
        {
            return false;
        }
        let rethinks = self.profile().monsters_rethink_targets();
        if let Some(actor) = self.actor_mut(id) {
            actor.target = Some(ActorTarget::Player);
            if rethinks {
                actor.threshold = PLAYER_THRESHOLD;
            }
        }
        true
    }
}

/// Picks the sound `game` gives an actor's own class, for [`RuntimeLevel::actor_sound`].
pub(super) fn class_sound(
    game: &'static GameDefinitions,
    select: fn(&ActorSounds) -> SoundId,
) -> impl FnOnce(ActorClass) -> Option<SoundEffect> {
    move |class| game.sound(select(&game.actor(class).sounds))
}

/// Whether `target` is in the front half of an actor's view, or within
/// melee range behind it.
pub(super) fn notices(
    actor: MapPoint,
    angle_degrees: u16,
    target: MapPoint,
) -> bool {
    let (dx, dy) = (target.x - actor.x, target.y - actor.y);
    let relative = (dy.atan2(dx).to_degrees() - f64::from(angle_degrees))
        .rem_euclid(360.0);
    relative <= 90.0
        || relative >= 270.0
        || approx_distance(dx, dy) <= MELEE_RANGE
}

#[cfg(test)]
mod tests;
