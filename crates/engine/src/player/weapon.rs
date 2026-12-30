//! The player's weapon and its muzzle flash, stepped once per world tic.

use std::f64::consts::TAU;

use redlink_definitions::actors::{
    ActionFunction, ActorClass, StateLabel, WeaponFlag, WeaponType,
};

use redlink_definitions::{
    GameDefinitions, SoundEffect, StateArguments, StateId,
};
use serde::{Deserialize, Serialize};

mod arguments;

use super::inventory::PlayerInventory;
use super::keys::PlayerKeys;
use crate::level::{ActorState, RestoreError, StateTic};
use crate::random::GameplayRandom;

/// Weapon height below the view's top edge when fully raised. Source:
/// `WEAPONTOP`.
pub const WEAPON_TOP: f64 = 32.0;
/// Weapon height when fully lowered, out of view. Source: `WEAPONBOTTOM`.
pub const WEAPON_BOTTOM: f64 = 128.0;
/// How far from the left edge a weapon is at rest. Source: the `FRACUNIT` in
/// `A_WeaponReady`.
const RESTING_X: f64 = 1.0;
/// Height a weapon rises or lowers per tic. Source: `RAISESPEED`,
/// `LOWERSPEED`.
const RAISE_SPEED: f64 = 6.0;
/// Pellets in one shotgun blast. Source: `A_FireShotgun`.
const SHOTGUN_PELLETS: u8 = 7;
/// Shells in one super shotgun blast. Source: `A_FireShotgun2`.
const SUPER_SHOTGUN_SHELLS: u16 = 2;
/// Level tics per weapon bob cycle. Source: `128` fine angles per tic in
/// `A_WeaponReady`.
const WEAPON_BOB_PERIOD_TICS: f64 = 64.0;

/// What the player does with the weapon this tic.
pub(super) struct WeaponInput<'a> {
    pub(super) attack: bool,
    pub(super) alive: bool,
    /// The player's bob, which sways a ready weapon.
    pub(super) bob: f64,
    pub(super) level_tics: u32,
    pub(super) inventory: &'a mut PlayerInventory,
    pub(super) keys: PlayerKeys,
    pub(super) random: &'a mut GameplayRandom,
    /// The attacks fired this tic, in order.
    pub(super) attacks: Vec<WeaponAttack>,
}

/// An attack the weapon fired this tic, for the world to resolve.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeaponAttack {
    /// `count` bullets along the autoaimed line; spread unless `accurate`.
    /// Source: `P_GunShot`.
    GunShots {
        /// Number of bullets.
        count: u8,
        /// Whether to suppress horizontal spread.
        accurate: bool,
    },
    /// 20 pellets spread wide and up and down. Source: `A_FireShotgun2`.
    SuperShotgunBlast,
    /// A punch in front of the player, ten times as hard with berserk.
    /// Source: `A_Punch`.
    Punch {
        /// Whether to multiply punch damage by ten.
        berserk: bool,
    },
    /// A chainsaw cut in front of the player. Source: `A_Saw`.
    Saw,
    /// A missile of `class` along the autoaimed line. Source:
    /// `P_SpawnPlayerMissile`.
    Missile {
        /// Projectile to spawn.
        class: ActorClass,
    },
    /// What one of MBF21's action functions does with its state's arguments.
    Custom {
        /// The action function.
        action: ActionFunction,
        /// What it does it with.
        arguments: StateArguments,
    },
}

