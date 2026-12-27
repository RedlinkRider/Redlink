//! Headless actor simulation report for checking monster behavior.

use crate::{DevToolError, ViewPoint};
use redlink_definitions::StateId;
use redlink_definitions::actors::{ActorClass, StateLabel};
use redlink_engine::{
    ActorId, ActorState, MapPoint, PlayerBody, PlayerCommand, RuntimeActor,
    RuntimeLevel, SimulationRate, World,
};
use std::collections::HashMap;
use std::io::Write;

/// The label of each state met so far. Finding one searches the states, which
/// would be a good part of the time a run measures.
#[derive(Default)]
struct Labels(HashMap<(ActorClass, StateId), Option<StateLabel>>);

impl Labels {
    fn of(&mut self, state: &ActorState) -> Option<StateLabel> {
        let key = (state.class(), state.id());
        *self.0.entry(key).or_insert_with(|| state.label())
    }
}

/// Observations of one actor over the simulated tics.
struct ActorRecord {
    id: ActorId,
    class: String,
    start: MapPoint,
    first_state: String,
    last_state: String,
    /// What `last_state` was written from, compared instead of the text.
    last_key: Option<StateId>,
    state_changes: u32,
    /// Melee and missile attacks started.
    attacks: u32,
    moved: f64,
    position: MapPoint,
    woke_tic: Option<u32>,
    removed_tic: Option<u32>,
}

impl ActorRecord {
    fn new(actor: &RuntimeActor, labels: &mut Labels) -> Self {
        let state = state_text(actor, labels);
        Self {
            id: actor.id(),
            class: actor.state().map_or_else(
                || "-".to_owned(),
                |state| format!("{:?}", state.class()),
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

    fn observe(
        &mut self,
        actor: Option<&RuntimeActor>,
        tic: u32,
        labels: &mut Labels,
    ) {
        let Some(actor) = actor else {
            self.removed_tic.get_or_insert(tic);
            return;
        };
        let key = state_key(actor);
        if key != self.last_key {
            self.last_key = key;
            if self.woke_tic.is_none()
                && actor.state().and_then(|state| labels.of(state))
                    == Some(StateLabel::See)
            {
                self.woke_tic = Some(tic);
            }
            let state = state_text(actor, labels);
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

fn state_key(actor: &RuntimeActor) -> Option<StateId> {
    actor.state().map(ActorState::id)
}

fn state_text(actor: &RuntimeActor, labels: &mut Labels) -> String {
    actor
        .state()
        .and_then(|state| {
            let (sprite, frame) = state.sprite_frame()?;
            let label = labels.of(state);
            let label = label.map_or("-".to_owned(), |it| format!("{it:?}"));
            Some(format!("{label} {sprite}{frame}"))
        })
        .unwrap_or_else(|| "-".to_owned())
}

/// How `redlink dev actor-sim` runs a map.
#[derive(Clone, Copy, Debug, Default)]
pub struct ActorSimRun {
    pub tics: u32,
    /// Player one holds fire throughout.
    pub fire: bool,
    /// Player one plays in god mode.
    pub god: bool,
    /// Where player one starts instead of its start.
    pub at: Option<ViewPoint>,
}

/// Counts the missiles in flight in `level`.
#[must_use]
pub fn missiles_in_flight(level: &RuntimeLevel) -> usize {
    count_missiles(level, &mut Labels::default())
}

fn count_missiles(level: &RuntimeLevel, labels: &mut Labels) -> usize {
    level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| {
                state.definition().flags.missile
                    && labels.of(state) == Some(StateLabel::Spawn)
            })
        })
        .count()
}

pub(crate) fn write_report(
    level: RuntimeLevel,
    map: &str,
    run: &ActorSimRun,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let ActorSimRun { tics, fire, god, at } = *run;
    let mut player =
        PlayerBody::spawn(&level).map_err(DevToolError::PlayerSpawn)?;
    if god {
        player.toggle_god_mode();
    }
    if let Some(at) = at {
        let position = MapPoint { x: at.x, y: at.y };
        let angle = at.angle_degrees.unwrap_or(0.0).rem_euclid(360.0);
        if !player.teleport_to(&level, position, angle as u16) {
            return Err(DevToolError::PlayerDoesNotFit(at.x, at.y));
        }
    }
    let mut world = World::new(level, player);
    let mut labels = Labels::default();
    let mut records: Vec<_> = world
        .level()
        .actors()
        .map(|actor| ActorRecord::new(actor, &mut labels))
        .collect();
    let mut player_death_tic = None;
    let mut missiles_peak = 0;
    let mut missile_tics = 0;
    let step = SimulationRate::DEFAULT.step_seconds();
    for tic in 1..=tics {
        if fire {
            world.body_mut().hold_attack(true);
            world.advance(PlayerCommand::default(), false, step);
        } else {
            world.tick_without_player_movement();
        }
        let (level, player) = (world.level(), world.body());
        if !player.is_alive() {
            player_death_tic.get_or_insert(tic);
        }
        let missiles = count_missiles(level, &mut labels);
        missiles_peak = missiles_peak.max(missiles);
        missile_tics += missiles;
        for record in &mut records {
            record.observe(level.actor(record.id), tic, &mut labels);
        }
    }
    let (level, player) = (world.level(), world.body());
    writeln!(output, "Redlink actor simulation report")?;
    writeln!(output, "map\t{map}")?;
    writeln!(output, "skill\t{:?}", level.skill())?;
    writeln!(output, "tics\t{tics}")?;
    let start = player.position();
    writeln!(output, "player\t{}\t{}", start.x, start.y)?;
    writeln!(output, "player_health\t{}", player.inventory().health())?;
    writeln!(output, "player_death_tic\t{}", tic_text(player_death_tic))?;
    writeln!(output, "missiles_peak\t{missiles_peak}")?;
    writeln!(
        output,
        "missile_tics\t{missile_tics}\t{:.1} a tic",
        missile_tics as f64 / f64::from(tics.max(1))
    )?;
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
