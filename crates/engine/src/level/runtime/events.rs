//! What happens during a tic that others act on: hits, lines and boss
//! deaths are queued here and taken once a tic.

use super::{
    ActorId, LineEffect, MapPoint, RuntimeLevel, SightBody, SoundEvent,
};
use crate::level::LineCrossing;
use redlink_definitions::actors::BossDeathEffect;

/// What happened during one world tic that others act on: the sector movers,
/// the player and gun activation. Each list is taken once a tic.
#[derive(Clone, Debug, Default)]
pub(super) struct TicEvents {
    pub(super) sounds: [Option<SoundEvent>; 32],
    /// Lines monsters used and who used them, for the sector movers to act on.
    monster_line_uses: Vec<(ActorId, usize)>,
    /// Walk-over lines actors crossed, for the sector movers.
    monster_line_crossings: Vec<LineCrossing>,
    /// Walk-over lines voodoo dolls crossed, for the sector movers.
    doll_line_crossings: Vec<LineCrossing>,
    /// Monster hits on the player, in attack order.
    player_hits: Vec<PlayerHit>,
    /// Hits on voodoo dolls, for the player to take.
    doll_hits: Vec<DollHit>,
    /// Lines the player's attacks hit, for gun activation.
    shot_lines: Vec<LineCrossing>,
    /// Lines monsters' attacks hit, for gun activation.
    monster_shot_lines: Vec<LineCrossing>,
    /// Boss death effects due, for the sector movers.
    boss_death_effects: Vec<BossDeathEffect>,
    /// Lines that states acted as and whose states, for the sector movers.
    line_effects: Vec<(ActorId, LineEffect)>,
}

impl TicEvents {
    pub(super) fn clear(&mut self) {
        self.sounds.fill(None);
        self.monster_line_uses.clear();
        self.monster_line_crossings.clear();
        self.doll_line_crossings.clear();
        self.player_hits.clear();
        self.doll_hits.clear();
        self.shot_lines.clear();
        self.monster_shot_lines.clear();
        self.boss_death_effects.clear();
        self.line_effects.clear();
    }
}

/// A monster attack's hit on the player, for the sector movers to apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlayerHit {
    pub(crate) damage: u16,
    /// Upward momentum the hit sets, in map units per tic, if any.
    pub(crate) rise: Option<f64>,
    /// Whether it pushes the player away.
    pub(crate) thrusts: bool,
    /// What dealt the damage: the attacker, or its missile. Source:
    /// `inflictor`.
    pub(crate) inflictor: SightBody,
    /// Where the monster that attacked stood. Source: `source`.
    pub(crate) attacker: MapPoint,
}

/// A hit on a voodoo doll, whose damage the player takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DollHit {
    pub(crate) doll: ActorId,
    pub(crate) damage: u16,
    /// Where the attacker stood, if there was one. Source: `source`.
    pub(crate) attacker: Option<MapPoint>,
}

impl RuntimeLevel {
    /// Queues lines the monster `id` used, for the sector movers.
    pub(crate) fn queue_monster_line_uses(
        &mut self,
        id: ActorId,
        lines: Vec<usize>,
    ) {
        let uses = lines.into_iter().map(|line| (id, line));
        self.events.monster_line_uses.extend(uses);
    }

    /// Queues a walk-over line an actor crossed, for the sector movers.
    pub(crate) fn queue_monster_line_crossing(
        &mut self,
        crossing: LineCrossing,
    ) {
        self.events.monster_line_crossings.push(crossing);
    }

    /// Queues a walk-over line a voodoo doll crossed, for the sector movers.
    pub(crate) fn queue_doll_line_crossing(&mut self, crossing: LineCrossing) {
        self.events.doll_line_crossings.push(crossing);
    }

    /// Queues lines the player's attack hit, for gun activation.
    pub(crate) fn queue_shot_lines(&mut self, lines: Vec<LineCrossing>) {
        self.events.shot_lines.extend(lines);
    }