/// The weapon in the player's view: its state, its flash and how far it is
/// raised. Source: the weapon and flash `pspdef_t`.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{PlayerCommand, WEAPON_BOTTOM, WEAPON_TOP};
///
/// let mut world = room::world()?;
/// let weapon = world.body().weapon().ok_or("no weapon")?;
/// assert_eq!(weapon.offset_y(), WEAPON_BOTTOM);
///
/// // After a second the pistol is up, and fires.
/// for _ in 0..35 {
///     world.tick(PlayerCommand::default(), false);
/// }
/// let raised = world.body().weapon().ok_or("no weapon")?;
/// assert_eq!(raised.offset_y(), WEAPON_TOP);
/// assert_eq!(raised.state().sprite_frame(), Some(("PISG", 'A')));
/// world.body_mut().hold_attack(true);
/// for _ in 0..6 {
///     world.tick(PlayerCommand::default(), false);
/// }
/// let fired = world.body().weapon().ok_or("no weapon")?;
/// let flash = fired.flash().ok_or("no flash")?;
/// println!("{:?} adds light {}", flash.sprite_frame(), fired.extra_light());
///
/// // Where to draw it between two tics, and there without the bob.
/// println!("{:?}, {:?}", fired.offset(0.5), fired.offset_with_bob(0.5, 0.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlayerWeapon {
    weapon: ActorState,
    flash: Option<ActorState>,
    /// How far to the side it is, from the bob or a state's own place.
    /// Source: `sx` less its `FRACUNIT`.
    offset_x: f64,
    /// Height below the view's top edge, from [`WEAPON_TOP`] raised to
    /// [`WEAPON_BOTTOM`] lowered.
    offset_y: f64,
    /// How far down the bob moved the weapon when it was last ready.
    sway_y: f64,
    /// How much of `offset_x` is from the bob.
    #[serde(default)]
    sway_x: f64,
    /// Both offsets and sways when the last tic began, to draw the weapon
    /// between tics.
    previous_offset: [f64; 2],
    previous_sway_y: f64,
    #[serde(default)]
    previous_sway_x: f64,
    /// Shots fired in a row by holding attack. Source: `refire`.
    refire: u8,
    /// Whether attack was held when the weapon last fired from ready, so
    /// the rocket launcher and BFG wait for a new press. Source:
    /// `attackdown`.
    attack_down: bool,
    /// Light added to the view while the flash shows. Source: `extralight`.
    extra_light: u8,
    /// Set when the weapon starts an attack, for the world's noise alert.
    /// Not saved: every tic takes it.
    #[serde(skip)]
    noise: bool,
    /// Not saved: a loaded game starts silent.
    #[serde(skip)]
    sound: Option<SoundEffect>,
}

/// The height `y` of a weapon swayed down by `sway_y`, with that sway scaled
/// by `bob`. A weapon being lowered reaches [`WEAPON_BOTTOM`] all the same.
fn scale_sway(y: f64, sway_y: f64, bob: f64) -> f64 {
    let raised = (WEAPON_BOTTOM - y) / (WEAPON_BOTTOM - WEAPON_TOP - sway_y);
    y - sway_y * (1.0 - bob) * raised.clamp(0.0, 1.0)
}

impl PlayerWeapon {
    /// The pistol, starting lowered and raising.
    #[cfg(test)]
    pub(super) fn pistol() -> Option<Self> {
        Self::bring_up(
            GameDefinitions::builtin(),
            &mut PlayerInventory::new(GameDefinitions::builtin()),
        )
    }

    /// The pending weapon, or else the one in hand, starting lowered and
    /// raising. Source: `P_BringUpWeapon`.
    pub(super) fn bring_up(
        game: &'static GameDefinitions,
        inventory: &mut PlayerInventory,
    ) -> Option<Self> {
        let class = inventory.bring_up_weapon().class();
        let weapon = ActorState::enter(game, class, StateLabel::Select)?;
        Some(Self {
            weapon,
            flash: None,
            offset_x: 0.0,
            offset_y: WEAPON_BOTTOM,
            sway_y: 0.0,
            previous_offset: [0.0, WEAPON_BOTTOM],
            previous_sway_y: 0.0,
            sway_x: 0.0,
            previous_sway_x: 0.0,
            refire: 0,
            attack_down: false,
            extra_light: 0,
            noise: false,
            sound: (class == ActorClass::Chainsaw)
                .then_some(SoundEffect::SawRaise),
        })
    }

