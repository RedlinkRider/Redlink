//! What the status bars of a WAD can show of the game.

use redlink_definitions::{MapNamingScheme, MiscDefinition};
use redlink_engine::{KeyColor, KeyItem, KeyLock, PlayerBody, RuntimeLevel};
use redlink_resources::{Executable, GameMode, LumpName, ResourceStore};
use redlink_ui::{
    StatusBarAmmo, StatusBarCount, StatusBarPower, StatusBarValues,
    StatusBarWeapon,
};

const TICS_PER_SECOND: u16 = 35;
/// Tics that powers last when taken: invulnerability, partial invisibility,
/// the radiation suit and light amplification. Source: `powerduration_t`.
const POWER_TICS: [u16; 4] = [30 * 35, 60 * 35, 60 * 35, 120 * 35];

/// What the status bars of a WAD ask for that stays the same on a map.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MapFacts {
    feature_level: i32,
    game_mode: i32,
    episode: i32,
    level: i32,
}

impl MapFacts {
    /// Those of `map`. Without a `GAMECONF` lump that says otherwise, the
    /// feature level is the highest and the kind of game that of the maps.
    pub(crate) fn new(resources: &ResourceStore, map: LumpName) -> Self {
        let conf = resources.game_conf();
        let profile = resources.base_iwad_profile();
        let scheme = profile.map(|it| it.map_naming_scheme);
        let fourth = LumpName::parse("E4M1").ok();
        let mode = conf.mode.unwrap_or_else(|| match scheme {
            Some(MapNamingScheme::Episodes) => {
                if fourth.is_some_and(|map| resources.base_iwad_has_map(map)) {
                    GameMode::Retail
                } else {
                    GameMode::Registered
                }
            }
            _ => GameMode::Commercial,
        });
        let (episode, level) = numbers(map.as_str());
        Self {
            feature_level: conf.executable.unwrap_or(Executable::Id24) as i32,
            game_mode: mode as i32,
            episode,
            level,
        }
    }
}

/// The numbers of the episode and the map in the name of a map. Numbered maps
/// are all in the first episode, as in the original.
fn numbers(map: &str) -> (i32, i32) {
    if let Some((episode, map)) = redlink_definitions::parse_episode_map(map) {
        return (episode.into(), map.into());
    }
    let digits = map.trim_start_matches(|it: char| !it.is_ascii_digit());
    (1, digits.parse().unwrap_or(1))
}

/// What is found on a map, counted at most once a tic.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FoundCounts {
    counted_tic: Option<u32>,
    /// Monsters, items and secrets.
    counts: [StatusBarCount; 3],
}

impl FoundCounts {
    pub(crate) fn count(&mut self, level: &RuntimeLevel, tic: u32) {
        if self.counted_tic == Some(tic) {
            return;
        }
        let count = |(found, all): (u32, u32)| StatusBarCount {
            found: found.try_into().unwrap_or(i32::MAX),
            all: all.try_into().unwrap_or(i32::MAX),
        };
        *self = Self {
            counted_tic: Some(tic),
            counts: [
                count(level.kill_totals()),
                count(level.item_totals()),
                count(level.secret_totals()),
            ],
        };
    }
}

/// What the status bars of a WAD can show of `player` on `level`.
pub(crate) fn status_bar_values(
    level: &RuntimeLevel,
    player: &PlayerBody,
    map: MapFacts,
    found: FoundCounts,
    automap_open: bool,
) -> StatusBarValues {
    let game = level.definitions();
    let inventory = player.inventory();
    // Numbers in patches are the same 32 bits with and without a sign.
    let weapon_number =
        |weapon| game.weapon_number(weapon).map_or(-1, u32::cast_signed);
    let ammo_number = |kind| game.ammo_number(kind).map(u32::cast_signed);
    let [kills, items_found, secrets] = found.counts;
    StatusBarValues {
        health: inventory.health().into(),
        armor: inventory.armor().into(),
        full_armor: i32::from(inventory.armor_class().max(1)) * 100,
        weapons: game
            .weapon_types()
            .map(|weapon| StatusBarWeapon {
                number: weapon_number(weapon),
                owned: inventory.owns_weapon(weapon),
                slot: game.weapon(weapon).choice.slot,
                ammo: game.weapon(weapon).ammo_type.and_then(ammo_number),
            })
            .collect(),
        ready_weapon: weapon_number(inventory.ready_weapon()),
        ammo: game
            .ammo_types()
            .filter_map(|kind| {
                Some(StatusBarAmmo {
                    number: ammo_number(kind)?,
                    held: inventory.ammo(kind).into(),
                    most: inventory.max_ammo(kind).into(),
                })
            })
            .collect(),
        items: items(player, game.misc()),
        powers: powers(player),
        kills,
        items_found,
        secrets,
        feature_level: map.feature_level,
        game_mode: map.game_mode,
        episode: map.episode,
        level: map.level,
        automap_open,
        hidden_widgets: Vec::new(),
    }
}

/// One bit for each item that `player` holds, by the numbers of ID24's
/// `Pickup item type`.
fn items(player: &PlayerBody, misc: MiscDefinition) -> u32 {
    use KeyColor::{Blue, Red, Yellow};
    use KeyItem::{Card, Skull};

    let inventory = player.inventory();
    let powers = inventory.powers();
    let key = |color, item| player.has_keys_for(KeyLock::Color { color, item });
    let armor =
        |class| inventory.armor() > 0 && inventory.armor_class() == class;
    [
        (1, key(Blue, Card)),
        (2, key(Yellow, Card)),
        (3, key(Red, Card)),
        (4, key(Blue, Skull)),
        (5, key(Yellow, Skull)),
        (6, key(Red, Skull)),
        (7, inventory.has_backpack()),
        (14, armor(misc.green_armor_class)),
        (15, armor(misc.blue_armor_class)),
        (16, powers.computer_map()),
        (17, powers.light_amplification_tics() > 0),
        (18, powers.berserk()),
        (19, powers.invisibility_tics() > 0),
        (20, powers.radiation_suit_tics() > 0),
        (21, powers.invulnerability_tics() > 0),
    ]
    .into_iter()
    .filter(|&(_, held)| held)
    .fold(0, |items, (number, _)| items | 1 << number)
}

/// What is left of the powers, in the order of a status bar's numbers. Those
/// that last for the whole map count as one second, and as whole.
fn powers(player: &PlayerBody) -> [StatusBarPower; 6] {
    let powers = player.inventory().powers();
    let [invulnerability, invisibility, suit, light] = POWER_TICS;
    let timed = |tics: u16, all: u16| StatusBarPower {
        seconds: (tics / TICS_PER_SECOND).into(),
        percent: i32::from(tics) * 100 / i32::from(all),
    };
    let lasting = |held: bool| StatusBarPower {
        seconds: held.into(),
        percent: if held { 100 } else { 0 },
    };
    [
        timed(powers.invulnerability_tics(), invulnerability),
        lasting(powers.berserk()),
        timed(powers.invisibility_tics(), invisibility),
        timed(powers.radiation_suit_tics(), suit),
        lasting(powers.computer_map()),
        timed(powers.light_amplification_tics(), light),
    ]
}

#[cfg(test)]
mod tests;