    /// Queues lines a monster's attack hit, for gun activation.
    pub(crate) fn queue_monster_shot_lines(
        &mut self,
        lines: Vec<LineCrossing>,
    ) {
        self.events.monster_shot_lines.extend(lines);
    }

    /// Queues a boss death effect, for the sector movers.
    pub(crate) fn queue_boss_death_effect(&mut self, effect: BossDeathEffect) {
        self.events.boss_death_effects.push(effect);
    }

    /// Queues a line that a state of actor `id` acts as, for the sector movers.
    pub(crate) fn queue_line_effect(
        &mut self,
        id: ActorId,
        effect: LineEffect,
    ) {
        self.events.line_effects.push((id, effect));
    }

    /// Queues `damage` to the player from `inflictor`, sent by a monster
    /// standing at `attacker`. `rise` is the upward momentum it sets, if any.
    pub(crate) fn queue_player_hit(
        &mut self,
        damage: u16,
        rise: Option<f64>,
        inflictor: SightBody,
        attacker: MapPoint,
    ) {
        self.events.player_hits.push(PlayerHit {
            damage,
            rise,
            thrusts: true,
            inflictor,
            attacker,
        });
    }

    /// Queues `damage` to the player from a missile that flies on through, at
    /// `inflictor`, sent by a monster standing at `attacker`.
    pub(crate) fn queue_player_rip(
        &mut self,
        damage: u16,
        inflictor: SightBody,
        attacker: MapPoint,
    ) {
        self.events.player_hits.push(PlayerHit {
            damage,
            rise: None,
            thrusts: false,
            inflictor,
            attacker,
        });
    }

    /// Takes the monster hits on the player since the last call, in attack
    /// order, halved on the easiest skill. Source: `P_DamageMobj`.
    pub(crate) fn take_player_hits(&mut self) -> Vec<PlayerHit> {
        let mut hits = std::mem::take(&mut self.events.player_hits);
        for hit in &mut hits {
            hit.damage = self.player_damage(hit.damage);
        }
        hits
    }

    /// Queues a hit on a voodoo doll, for the player to take.
    pub(crate) fn queue_doll_hit(&mut self, hit: DollHit) {
        self.events.doll_hits.push(hit);
    }

    /// Takes the hits on voodoo dolls since the last call, in hit order.
    pub(crate) fn take_doll_hits(&mut self) -> Vec<DollHit> {
        std::mem::take(&mut self.events.doll_hits)
    }

    /// Takes the lines monsters used since the last call, in use order.
    pub(crate) fn take_monster_line_uses(&mut self) -> Vec<(ActorId, usize)> {
        std::mem::take(&mut self.events.monster_line_uses)
    }

    /// Takes the walk-over lines actors crossed since the last call, in
    /// crossing order.
    pub(crate) fn take_monster_line_crossings(&mut self) -> Vec<LineCrossing> {
        std::mem::take(&mut self.events.monster_line_crossings)
    }

    /// Takes the walk-over lines voodoo dolls crossed since the last call, in
    /// crossing order.
    pub(crate) fn take_doll_line_crossings(&mut self) -> Vec<LineCrossing> {
        std::mem::take(&mut self.events.doll_line_crossings)
    }

    /// Takes the lines the player's attacks hit since the last call, for gun
    /// activation, in hit order.
    pub(crate) fn take_shot_lines(&mut self) -> Vec<LineCrossing> {
        std::mem::take(&mut self.events.shot_lines)
    }

    /// Takes the lines monsters' attacks hit since the last call, for gun
    /// activation, in hit order.
    pub(crate) fn take_monster_shot_lines(&mut self) -> Vec<LineCrossing> {
        std::mem::take(&mut self.events.monster_shot_lines)
    }

    /// Takes the lines that states acted as since the last call, in order.
    pub(crate) fn take_line_effects(&mut self) -> Vec<(ActorId, LineEffect)> {
        std::mem::take(&mut self.events.line_effects)
    }

    /// Takes the boss death effects due since the last call.
    pub(crate) fn take_boss_death_effects(&mut self) -> Vec<BossDeathEffect> {
        std::mem::take(&mut self.events.boss_death_effects)
    }
}
