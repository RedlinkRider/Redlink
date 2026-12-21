//! Classic action functions that actor states run on entry.

use super::super::{
    MapPoint, RuntimeLevel, SightBody, SoundEvent, SoundOrigin,
};
use super::fatso::FatVolley;
use super::{ActorId, ActorState, ActorTarget};
use redlink_definitions::actors::{ActionFunction, ActorClass, StateLabel};

/// Distance within which a monster notices a player behind it, in map units.
pub(super) const MELEE_RANGE: f64 = 64.0;

impl RuntimeLevel {
    pub(super) fn call_action(
        &mut self,
        id: ActorId,
        action: ActionFunction,
        player: Option<SightBody>,
    ) {
        match action {
            ActionFunction::Pain => {
                self.actor_sound(id, ActorClass::pain_sound)
            }
            ActionFunction::Scream => self.effect_sound(
                id,
                ActorClass::death_variants,
                ActorClass::death_sound,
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
                        Some(redlink_definitions::SoundEffect::Monster(
                            "DSSKESWG",
                        ))
                    });
                }
            }
            ActionFunction::SkelFist => self.skel_fist(id, player),
            ActionFunction::SkelMissile => self.skel_missile(id, player),
            ActionFunction::Tracer => self.tracer(id, player),
            ActionFunction::KeenDie => self.keen_die(id),
            ActionFunction::BrainScream => self.brain_scream(id),
            ActionFunction::BrainPain => self.emit_centered_sound(
                redlink_definitions::SoundEffect::Monster("DSBOSPN"),
            ),
            ActionFunction::BrainExplode => self.brain_explode(id),
            ActionFunction::BrainDie => self.brain_die(),
            ActionFunction::BrainAwake => self.brain_awake(),
            ActionFunction::BrainSpit => self.brain_spit(id, player),
            ActionFunction::Hoof => {
                self.actor_sound(id, |_| {
                    Some(redlink_definitions::SoundEffect::Monster("DSHOOF"))
                });
                self.chase(id, player);
            }
            ActionFunction::Metal => {
                self.actor_sound(id, |_| {
                    Some(redlink_definitions::SoundEffect::Monster("DSMETAL"))
                });
                self.chase(id, player);
            }
            ActionFunction::BabyMetal => {
                self.actor_sound(id, |_| {
                    Some(redlink_definitions::SoundEffect::Monster("DSBSPWLK"))
                });
                self.chase(id, player);
            }
            ActionFunction::SpawnSound => {
                self.actor_sound(id, |_| {
                    Some(redlink_definitions::SoundEffect::Monster("DSBOSCUB"))
                });
                self.spawn_fly(id, player);
            }
            ActionFunction::SpawnFly => self.spawn_fly(id, player),
            ActionFunction::VileStart => self.actor_sound(id, |_| {
                Some(redlink_definitions::SoundEffect::Monster("DSVILATK"))
            }),
            ActionFunction::StartFire => {
                self.actor_sound(id, |_| {
                    Some(redlink_definitions::SoundEffect::Monster("DSFLAMST"))
                });
                self.fire(id, player);
            }
            ActionFunction::FireCrackle => {
                self.actor_sound(id, |_| {
                    Some(redlink_definitions::SoundEffect::Monster("DSFLAME"))
                });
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
                if let Some(actor) = self.actors.get_mut(id) {
                    actor.solid = false;
                }
            }
            _ => {}
        }
    }

    /// Enters the first state under `label`, if the actor has one.
    pub(super) fn enter_label(
        &mut self,
        id: ActorId,
        label: StateLabel,
        player: Option<SightBody>,
    ) {
        let state = self
            .actors
            .get(id)
            .and_then(|actor| actor.state?.enter_label(label));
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
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.state = Some(state);
        self.run_entered_state(id, state, player);
    }

    /// Runs the action function of `state`, just entered, and passes
    /// straight through it when it lasts no tics, as classic
    /// `P_SetMobjState` does.
    pub(super) fn run_entered_state(
        &mut self,
        id: ActorId,
        state: ActorState,
        player: Option<SightBody>,
    ) {
        if let Some(action) = state.action() {
            self.call_action(id, action, player);
        }
        let current = self.actors.get(id).and_then(|actor| actor.state);
        if state.tics() != 0 || current != Some(state) {
            return;
        }
        match state.following() {
            Some(next) => self.enter_state(id, next, player),
            None => _ = self.actors.remove(id),
        }
    }

    /// `Look`: targets the player heard as [`Self::hears_player`] allows or
    /// seen as [`Self::look_for_player`] allows, and enters the `See` state.
    fn look(&mut self, id: ActorId, player: Option<SightBody>) {
        if self.hears_player(id, player)
            || self.look_for_player(id, player, false)
        {
            self.effect_sound(
                id,
                ActorClass::sight_variants,
                ActorClass::sight_sound,
            );
            self.enter_label(id, StateLabel::See, player);
        }
    }

    /// Plays the monster sound `lump` at the position of actor `id`.
    pub(super) fn monster_sound(&mut self, id: ActorId, lump: &'static str) {
        self.actor_sound(id, |_| {
            Some(redlink_definitions::SoundEffect::Monster(lump))
        });
    }

    /// Plays the sight or death sound of actor `id` as classic `A_Look` and
    /// `A_Scream` do: a class with variants draws one at random, and the
    /// Spider Mastermind and Cyberdemon play theirs centered at full volume.
    fn effect_sound(
        &mut self,
        id: ActorId,
        variants: fn(ActorClass) -> &'static [&'static str],
        fixed: fn(ActorClass) -> Option<redlink_definitions::SoundEffect>,
    ) {
        let Some(class) = self
            .actors
            .get(id)
            .and_then(|actor| actor.state())
            .map(|state| state.definition().class)
        else {
            return;
        };
        let effect = match variants(class) {
            [] => fixed(class),
            lumps => {
                let index = usize::from(self.random.byte()) % lumps.len();
                lumps
                    .get(index)
                    .copied()
                    .map(redlink_definitions::SoundEffect::Monster)
            }
        };
        let Some(effect) = effect else { return };
        if class.sounds_at_full_volume() {
            self.emit_centered_sound(effect);
        } else {
            self.actor_sound(id, |_| Some(effect));
        }
    }

    pub(super) fn actor_sound(
        &mut self,
        id: ActorId,
        select: impl FnOnce(ActorClass) -> Option<redlink_definitions::SoundEffect>,
    ) {
        let Some(actor) = self.actors.get(id) else { return };
        let Some(effect) =
            actor.state().and_then(|state| select(state.definition().class))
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
        let (Some(player), Some(actor)) = (player, self.actors.get(id)) else {
            return false;
        };
        if !all_around
            && !notices(actor.position, actor.angle_degrees, player.position)
            || !self.check_sight(actor.sight_body(), player)
        {
            return false;
        }
        if let Some(actor) = self.actors.get_mut(id) {
            actor.target = Some(ActorTarget::Player);
        }
        true
    }
}

/// Whether `target` is in the front half of an actor's view, or within
/// melee range behind it.
fn notices(actor: MapPoint, angle_degrees: u16, target: MapPoint) -> bool {
    let (dx, dy) = (target.x - actor.x, target.y - actor.y);
    let relative = (dy.atan2(dx).to_degrees() - f64::from(angle_degrees))
        .rem_euclid(360.0);
    relative <= 90.0
        || relative >= 270.0
        || approx_distance(dx, dy) <= MELEE_RANGE
}

/// Classic `P_AproxDistance`: the octagonal distance estimate monsters use.
pub(super) fn approx_distance(dx: f64, dy: f64) -> f64 {
    let (dx, dy) = (dx.abs(), dy.abs());
    dx + dy - dx.min(dy) / 2.0
}

#[cfg(test)]
mod tests;
