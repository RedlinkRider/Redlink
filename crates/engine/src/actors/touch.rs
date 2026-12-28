//! Things with MBF's `TOUCHY` flag, such as mines, which die as soon as
//! something solid touches them. Source: `PIT_CheckThing`,
//! `PIT_ChangeSector` and `P_ZMovement` in MBF.

use crate::level::{
    ActorId, MapPoint, PLAYER_HEIGHT, PLAYER_RADIUS, RuntimeActor,
    RuntimeLevel, RuntimeSectorId, SightBody,
};
use redlink_definitions::actors::{ActorClass, StateLabel};

/// The solid body that moves into things.
#[derive(Clone, Copy)]
struct Toucher {
    /// `None` for the player.
    id: Option<ActorId>,
    class: Option<ActorClass>,
    /// Where it tries to go.
    position: MapPoint,
    feet_z: f64,
    radius: f64,
    height: f64,
}

impl RuntimeLevel {
    /// Kills the touchy things that solid actor `id` touches on its way to
    /// `destination`, whether or not it gets there.
    pub(super) fn touch_by_actor(
        &mut self,
        id: ActorId,
        destination: MapPoint,
        player: Option<SightBody>,
    ) {
        if !self.any_touchy {
            return;
        }
        let Some(actor) = self.actor(id).filter(|actor| actor.is_solid())
        else {
            return;
        };
        let toucher = Toucher {
            id: Some(id),
            class: actor.state.map(|state| state.class()),
            position: destination,
            feet_z: actor.feet_z,
            radius: actor.radius(),
            height: actor.height,
        };
        self.touch(toucher, player);
    }

    /// Kills the touchy things that `player` touches on the way to
    /// `destination`, whether or not they get there.
    pub(crate) fn touch_by_player(
        &mut self,
        destination: MapPoint,
        player: SightBody,
    ) {
        if !self.any_touchy {
            return;
        }
        let toucher = Toucher {
            id: None,
            class: Some(ActorClass::DoomPlayer),
            position: destination,
            feet_z: player.feet_z,
            radius: PLAYER_RADIUS,
            height: PLAYER_HEIGHT,
        };
        self.touch(toucher, Some(player));
    }

    fn touch(&mut self, toucher: Toucher, player: Option<SightBody>) {
        let mut touched: Vec<_> = self
            .actors_near(toucher.position, toucher.radius)
            .filter(|&actor| is_ripe(actor) && toucher.sets_off(actor))
            .map(RuntimeActor::id)
            .collect();
        touched.sort_unstable();
        for id in touched {
            self.kill_touchy(id, player);
        }
    }

    /// Kills the touchy things that `sector` squeezes after one of its planes
    /// moved, whether or not it crushes.
    pub(super) fn crush_touchy(&mut self, sector: RuntimeSectorId) {
        if !self.any_touchy {
            return;
        }
        let squeezed: Vec<_> = self
            .squeezed_actors(sector, is_ripe)
            .map(RuntimeActor::id)
            .collect();
        for id in squeezed {
            self.kill_touchy(id, None);
        }
    }

    /// Arms a touchy thing that lies still, unless it is alive with a will
    /// of its own, which needs no arming.
    pub(super) fn arm_at_rest(&mut self, id: ActorId) {
        if let Some(actor) = self.actor_mut(id)
            && actor.flags.touchy
            && actor.grounded
            && actor.momentum == [0.0; 3]
            && !is_sentient(actor)
        {
            actor.armed = true;
        }
    }

    /// Kills an armed touchy thing that hit the floor.
    pub(super) fn burst_on_floor(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let armed =
            self.actor(id).is_some_and(|actor| actor.armed && is_ripe(actor));
        if armed {
            self.kill_touchy(id, player);
        }
    }

    /// Kills a touchy thing with exactly the damage it can take.
    fn kill_touchy(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(actor) = self.actor(id) else { return };
        let health = u16::try_from(actor.health).unwrap_or(u16::MAX);
        self.damage_by(id, health, None, player);
    }
}

impl Toucher {
    /// Whether this body touches `actor`, as something of another kind.
    fn sets_off(self, actor: &RuntimeActor) -> bool {
        let reach = self.radius + actor.radius();
        let touches = (self.position.x - actor.position().x).abs() < reach
            && (self.position.y - actor.position().y).abs() < reach
            && actor.feet_z + actor.height >= self.feet_z
            && self.feet_z + self.height >= actor.feet_z;
        let class = actor.state.map(|state| state.class());
        touches && self.id != Some(actor.id()) && !same_kind(self.class, class)
    }
}

/// Whether two bodies of these classes leave each other alone. Pain
/// elementals and their lost souls do; players do not.
fn same_kind(a: Option<ActorClass>, b: Option<ActorClass>) -> bool {
    use ActorClass::{DoomPlayer, LostSoul, PainElemental};
    match (a, b) {
        (Some(PainElemental), Some(LostSoul))
        | (Some(LostSoul), Some(PainElemental)) => true,
        _ => a == b && a != Some(DoomPlayer),
    }
}

/// Whether a touch kills `actor`: it is touchy, and armed or sentient.
fn is_ripe(actor: &RuntimeActor) -> bool {
    actor.flags.touchy
        && !actor.flags.no_blockmap
        && actor.is_alive()
        && (actor.armed || is_sentient(actor))
}

/// Whether `actor` lives and can notice others. Source: `sentient`.
pub(super) fn is_sentient(actor: &RuntimeActor) -> bool {
    actor.is_alive()
        && actor.state.is_some_and(|state| state.has(StateLabel::See))
}

#[cfg(test)]
mod tests;
