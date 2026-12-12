//! Headless actor simulation report for checking monster behavior.

use crate::{DevToolError, ViewPoint};
use redlink_definitions::actors::StateLabel;
use redlink_engine::{
    ActorId, MapPoint, PlayerBody, PlayerCommand, RuntimeActor, RuntimeLevel,
    SectorMovers, SimulationRate, step_player,
};
use std::io::Write;

/// Observations of one actor over the simulated tics.
struct ActorRecord {
    id: ActorId,
    class: String,
    start: MapPoint,
    first_state: String,
    last_state: String,
    /// What `last_state` was written from, compared instead of the text.
    last_key: StateKey,
    state_changes: u32,
    /// Melee and missile attacks started.
    attacks: u32,
    moved: f64,
    position: MapPoint,
    woke_tic: Option<u32>,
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
            last_key: state_key(actor),
            state_changes: 0,
            attacks: 0,
            moved: 0.0,
            position: actor.position(),
            woke_tic: None,
            removed_tic: None,
        }
    }

    fn observe(&mut self, actor: Option<&RuntimeActor>, tic: u32) {
        let Some(actor) = actor else {
            self.removed_tic.get_or_insert(tic);
            return;
        };
        let label = actor.state().map(|state| state.label());
        if label == Some(StateLabel::See) {
            self.woke_tic.get_or_insert(tic);
        }
        let key = state_key(actor);
        if key != self.last_key {
            self.last_key = key;
            let state = state_text(actor);
            let attacking = |text: &str| {
                text.starts_with("Melee ") || text.starts_with("Missile ")
            };
            if attacking(&state) && !attacking(&self.last_state) {
                self.attacks += 1;
            }
            if state != self.last_state {
                self.state_changes += 1;
                self.last_state = state;
            }
        }
        let position = actor.position();
        self.position = position;
        self.moved =
            (position.x - self.start.x).hypot(position.y - self.start.y);
    }
}

type StateKey = Option<(StateLabel, Option<(&'static str, char)>)>;

fn state_key(actor: &RuntimeActor) -> StateKey {
    actor.state().map(|state| (state.label(), state.sprite_frame()))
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

pub(crate) fn write_report(
    level: &mut RuntimeLevel,
    map: &str,
    tics: u32,
    fire: bool,
    at: Option<ViewPoint>,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let rate = SimulationRate::DEFAULT;
    let mut player =
        PlayerBody::spawn(level).map_err(DevToolError::PlayerSpawn)?;
    if let Some(at) = at {
        let position = MapPoint { x: at.x, y: at.y };
        let angle = at.angle_degrees.unwrap_or(0.0).rem_euclid(360.0);
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        if !player.teleport_to(level, position, angle as u16) {
            return Err(DevToolError::PlayerDoesNotFit(at.x, at.y));
        }
    }
    let mut movers = SectorMovers::new(level, rate);
    let mut records: Vec<_> = level.actors().map(ActorRecord::new).collect();
    let mut player_death_tic = None;
    for tic in 1..=tics {
        if fire {
            player.hold_attack(true);
            let command = PlayerCommand::default();
            let step = rate.step_seconds();
            step_player(level, &mut movers, &mut player, command, false, step);
        } else {
            movers.advance(level, Some(&mut player), rate.step_seconds());
        }
        if !player.is_alive() {
            player_death_tic.get_or_insert(tic);
        }
        for record in &mut records {
            record.observe(level.actor(record.id), tic);
        }
    }
    writeln!(output, "Redlink actor simulation report")?;
    writeln!(output, "map\t{map}")?;
    writeln!(output, "skill\t{:?}", level.skill())?;
    writeln!(output, "tics\t{tics}")?;
    let start = player.position();
    writeln!(output, "player\t{}\t{}", start.x, start.y)?;
    writeln!(output, "player_health\t{}", player.inventory().health())?;
    writeln!(output, "player_death_tic\t{}", tic_text(player_death_tic))?;
    writeln!(output, "actors\t{}", records.len())?;
    writeln!(
        output,
        "actor\tclass\tx\ty\tfirst_state\tlast_state\tstate_changes\tattacks\tmoved\tplayer_distance\twoke_tic\tremoved_tic"
    )?;
    for record in records {
        writeln!(
            output,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{}\t{}",
            record.id.index(),
            record.class,
            record.start.x,
            record.start.y,
            record.first_state,
            record.last_state,
            record.state_changes,
            record.attacks,
            record.moved,
            (record.position.x - start.x).hypot(record.position.y - start.y),
            tic_text(record.woke_tic),
            tic_text(record.removed_tic),
        )?;
    }
    Ok(())
}

fn tic_text(tic: Option<u32>) -> String {
    tic.map_or_else(|| "-".to_owned(), |tic| tic.to_string())
}