    /// Looks the states of a loaded game's weapon up in `game`.
    pub(super) fn restore_states(
        &mut self,
        game: &'static GameDefinitions,
    ) -> Result<(), RestoreError> {
        self.weapon = self.weapon.restored(game)?;
        self.flash =
            self.flash.map(|flash| flash.restored(game)).transpose()?;
        Ok(())
    }

    /// The definitions the weapon is played with.
    const fn game(&self) -> &'static GameDefinitions {
        self.weapon.game()
    }

    /// The weapon's current state. See the [example](Self).
    #[must_use]
    pub const fn state(&self) -> ActorState {
        self.weapon
    }

    /// The muzzle flash's current state, while it shows.
    /// See the [example](Self).
    #[must_use]
    pub const fn flash(&self) -> Option<ActorState> {
        self.flash
    }

    /// Height below the view's top edge; see [`WEAPON_TOP`].
    /// See the [example](Self).
    #[must_use]
    pub const fn offset_y(&self) -> f64 {
        self.offset_y
    }

    /// Sideways and downward offsets to draw, `alpha` of the way from the last
    /// tic's start to now. See the [example](Self).
    #[must_use]
    pub fn offset(&self, alpha: f64) -> [f64; 2] {
        self.offset_with_bob(alpha, 1.0)
    }

    /// [`Self::offset`] with the weapon's bob scaled by `bob`, which only
    /// changes what is drawn. See the [example](Self).
    #[must_use]
    pub fn offset_with_bob(&self, alpha: f64, bob: f64) -> [f64; 2] {
        let alpha = alpha.clamp(0.0, 1.0);
        let [start_x, start_y] = self.previous_offset;
        let start_y = scale_sway(start_y, self.previous_sway_y, bob);
        let end_y = scale_sway(self.offset_y, self.sway_y, bob);
        let start_x = start_x - self.previous_sway_x * (1.0 - bob);
        let end_x = self.offset_x - self.sway_x * (1.0 - bob);
        [
            start_x + (end_x - start_x) * alpha,
            start_y + (end_y - start_y) * alpha,
        ]
    }

    /// Light added to the view by the muzzle flash. See the [example](Self).
    #[must_use]
    pub const fn extra_light(&self) -> u8 {
        self.extra_light
    }

    /// Classic `P_MovePsprites`: counts down the weapon and flash states and
    /// runs the action functions of states entered.
    pub(super) fn tic(&mut self, input: &mut WeaponInput<'_>) {
        self.previous_offset = [self.offset_x, self.offset_y];
        self.previous_sway_y = self.sway_y;
        self.previous_sway_x = self.sway_x;
        if !input.alive && self.weapon.label() != Some(StateLabel::Deselect) {
            self.refire = 0;
            self.set_state(StateLabel::Deselect, input);
        }
        if self.weapon.tic() == StateTic::Entered {
            self.run_entered(input);
        }
        if let Some(mut flash) = self.flash {
            match flash.tic() {
                StateTic::Continue => self.flash = Some(flash),
                StateTic::Entered => self.enter_flash(Some(flash)),
                StateTic::Remove => self.flash = None,
            }
        }
    }

    /// Whether the weapon started an attack since the last call.
    pub(super) fn take_noise(&mut self) -> bool {
        std::mem::take(&mut self.noise)
    }

    pub(super) fn take_sound(&mut self) -> Option<SoundEffect> {
        self.sound.take()
    }

    /// Runs the entered state's action function and passes through the
    /// zero-tic states that follow. It stops before one it already passed, as
    /// a patch can make them follow each other forever, unless chance or the
    /// ammunition may end that. Source: `P_SetPsprite`, which has no such end.
    fn run_entered(&mut self, input: &mut WeaponInput<'_>) {
        let mut passed = Vec::new();
        let mut least = ready_ammo(input.inventory, self.game());
        loop {
            let entered = self.weapon;
            self.go_to_place(entered);
            let jump = self.jump(input);
            if jump.is_none() && self.weapon == entered {
                self.run_weapon_action(input);
            }
            if self.weapon != entered
                || (jump.is_none() && self.weapon.tics() != 0)
            {
                break;
            }
            let ammo = ready_ammo(input.inventory, self.game());
            if ammo < least
                || entered.action() == Some(ActionFunction::WeaponJump)
            {
                least = least.min(ammo);
                passed.clear();
            } else {
                passed.push(entered.id());
            }
            let next = jump.or_else(|| self.weapon.following());
            let Some(next) = next.filter(|it| !passed.contains(&it.id()))
            else {
                break;
            };
            self.weapon = next;
        }
    }

    /// Puts the weapon where a patch has it in this state, at once rather than
    /// gliding there between tics. Source: `P_SetPsprite`.
    fn go_to_place(&mut self, state: ActorState) {
        let [x, y] = state.misc();
        if x == 0 {
            return;
        }
        self.offset_x = f64::from(x) - RESTING_X;
        self.offset_y = f64::from(y);
        (self.sway_x, self.sway_y) = (0.0, 0.0);
        self.previous_offset = [self.offset_x, self.offset_y];
        (self.previous_sway_x, self.previous_sway_y) = (0.0, 0.0);
    }

    fn run_weapon_action(&mut self, input: &mut WeaponInput<'_>) {
        let Some(action) = self.weapon.action() else { return };
        match action {
            ActionFunction::WeaponReady => self.weapon_ready(input),
            ActionFunction::Raise => self.raise(input),
            ActionFunction::Lower => self.lower(input),
            ActionFunction::ReFire => self.refire(input),
            ActionFunction::FirePistol => {
                let accurate = self.refire == 0;
                self.fire_gun(input, 0, 1, accurate);
            }
            ActionFunction::FireShotgun => {
                self.fire_gun(input, 0, SHOTGUN_PELLETS, false);
            }
            ActionFunction::FireCGun => self.fire_chaingun(input),
            ActionFunction::FireShotgun2 => {
                self.use_ammo(input.inventory, SUPER_SHOTGUN_SHELLS);
                self.show_flash(0);
                input.attacks.push(WeaponAttack::SuperShotgunBlast);
            }
            ActionFunction::CheckReload => {
                self.check_ammo(input);
            }
            ActionFunction::BfgSound => {
                self.sound = Some(SoundEffect::BfgWindup);
            }
            ActionFunction::OpenShotgun2 => {
                self.sound = Some(SoundEffect::SuperShotgunOpen);
            }
            ActionFunction::LoadShotgun2 => {
                self.sound = Some(SoundEffect::SuperShotgunLoad);
            }
            ActionFunction::CloseShotgun2 => {
                self.sound = Some(SoundEffect::SuperShotgunClose);
                self.refire(input);
            }
            ActionFunction::Punch => {
                let berserk = input.inventory.powers().berserk();
                input.attacks.push(WeaponAttack::Punch { berserk });
            }
            ActionFunction::Saw => input.attacks.push(WeaponAttack::Saw),
            ActionFunction::GunFlash => self.show_flash(0),
            ActionFunction::FirePlasma => {
                self.show_flash(i64::from(input.random.byte() & 1));
                self.fire_missile(input, action);
            }
            ActionFunction::FireMissile | ActionFunction::FireBfg => {
                self.fire_missile(input, action);
            }
            _ => self.run_custom_action(input, action),
        }
    }

    /// Enters `label` and runs its first state's action function.
    fn set_state(&mut self, label: StateLabel, input: &mut WeaponInput<'_>) {
        self.enter_class(self.weapon.class(), label, input);
    }

    /// Enters the first state of `class` under `label`, if it has one.
    fn enter_class(
        &mut self,
        class: ActorClass,
        label: StateLabel,
        input: &mut WeaponInput<'_>,
    ) {
        if let Some(state) = ActorState::enter(self.game(), class, label) {
            self.weapon = state;
            self.run_entered(input);
        }
    }

    /// `WeaponReady`: lowers the weapon to change it or once the player is
    /// dead, fires while attack is held, the rocket launcher, BFG and others
    /// that do not autofire only on a new press, and otherwise sways it with the player's bob.
    fn weapon_ready(&mut self, input: &mut WeaponInput<'_>) {
        if !input.alive || input.inventory.pending_weapon().is_some() {
            self.set_state(StateLabel::Deselect, input);
            return;
        }
        if input.attack {
            let waits = input.inventory.weapon_has(WeaponFlag::NoAutoFire);
            if !self.attack_down || !waits {
                self.attack_down = true;
                self.fire(input);
                return;
            }
        } else {
            self.attack_down = false;
        }
        if input.inventory.ready_weapon() == WeaponType::Chainsaw
            && self.weapon.is_entry(StateLabel::Ready)
        {
            self.sound = Some(SoundEffect::SawIdle);
        }
        let angle = f64::from(input.level_tics) / WEAPON_BOB_PERIOD_TICS * TAU;
        self.sway_x = input.bob * angle.cos();
        self.offset_x = self.sway_x;
        self.sway_y = input.bob * angle.sin().abs();
        self.offset_y = WEAPON_TOP + self.sway_y;
    }

    /// `ReFire`: fires again while attack is held and no change is
    /// pending, counting the shots; otherwise changes weapon if out of ammo.
    fn refire(&mut self, input: &mut WeaponInput<'_>) {
        if input.attack
            && input.alive
            && input.inventory.pending_weapon().is_none()
        {
            self.refire = self.refire.saturating_add(1);
            self.fire(input);
            return;
        }
        self.refire = 0;
        self.check_ammo(input);
    }

    /// Classic `P_FireWeapon`: enters `Fire` and makes noise when there is
    /// enough ammo, unless the weapon is silent.
    fn fire(&mut self, input: &mut WeaponInput<'_>) {
        if !self.check_ammo(input) {
            return;
        }
        self.noise = !input.inventory.weapon_has(WeaponFlag::Silent);
        self.set_state(StateLabel::Fire, input);
    }

    /// Classic `P_CheckAmmo`: whether there is ammo for an attack; if not,
    /// picks another weapon and lowers this one.
    fn check_ammo(&mut self, input: &mut WeaponInput<'_>) -> bool {
        if self.has_ammo(*input.inventory) {
            return true;
        }
        input.inventory.change_for_ammo(input.keys);
        if input.inventory.pending_weapon().is_some() {
            self.set_state(StateLabel::Deselect, input);
        }
        false
    }

    fn has_ammo(&self, inventory: PlayerInventory) -> bool {
        let needed = self.game().weapon(inventory.ready_weapon()).ammo_needed();
        ready_ammo(&inventory, self.game()).is_none_or(|ammo| ammo >= needed)
    }

    /// `FireCGun`: fires one bullet, accurate unless attack has been held,
    /// with the flash frame matching the firing frame; nothing without
    /// ammo.
    fn fire_chaingun(&mut self, input: &mut WeaponInput<'_>) {
        if !self.has_ammo(*input.inventory) {
            // QUIRK: A_FireCGun plays its pistol sound before its ammo check,
            // so a refire frame with no ammo still sounds.
            self.sound = Some(SoundEffect::Pistol);
            return;
        }
        let accurate = self.refire == 0;
        let state =
            i64::from(self.weapon.id().0) - i64::from(StateId::CHAINGUN_FIRE.0);
        self.fire_gun(input, state, 1, accurate);
    }

    /// Uses one attack's ammo, shows the flash `flash_offset` states
    /// after its first and fires `count` bullets. Source: `A_FirePistol`, `A_FireShotgun`.
    fn fire_gun(
        &mut self,
        input: &mut WeaponInput<'_>,
        flash_offset: i64,
        count: u8,
        accurate: bool,
    ) {
        self.use_ammo(input.inventory, 1);
        self.show_flash(flash_offset);
        input.attacks.push(WeaponAttack::GunShots { count, accurate });
    }

    /// `FireMissile`, `FirePlasma` and `FireBfg`: uses one attack's ammo
    /// and fires the action function's missile.
    fn fire_missile(
        &self,
        input: &mut WeaponInput<'_>,
        action: ActionFunction,
    ) {
        let usual = if action == ActionFunction::FireBfg {
            self.game().weapon(WeaponType::Bfg9000).ammo_use
        } else {
            1
        };
        self.use_ammo(input.inventory, usual);
        if let Some(class) = action.missile_class() {
            input.attacks.push(WeaponAttack::Missile { class });
        }
    }

    /// Uses the ammo of one attack: what a patch says for the weapon, or else
    /// the `usual` amount of the action function. Source: MBF21's `Ammo per
    /// shot`.
    fn use_ammo(&self, inventory: &mut PlayerInventory, usual: u16) {
        let weapon = self.game().weapon(inventory.ready_weapon());
        if let Some(ammo) = weapon.ammo_type {
            inventory.use_ammo(ammo, weapon.ammo_per_shot.unwrap_or(usual));
        }
    }

    /// Shows the flash `offset` states after its first. The original adds to
    /// the number of the first state, wherever that state leads. Source:
    /// `A_GunFlash`, `A_FirePlasma`, `A_FireCGun`.
    fn show_flash(&mut self, offset: i64) {
        let class = self.weapon.class();
        let game = self.game();
        let flash = game
            .first_state(class, StateLabel::Flash)
            .and_then(|first| u32::try_from(i64::from(first.0) + offset).ok())
            .and_then(|state| ActorState::at(game, class, StateId(state)));
        self.enter_flash(flash);
    }

    /// Enters a flash state, sets its light and passes through states without
    /// tics, such as the one that turns the light off, each once. Source:
    /// `P_SetPsprite`.
    fn enter_flash(&mut self, flash: Option<ActorState>) {
        self.flash = flash;
        let mut passed = Vec::new();
        loop {
            let Some(flash) = self.flash else { return };
            if let Some(light) = flash.action().and_then(flash_light) {
                self.extra_light = light;
            }
            if flash.tics() != 0 {
                return;
            }
            passed.push(flash.id());
            let next = flash.following();
            if next.is_some_and(|it| passed.contains(&it.id())) {
                return;
            }
            self.flash = next;
        }
    }

    /// `Raise`: lifts the weapon until it is ready.
    fn raise(&mut self, input: &mut WeaponInput<'_>) {
        self.offset_y -= RAISE_SPEED;
        if self.offset_y > WEAPON_TOP {
            return;
        }
        self.offset_y = WEAPON_TOP;
        self.set_state(StateLabel::Ready, input);
    }

    /// `Lower`: drops the weapon out of view, where it stays while the
    /// player is dead, and then raises the pending weapon.
    fn lower(&mut self, input: &mut WeaponInput<'_>) {
        self.offset_y += RAISE_SPEED;
        if self.offset_y < WEAPON_BOTTOM {
            return;
        }
        self.offset_y = WEAPON_BOTTOM;
        if !input.alive {
            return;
        }
        let class = input.inventory.bring_up_weapon().class();
        if class == ActorClass::Chainsaw {
            self.sound = Some(SoundEffect::SawRaise);
        }
        self.enter_class(class, StateLabel::Select, input);
    }
}

/// The ammunition left for the weapon in hand, if it uses any.
fn ready_ammo(
    inventory: &PlayerInventory,
    game: &GameDefinitions,
) -> Option<u16> {
    let kind = game.weapon(inventory.ready_weapon()).ammo_type?;
    Some(inventory.ammo(kind))
}

/// The view light a flash state's action function sets. Source: `A_Light0`,
/// `A_Light1`, `A_Light2`.
const fn flash_light(action: ActionFunction) -> Option<u8> {
    match action {
        ActionFunction::Light0 => Some(0),
        ActionFunction::Light1 => Some(1),
        ActionFunction::Light2 => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
