//! Headless world simulation report.

use crate::{DevToolError, ViewPoint};
use redlink_engine::{
    ActorState, MapPoint, PlayerBody, PlayerCommand, RuntimeLevel, World,
};
use std::io::Write;

/// Inputs for a headless single-map run at the engine's tic rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorldSimRun {
    pub tics: u32,
    pub forward: f64,
    pub strafe: f64,
    /// Yaw change in degrees per tic.
    pub turn: f64,
    /// Press use on the first tic.
    pub use_line: bool,
    pub fire: bool,
    pub god: bool,
    pub at: Option<ViewPoint>,
}

pub(crate) fn write_report(
    level: RuntimeLevel,
    map: &str,
    run: &WorldSimRun,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let mut player =
        PlayerBody::spawn(&level).map_err(DevToolError::PlayerSpawn)?;
    if run.god {
        player.toggle_god_mode();
    }
    if let Some(at) = run.at {
        let angle = at.angle_degrees.unwrap_or(0.0).rem_euclid(360.0);
        if !player.teleport_to(
            &level,
            MapPoint { x: at.x, y: at.y },
            angle as u16,
        ) {
            return Err(DevToolError::PlayerDoesNotFit(at.x, at.y));
        }
    }
    let start = player.position();
    let mut world = World::new(level, player);
    let initial: Vec<_> = world
        .level()
        .sectors()
        .map(|s| (s.floor_height, s.ceiling_height, s.light_level))
        .collect();
    let mut exit = None;
    let mut use_outcome = None;
    let mut actual = 0;
    for tic in 1..=run.tics {
        world.body_mut().hold_attack(run.fire);
        let outcome = world.tick(
            PlayerCommand {
                forward: run.forward,
                strafe: run.strafe,
                yaw_delta_radians: run.turn.to_radians(),
                ..PlayerCommand::default()
            },
            run.use_line && tic == 1,
        );
        if tic == 1 {
            use_outcome = outcome.use_outcome;
        }
        actual = tic;
        if let Some(kind) = outcome.exit_request {
            exit = Some((tic, kind));
            break;
        }
    }
    let level = world.level();
    let changed: Vec<_> = level
        .sectors()
        .zip(initial)
        .enumerate()
        .filter_map(|(index, (sector, before))| {
            let after = (
                sector.floor_height,
                sector.ceiling_height,
                sector.light_level,
            );
            (before != after).then_some((index, before, after))
        })
        .collect();
    let pos = world.body().position();
    writeln!(
        output,
        "Redlink world simulation report\nmap\t{map}\nskill\t{:?}\ntics\t{actual}",
        level.skill(),
    )?;
    writeln!(output, "player_start\t{}\t{}", start.x, start.y)?;
    writeln!(output, "player\t{}\t{}", pos.x, pos.y)?;
    writeln!(output, "player_health\t{}", world.body().inventory().health())?;
    if run.use_line {
        writeln!(output, "use\t{use_outcome:?}")?;
    }
    if let Some((tic, kind)) = exit {
        writeln!(output, "exit\t{tic}\t{kind:?}")?;
    } else {
        writeln!(output, "exit\t-")?;
    }
    writeln!(
        output,
        "changed_sectors\t{}\nsector\tindex\tfloor_before\tfloor_after\tceiling_before\tceiling_after\tlight_before\tlight_after",
        changed.len()
    )?;
    for (index, (fb, cb, lb), (fa, ca, la)) in changed {
        writeln!(
            output,
            "sector\t{index}\t{fb}\t{fa}\t{cb}\t{ca}\t{lb}\t{la}"
        )?;
    }
    writeln!(
        output,
        "actors\t{}\nactor\tid\tclass\tx\ty\tstate",
        level.actors().count()
    )?;
    for actor in level.actors() {
        let state = actor
            .state()
            .and_then(ActorState::label)
            .map_or_else(|| "-".to_owned(), |label| format!("{label:?}"));
        writeln!(
            output,
            "actor\t{}\t{:?}\t{:.1}\t{:.1}\t{}",
            actor.id().index(),
            actor.state().map(|s| s.definition().class),
            actor.position().x,
            actor.position().y,
            state
        )?;
    }
    Ok(())
}
