//! What using, crossing or shooting a line does: whether its special accepts
//! that, which movers it starts, and its switch and sound.

mod teleport;
mod use_line;

pub use use_line::USE_RANGE;

use std::ops::ControlFlow;

use redlink_definitions::SoundEffect;

use crate::level::{
    ActorId, LineCrossing, LineEffect, RuntimeLevel, SightBody,
};
use crate::movers::{MusicChange, SectorMovers, UseOutcome, change_floors};
use crate::player::PlayerBody;
use crate::specials::{
    Activation, ActiveDoorUse, DoorAction, KeyLock, LineAction, LineActivator,
    LineSpecial, PlatformAction, SectorTarget, Trigger,
};
use crate::switches::emit_switch_sound;
use teleport::{
    cross_teleport_line, use_teleport_line, use_teleport_line_by_monster,
};
use use_line::{UseTarget, find_use_targets};

impl SectorMovers {
    /// Performs the player's use action against the lines ahead. Several can
    /// act when a line passes the use on; the outcome is then the first that
    /// did something, or else that of the nearest line.
    pub(crate) fn use_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &mut PlayerBody,
    ) -> UseOutcome {
        let mut result = UseOutcome::Nothing;
        for target in find_use_targets(level, body) {
            let outcome = match target {
                UseTarget::Blocked { line } => {
                    level.emit_player_sound(SoundEffect::NoWay);
                    UseOutcome::Blocked { line }
                }
                UseTarget::Special { line, front_side } => {
                    self.activate_use(level, line, front_side, body)
                }
            };
            if result == UseOutcome::Nothing
                || (outcome.did_something() && !result.did_something())
            {
                result = outcome;
            }
        }
        result
    }

    /// Performs the player's use action on `line` from its front side,
    /// wherever the player stands.
    pub(crate) fn use_line_from_front(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        body: &mut PlayerBody,
    ) -> UseOutcome {
        self.activate_use(level, line, true, body)
    }

    pub(super) fn activate_use(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        front_side: bool,
        body: &mut PlayerBody,
    ) -> UseOutcome {
        let Some(special) = level.line(line).map(|line| line.special) else {
            return UseOutcome::Nothing;
        };
        let raw = special.raw;
        let Some(trigger) = special.trigger else {
            return match special.action {
                LineAction::Unknown => {
                    UseOutcome::Unknown { line, special: raw }
                }
                _ => UseOutcome::NotUseActivated { line },
            };
        };
        if !trigger.activation.by_use() || !trigger.players {
            return UseOutcome::NotUseActivated { line };
        }
        if !front_side {
            return UseOutcome::WrongSide { line };
        }
        if let Some(lock) = refusing_lock(special, Some(body)) {
            level.emit_player_sound(SoundEffect::Grunt);
            self.refuse_lock(lock);
            return UseOutcome::Locked { line, lock };
        }
        let outcome = if let LineAction::Teleport(action) = special.action {
            use_teleport_line(level, body, line, action)
        } else {
            self.run_action(level, LineCrossing::at_front(line), special)
        };
        self.finish_use(level, line, trigger, outcome);
        outcome
    }

    /// Uses `line` as `monster`, which walked into it and whom its trigger
    /// allows. `player` is the live player, who can be in a teleport's way.
    pub(crate) fn use_line_by_monster(
        &mut self,
        level: &mut RuntimeLevel,
        monster: ActorId,
        line: usize,
        player: Option<SightBody>,
    ) {
        let Some(special) = level.line(line).map(|line| line.special) else {
            return;
        };
        let Some(trigger) = special.trigger else { return };
        let outcome = match special.action {
            LineAction::Door(DoorAction {
                reuse: ActiveDoorUse::Reverse,
                ..
            }) => return self.open_door_for_monster(level, line),
            LineAction::Teleport(action) => use_teleport_line_by_monster(
                level, monster, line, action, player,
            ),
            _ => self.run_action(level, LineCrossing::at_front(line), special),
        };
        self.finish_use(level, line, trigger, outcome);
    }

    /// Runs a special struck by a hitscan attack of the player with `shooter`'s
    /// keys, or of a monster. The caller resolves the trace and supplies the
    /// impacted linedef with its side.
    pub(crate) fn shoot_line(
        &mut self,
        level: &mut RuntimeLevel,
        shot: LineCrossing,
        shooter: Option<&PlayerBody>,
    ) -> bool {
        let line = shot.line;
        let Some((special, trigger)) =
            self.accepted_trigger(level, line, Activation::Gun, shooter)
        else {
            return false;
        };
        let outcome = self.run_action(level, shot, special);
        // Classic impacts change the switch whether or not a mover started.
        if !outcome.did_something() && !level.profile().uses_up_idle_triggers()
        {
            return true;
        }
        if !trigger.repeatable {
            level.clear_line_special(line);
        }
        if self.press_switch(level, line, trigger) {
            emit_switch_sound(level, line, SoundEffect::Switch);
        }
        true
    }

    /// The special of `line` and its trigger, when `activation` by the player
    /// with `activator`'s keys, or by a monster, sets it off. A missing key
    /// is remembered for the player's message.
    fn accepted_trigger(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        activation: Activation,
        activator: Option<&PlayerBody>,
    ) -> Option<(LineSpecial, Trigger)> {
        let line = level.line(line)?;
        let special = line.special;
        let by = match activator {
            Some(_) => LineActivator::Player,
            None => LineActivator::Monster,
        };
        let trigger = special.trigger.filter(|trigger| {
            trigger.fires(activation, by, line.has_secret_flag())
        })?;
        if let Some(lock) = refusing_lock(special, activator) {
            level.emit_player_sound(SoundEffect::Grunt);
            self.refuse_lock(lock);
            return None;
        }
        Some((special, trigger))
    }

    /// Exchanges the switch texture on the front side of `line` and returns
    /// whether it has one. Source: `P_ChangeSwitchTexture`.
    fn press_switch(
        &mut self,
        level: &RuntimeLevel,
        line: usize,
        trigger: Trigger,
    ) -> bool {
        let pressed = level.has_switch_texture(line);
        if pressed {
            self.toggle_switch(line, trigger.repeatable);
        }
        pressed
    }

    /// Runs an accepted crossing with access to the moving player's body.
    /// Teleportation and a pending exit stop the current movement update.
    pub(crate) fn cross_player_line(
        &mut self,
        level: &mut RuntimeLevel,
        body: &mut PlayerBody,
        crossing: LineCrossing,
    ) -> ControlFlow<()> {
        if self.is_exit_requested() {
            return ControlFlow::Break(());
        }
        let Some(line) = level.line(crossing.line) else {
            return ControlFlow::Continue(());
        };
        if let LineAction::Teleport(action) = line.special.action {
            return cross_teleport_line(level, body, crossing, action);
        }
        self.cross_line_by(level, crossing, Some(body));
        if self.is_exit_requested() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    /// Runs the walk-over action that the player with `walker`'s keys, or a
    /// monster, triggers at a crossing.
    pub(crate) fn cross_line_by(
        &mut self,
        level: &mut RuntimeLevel,
        crossing: LineCrossing,
        walker: Option<&PlayerBody>,
    ) {
        let line = crossing.line;
        let Some((special, trigger)) =
            self.accepted_trigger(level, line, Activation::Walk, walker)
        else {
            return;
        };
        if special.action.exits()
            && walker.is_some_and(|body| !body.is_alive())
            && !level.profile().dead_players_exit()
        {
            return;
        }
        let outcome = self.run_action(level, crossing, special);
        // Classic one-shot walking lines clear even when no mover can start.
        if !trigger.repeatable
            && (outcome.did_something()
                || level.profile().uses_up_idle_triggers())
        {
            level.clear_line_special(line);
        }
    }

    /// Does what a line with the special and the tag of `effect` does when
    /// the player, without a key, uses or crosses it. A teleport takes actor
    /// `id`. One that works once does so on every call, as in Helion; in MBF
    /// its state has no effect any more. Source: `A_LineEffect`.
    pub(crate) fn run_line_effect(
        &mut self,
        level: &mut RuntimeLevel,
        id: ActorId,
        effect: LineEffect,
        player: Option<SightBody>,
    ) {
        let Some(line) = level.effect_line(effect) else { return };
        let special = line.special;
        if !line.works_by_itself() {
            return;
        }
        let Some(first) = level.replace_first_line(line) else { return };
        if let LineAction::Teleport(action) = special.action {
            level.teleport_actor(id, 0, action, player);
        } else {
            self.run_action(level, LineCrossing::at_front(0), special);
        }
        level.replace_first_line(first);
    }

    /// Does what `special` says for the line and side of `at`.
    fn run_action(
        &mut self,
        level: &mut RuntimeLevel,
        at: LineCrossing,
        special: LineSpecial,
    ) -> UseOutcome {
        let line = at.line;
        match special.action {
            LineAction::Floor(action) => {
                let count = self.start_tagged_floors(level, line, action);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::ChangeFloor(model) => {
                let count = change_floors(level, line, model);
                UseOutcome::FloorsChanged { line, count }.unless_none()
            }
            LineAction::Stairs(action) => {
                let count = self.start_stairs(level, line, action);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::Donut => {
                let count = self.start_donuts(level, line);
                UseOutcome::FloorsStarted { line, count }.unless_none()
            }
            LineAction::Ceiling(action) => {
                self.run_ceiling_action(level, line, action)
            }
            LineAction::Platform(PlatformAction::Stop) => {
                let count = self.stop_tagged_platforms(level, line);
                UseOutcome::MoversStopped { line, count }
            }
            // QUIRK: a toggle counts as done without a sector to move, as in
            // EV_DoPlat.
            LineAction::Platform(action @ PlatformAction::Toggle) => {
                let count = self.start_platforms(level, line, action);
                UseOutcome::PlatformsStarted { line, count }
            }
            LineAction::Platform(action) => {
                let count = self.start_platforms(level, line, action);
                UseOutcome::PlatformsStarted { line, count }.unless_none()
            }
            LineAction::Elevator(target) => {
                let count = self.start_elevators(level, line, target);
                UseOutcome::ElevatorsStarted { line, count }.unless_none()
            }
            LineAction::Light(action) => {
                self.apply_light(level, line, action);
                UseOutcome::LightActionTriggered { line }
            }
            LineAction::Exit(kind) => {
                self.request_exit(kind);
                UseOutcome::ExitRequested { line, kind }
            }
            LineAction::ResetExit(kind) => {
                self.request_reset_exit(kind);
                UseOutcome::ExitRequested { line, kind }
            }
            LineAction::SetColormap => {
                let count = level.set_sector_colormaps(at);
                UseOutcome::ColormapsSet { line, count }.unless_none()
            }
            LineAction::ChangeMusic(change) => {
                let from_front = at.from_front;
                self.request_music(MusicChange { line, from_front, change });
                UseOutcome::MusicChanged { line }
            }
            LineAction::Door(door) => match door.target {
                SectorTarget::BackSector => {
                    self.use_manual_door(level, line, door)
                }
                SectorTarget::Tagged => {
                    self.start_tagged_doors(level, line, door)
                }
            },
            _ => UseOutcome::Unsupported { line, special: special.raw },
        }
    }

    fn finish_use(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        trigger: Trigger,
        outcome: UseOutcome,
    ) {
        let started = outcome.did_something();
        if started && !trigger.repeatable {
            level.clear_line_special(line);
        }
        if started && trigger.activation == Activation::Switch {
            let pressed = self.press_switch(level, line, trigger);
            // An exit sounds even without a switch texture.
            if matches!(outcome, UseOutcome::ExitRequested { .. }) {
                emit_switch_sound(level, line, SoundEffect::ExitSwitch);
            } else if pressed {
                emit_switch_sound(level, line, SoundEffect::Switch);
            }
        }
    }
}

/// The lock on `special` that the player with `activator`'s keys, or a
/// monster, does not open. Source: Boom's `P_CanUnlockGenDoor`.
fn refusing_lock(
    special: LineSpecial,
    activator: Option<&PlayerBody>,
) -> Option<KeyLock> {
    let LineAction::Door(door) = special.action else { return None };
    door.lock
        .filter(|&lock| !activator.is_some_and(|body| body.has_keys_for(lock)))
}

#[cfg(test)]
mod tests;
