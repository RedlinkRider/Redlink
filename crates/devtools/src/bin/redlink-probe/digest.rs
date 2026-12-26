//! The digest the probe records: FNV-1a over the bits of every value, so a
//! change of one bit anywhere changes it.

use std::fmt::Debug;

use redlink_engine::{
    ActorState, ActorTarget, AmmoType, MapPoint, PlayerBody, RuntimeLevel,
    SectorMovers, WeaponType,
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

    /// Everything `Debug` shows, private fields included.
    pub(super) fn debug(&mut self, value: &dyn Debug) {
        self.text(&format!("{value:?}"));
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
            self.debug(
                &weapon
                    .flash()
                    .map(|flash| (flash.label(), flash.index(), flash.tics())),
            );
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

    pub(super) fn state(&mut self, state: &ActorState) {
        self.count(state.definition().class as usize);
        self.count(state.label() as usize);
        self.number(u64::from(state.index()));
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
}

/// Digests of everything `Debug` shows of the level, the movers and the
/// player, private fields included.
pub(super) fn deep(
    level: &RuntimeLevel,
    movers: &SectorMovers,
    body: &PlayerBody,
) -> String {
    let mut world = Digest::new();
    for actor in level.actors() {
        world.debug(actor);
    }
    for sector in level.sectors() {
        world.debug(sector);
    }
    for line in level.lines() {
        world.debug(line);
    }
    for thing in level.things() {
        world.flag(level.thing_collected(thing.id));
        world.flag(level.thing_spawned(thing.id));
    }
    let mut mover_digest = Digest::new();
    mover_digest.debug(movers);
    let mut body_digest = Digest::new();
    body_digest.debug(body);
    format!(
        "deep {:016x} movers {:016x} body {:016x}",
        world.value(),
        mover_digest.value(),
        body_digest.value()
    )
}
