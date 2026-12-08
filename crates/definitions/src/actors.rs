//! Actor definitions: attributes, animation sequences and the behavior each
//! frame triggers. Behavior itself lives in the engine.

mod doom;

pub use doom::doom_actor;

/// A monster or other thinking actor placed by map things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorDefinition {
    /// Editor number of the map thing that spawns it.
    pub editor_number: u16,
    pub health: u16,
    /// Collision radius in map units.
    pub radius: u8,
    /// Collision height in map units.
    pub height: u8,
    /// Walking distance per chase step, in map units.
    pub speed: u8,
    pub mass: u16,
    /// Chance out of 256 that damage interrupts it with its pain sequence.
    pub pain_chance: u16,
    /// Tics it waits after waking before its first attack.
    pub reaction_tics: u8,
    /// Whether killing it counts toward the level's kill tally.
    pub counts_as_kill: bool,
    /// Whether it flies instead of walking on the floor.
    pub flies: bool,
    /// Whether it is drawn with the partial-invisibility effect.
    pub fuzzy: bool,
    /// Editor number of the item it drops on death.
    pub drops: Option<u16>,
    pub sequences: ActorSequences,
}

/// Animation sequences an actor switches between.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorSequences {
    /// Waiting for a target.
    pub idle: Sequence,
    /// Pursuing its target.
    pub chase: Sequence,
    /// Attacking a target within reach.
    pub melee: Option<Sequence>,
    /// Attacking a target at range.
    pub ranged: Option<Sequence>,
    /// Flinching from damage.
    pub pain: Option<Sequence>,
    pub death: Sequence,
    /// Dying from damage far beyond its health.
    pub gib: Option<Sequence>,
}

/// An ordered run of frames and what happens after the last one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sequence {
    pub strips: &'static [FrameStrip],
    pub end: SequenceEnd,
}

/// Consecutive frames sharing a sprite, duration, brightness and action.
/// Each letter in `frames` is one frame; the action runs on entering each.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameStrip {
    /// Four-character sprite name.
    pub sprite: &'static str,
    /// Sprite frame letters, in playback order.
    pub frames: &'static str,
    /// Duration of each frame in 35 Hz tics.
    pub tics: u16,
    /// Whether the frames ignore sector lighting.
    pub bright: bool,
    pub action: Option<ActorAction>,
}

/// What follows a sequence's last frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SequenceEnd {
    /// Continue from this zero-based frame index of the same sequence.
    Loop(u8),
    /// Return to the chase sequence.
    Chase,
    /// Stay on the last frame permanently; its duration is ignored.
    Hold,
    /// Remove the actor from the level.
    Vanish,
}

/// Behavior a frame triggers when it is entered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActorAction {
    /// Look for a target and wake on finding one.
    Look,
    /// Move toward the target and decide whether to attack.
    Chase,
    /// Chase, with a heavy footstep.
    ChaseWithStep(Footstep),
    /// Turn to face the target.
    FaceTarget,
    /// Fire instant-hit bullets at the target.
    Hitscan { pellets: u8, damage: DamageRoll },
    /// Strike the target if it is within melee reach.
    Melee(DamageRoll),
    /// Strike the target within melee reach, otherwise launch a projectile.
    MeleeOrMissile { melee: DamageRoll, missile: ProjectileKind },
    /// Launch a projectile at the target.
    Missile(ProjectileKind),
    /// Fly at the target, damaging what it hits.
    Charge { speed: u8, damage: DamageRoll },
    /// Keep attacking while the target stays visible, and always continue
    /// with this chance out of 256.
    Refire { keep_chance: u8 },
    /// Pain cry.
    Pain,
    /// Death cry.
    Scream,
    /// Gibbing death cry.
    GibScream,
    /// Stop blocking movement, leaving a corpse.
    Fall,
    /// Trigger the level's boss-death special once every actor of this kind
    /// is dead.
    BossDeath,
}

/// Damage of `1..=sides`, chosen uniformly, times `multiplier`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DamageRoll {
    pub sides: u8,
    pub multiplier: u8,
}

/// Footstep sound played while chasing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Footstep {
    Hoof,
    Metal,
}

/// Projectiles launched by actors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectileKind {
    ImpFireball,
    CacodemonBall,
    BaronBall,
    Rocket,
}

/// A projectile in flight and the burst it leaves on impact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectileDefinition {
    pub radius: u8,
    pub height: u8,
    /// Distance travelled per tic, in map units.
    pub speed: u8,
    /// Damage to what it hits directly.
    pub damage: DamageRoll,
    /// Damage at the impact point, falling off by one per map unit.
    pub splash: Option<u8>,
    pub flight: Sequence,
    pub burst: Sequence,
}

impl ProjectileKind {
    #[must_use]
    pub const fn definition(self) -> &'static ProjectileDefinition {
        doom::projectile(self)
    }
}

#[cfg(test)]
mod tests;
