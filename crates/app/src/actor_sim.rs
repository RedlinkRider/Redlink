//! Headless actor simulation report for checking monster behavior.

use super::AppError;
use redlink_engine::{
    ActorId, MapPoint, RuntimeActor, RuntimeLevel, SectorMovers, SimulationRate,
};
use std::io::Write;

/// Observations of one actor over the simulated tics.
struct ActorRecord {
    id: ActorId,
    class: String,
    start: MapPoint,
    first_state: String,
    last_state: String,
    state_changes: u32,
    moved: f64,
    removed_tic: Option<u32>,
}

impl ActorRecord {
    fn new(actor: &RuntimeActor) -> Self {
        let state = state_text(actor);
        Self {
            id: actor.id(),
            class: actor.state().map_or_else(
                || "-".to_owned(),
                |state| format!("{:?}", state.definition().class),
            ),
            start: actor.position(),
            first_state: state.clone(),
            last_state: state,
            state_changes: 0,
            moved: 0.0,
            removed_tic: None,
        }
    }

    fn observe(&mut self, actor: Option<&RuntimeActor>, tic: u32) {
        let Some(actor) = actor else {
            self.removed_tic.get_or_insert(tic);
            return;
        };
        let state = state_text(actor);
        if state != self.last_state {
            self.state_changes += 1;
            self.last_state = state;
        }
        let position = actor.position();
        self.moved =
            (position.x - self.start.x).hypot(position.y - self.start.y);
    }
}

fn state_text(actor: &RuntimeActor) -> String {
    actor
        .state()
        .and_then(|state| {
            let (sprite, frame) = state.sprite_frame()?;
            Some(format!("{:?} {sprite}{frame}", state.label()))
        })
        .unwrap_or_else(|| "-".to_owned())
}

/// Runs `tics` world tics with no player and writes one row per actor.
pub(super) fn write_actor_sim_report(
    level: &mut RuntimeLevel,
    map: &str,
    tics: u32,
    mut output: impl Write,
) -> Result<(), AppError> {
    let rate = SimulationRate::DEFAULT;
    let mut movers = SectorMovers::new(level, rate);
    let mut records: Vec<_> = level.actors().map(ActorRecord::new).collect();
    for tic in 1..=tics {
        movers.advance(level, None, rate.step_seconds());
        for record in &mut records {
            record.observe(level.actor(record.id), tic);
        }
    }
    writeln!(output, "Redlink actor simulation report")?;
    writeln!(output, "map\t{map}")?;
    writeln!(output, "skill\t{:?}", level.skill())?;
    writeln!(output, "tics\t{tics}")?;
    writeln!(output, "actors\t{}", records.len())?;
    writeln!(
        output,
        "actor\tclass\tx\ty\tfirst_state\tlast_state\tstate_changes\tmoved\tremoved_tic"
    )?;
    for record in records {
        writeln!(
            output,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}",
            record.id.index(),
            record.class,
            record.start.x,
            record.start.y,
            record.first_state,
            record.last_state,
            record.state_changes,
            record.moved,
            record
                .removed_tic
                .map_or_else(|| "-".to_owned(), |tic| tic.to_string()),
        )?;
    }
    Ok(())
}
