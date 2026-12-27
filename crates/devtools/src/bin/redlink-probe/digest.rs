//! The digest the probe records: FNV-1a over the bits of every value, so a
//! change of one bit anywhere changes it. The state of the level, the movers and
//! the player is read by name, never as the `Debug` text of a whole struct, so a
//! new field leaves every digest the same until it changes play.

use std::fmt::{self, Debug, Write as _};

use redlink_engine::{
    ActorState, ActorTarget, AmmoType, MapPoint, PlayerBody, RuntimeLevel,
    SectorMovers, TicOutcome, WeaponType,
};

const OFFSET: u64 = 14_695_981_039_346_656_037;
const PRIME: u64 = 1_099_511_628_211;

const AMMO_TYPES: [AmmoType; 4] =
    [AmmoType::Bullets, AmmoType::Shells, AmmoType::Rockets, AmmoType::Cells];

const WEAPONS: [WeaponType; 9] = [
    WeaponType::Fist,
    WeaponType::Pistol,
    WeaponType::Shotgun,
    WeaponType::Chaingun,
    WeaponType::RocketLauncher,
    WeaponType::PlasmaRifle,
    WeaponType::Bfg9000,
    WeaponType::Chainsaw,
    WeaponType::SuperShotgun,
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Digest(u64);

impl Digest {
    pub(super) const fn new() -> Self {
        Self(OFFSET)
    }

    pub(super) const fn value(self) -> u64 {
        self.0
    }

    fn byte(&mut self, byte: u8) {
        self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(PRIME);
    }

    pub(super) fn number(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.byte(byte);
        }
    }

    /// A signed value, sign-extended to 64 bits.
    pub(super) fn signed(&mut self, value: i64) {
        self.number(u64::from_le_bytes(value.to_le_bytes()));
    }

    pub(super) fn count(&mut self, value: usize) {
        self.number(u64::try_from(value).unwrap_or(u64::MAX));
    }

    pub(super) fn flag(&mut self, value: bool) {
        self.number(u64::from(value));
    }

    pub(super) fn real(&mut self, value: f64) {
        self.number(value.to_bits());
    }

    pub(super) fn point(&mut self, point: MapPoint) {
        self.real(point.x);
        self.real(point.y);
    }

    pub(super) fn text(&mut self, text: &str) {
        for byte in text.bytes() {
            self.byte(byte);
        }
        self.number(0xff);
    }

    /// The `Debug` text of a small value, such as an engine call's answer.
    pub(super) fn debug(&mut self, value: &dyn Debug) {
        // Writing to a digest never fails.
        let _ = write!(self, "{value:?}");
        self.number(0xff);
    }

    pub(super) fn player(&mut self, body: &PlayerBody) {
        self.point(body.position());
        self.real(body.feet_z());
        self.real(body.yaw_radians());
        self.real(body.aim_slope());
        self.flag(body.grounded());
        self.flag(body.is_alive());
        self.number(u64::from(body.damage_count()));
        self.debug(&body.attacker());
        self.flag(body.attack_held());
        let inventory = body.inventory();
        self.signed(i64::from(inventory.health()));
        self.number(u64::from(inventory.armor()));
        self.number(u64::from(inventory.armor_class()));
        self.flag(inventory.has_backpack());
        self.flag(inventory.god_mode());
        self.debug(&inventory.ready_weapon());
        self.debug(&inventory.pending_weapon());
        for kind in AMMO_TYPES {
            self.number(u64::from(inventory.ammo(kind)));
            self.number(u64::from(inventory.max_ammo(kind)));
        }
        for weapon in WEAPONS {
            self.flag(inventory.owns_weapon(weapon));
        }
        let powers = inventory.powers();
        for tics in [
            powers.invulnerability_tics(),
            powers.invisibility_tics(),
            powers.radiation_suit_tics(),
            powers.light_amplification_tics(),
            powers.berserk_tics(),
        ] {
            self.number(u64::from(tics));
        }
        self.flag(powers.berserk());
        self.flag(powers.computer_map());
        if let Some(weapon) = body.weapon() {
            self.state(&weapon.state());
            self.flag(weapon.flash().is_some());
            if let Some(flash) = weapon.flash() {
                self.state(&flash);
            }
            self.real(weapon.offset_y());
            self.signed(i64::from(weapon.extra_light()));
        }
        self.debug(&body.fixed_colormap());
        self.number(u64::from(body.view_palette()));
        self.flag(body.weapon_fuzz());
        let (eye, eye_z) = body.eye_position();
        self.point(eye);
        self.real(eye_z);
    }

    /// What the state shows and does. How the definitions store it may change
    /// without changing play, so its place in them is left out.
    pub(super) fn state(&mut self, state: &ActorState) {
        self.debug(&state.definition().class);
        self.debug(&state.sprite_frame());
        self.flag(state.is_bright());
        self.debug(&state.action());
        self.signed(i64::from(state.tics()));
    }

    fn target(&mut self, target: Option<ActorTarget>) {
        match target {
            None => self.number(1),
            Some(ActorTarget::Player) => self.number(2),
            Some(ActorTarget::Actor(id)) => {
                self.number(3);
                self.count(id.index());
            }
        }
    }

    pub(super) fn actors(&mut self, level: &RuntimeLevel) {
        for actor in level.actors() {
            self.count(actor.id().index());
            self.point(actor.position());
            self.real(actor.feet_z());
            self.real(actor.radius());
            self.real(actor.height());
            self.signed(i64::from(actor.health()));
            self.flag(actor.is_solid());
            self.flag(actor.is_shootable());
            self.flag(actor.is_alive());
            self.flag(actor.grounded());
            self.number(actor.map_thing().map_or(u64::MAX, |thing| {
                u64::try_from(thing.index()).unwrap_or(u64::MAX)
            }));
            self.number(actor.type_id().map_or(u64::MAX, u64::from));
            self.number(u64::from(actor.angle_degrees()));
            if let Some(state) = actor.state() {
                self.state(state);
            }
            self.target(actor.target());
            self.flag(actor.is_dropped());
            let (position, feet_z) = actor.interpolated_pose(0.5);
            self.point(position);
            self.real(feet_z);
        }
    }

    pub(super) fn sectors(&mut self, level: &RuntimeLevel) {
        for sector in level.sectors() {
            self.real(sector.floor_height);
            self.real(sector.ceiling_height);
            self.signed(i64::from(sector.light_level));
            self.text(
                sector.floor_flat.as_ref().map_or("-", |flat| flat.as_str()),
            );
        }
    }

    /// The sectors, the actors and the level's tallies.
    pub(super) fn level(&mut self, level: &RuntimeLevel) {
        self.sectors(level);
        self.actors(level);
        self.debug(&level.kill_totals());
        self.debug(&level.item_totals());
        self.debug(&level.secret_totals());
        self.number(level.thing_pickup_revision());
    }

    pub(super) fn movers(
        &mut self,
        level: &RuntimeLevel,
        movers: &SectorMovers,
    ) {
        self.count(movers.active_count());
        self.number(u64::from(movers.level_tics()));
        self.real(movers.level_seconds());
        for line in 0..level.lines().len() {
            if movers.switch_toggled(line) {
                self.count(line);
            }
        }
    }

    /// What the map's own parts hold that few tics change: things, line
    /// specials, and the sectors' specials, tags and ceiling flats.
    pub(super) fn map_parts(&mut self, level: &RuntimeLevel) {
        for thing in level.things() {
            self.flag(level.thing_collected(thing.id));
            self.flag(level.thing_spawned(thing.id));
        }
        for line in level.lines() {
            self.signed(i64::from(line.special.raw));
            self.number(u64::from(line.flags));
        }
        for sector in level.sectors() {
            self.signed(i64::from(sector.special.raw));
            self.flag(sector.special.secret);
            self.signed(i64::from(sector.tag));
            self.text(
                sector.ceiling_flat.as_ref().map_or("-", |flat| flat.as_str()),
            );
        }
    }

    pub(super) fn outcome(&mut self, outcome: &TicOutcome) {
        self.debug(&outcome.restart);
        self.debug(&outcome.use_outcome);
        self.debug(&outcome.exit_request);
        self.debug(&outcome.messages);
    }
}

impl fmt::Write for Digest {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        text.bytes().for_each(|byte| self.byte(byte));
        Ok(())
    }
}
