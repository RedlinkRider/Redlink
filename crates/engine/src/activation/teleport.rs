//! Lines that teleport the player or a monster using them.

use std::ops::ControlFlow;

use crate::level::{ActorId, LineCrossing, RuntimeLevel, SightBody};
use crate::player::PlayerBody;
use crate::specials::{Activation, LineActivator, TeleportAction};

use crate::movers::UseOutcome;

/// Teleports the player across a teleport line. A successful teleport stops
/// the current movement update.
pub(super) fn cross_teleport_line(
    level: &mut RuntimeLevel,
    body: &mut PlayerBody,
    crossing: LineCrossing,
    action: TeleportAction,
) -> ControlFlow<()> {
    let Some(trigger) = level.line(crossing.line).and_then(|line| {
        let secret = line.has_secret_flag();
        line.special.trigger.filter(|trigger| {
            trigger.fires(Activation::Walk, LineActivator::Player, secret)
        })
    }) else {
        return ControlFlow::Continue(());
    };
    let arrived = crossing.from_front
        && teleport_player(level, body, crossing.line, action);
    if !trigger.repeatable
        && (arrived || level.profile().uses_up_idle_triggers())
    {
        level.clear_line_special(crossing.line);
    }
    if arrived { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
}

/// Teleports the player who used the front of `line`.
pub(super) fn use_teleport_line(
    level: &mut RuntimeLevel,
    body: &mut PlayerBody,
    line: usize,
    action: TeleportAction,
) -> UseOutcome {
    outcome(line, teleport_player(level, body, line, action))
}

/// Teleports the monster that walked into the front of `line`.
pub(super) fn use_teleport_line_by_monster(
    level: &mut RuntimeLevel,
    monster: ActorId,
    line: usize,
    action: TeleportAction,
    player: Option<SightBody>,
) -> UseOutcome {
    outcome(line, level.teleport_actor(monster, line, action, player))
}

const fn outcome(line: usize, arrived: bool) -> UseOutcome {
    if arrived {
        UseOutcome::Teleported { line }
    } else {
        UseOutcome::NoEffect { line }
    }
}

/// Moves the player as `line` asks, telefragging what stands there. Returns
/// whether the player arrived. Source: `EV_Teleport`, and Boom's
/// `EV_SilentTeleport`
/// and `EV_SilentLineTeleport`.
fn teleport_player(
    level: &mut RuntimeLevel,
    body: &mut PlayerBody,
    line: usize,
    action: TeleportAction,
) -> bool {
    let arrival = match action {
        TeleportAction::Classic => {
            return teleport_with_fog(level, body, line);
        }
        TeleportAction::Silent => level.silent_arrival(line),
        TeleportAction::SilentLine { reversed } => {
            level.silent_line_arrival(line, body.position(), reversed, true)
        }
    };
    let Some(arrival) = arrival else { return false };
    level.telefrag_at(arrival.position);
    body.teleport_silently(level, arrival)
}

fn teleport_with_fog(
    level: &mut RuntimeLevel,
    body: &mut PlayerBody,
    line: usize,
) -> bool {
    let Some(destination) =
        level.line(line).and_then(|line| level.teleport_destination(line.tag))
    else {
        return false;
    };
    let from = (body.position(), body.feet_z());
    level.telefrag_at(destination.position);
    let arrived = body.teleport_to(
        level,
        destination.position,
        destination.angle_degrees,
    );
    if arrived {
        level.spawn_teleport_fogs(
            from,
            (body.position(), body.feet_z()),
            body.yaw_radians().to_degrees(),
        );
    }
    arrived
}
