//! What the blocks of a patch change in the game's definitions.

use redlink_definitions::actors::{
    ActionFunction, ActorFlags, AmmoType, Id24Flag, Id24Flags, Mbf21Flag,
    Mbf21Flags, WeaponFlag, WeaponFlags, WeaponType,
};
use redlink_definitions::{
    ActorDefinition, AmmoDefinition, CompatibilityStandard, GameDefinitions,
    LumpName, NameTable, SoundId, SpriteId, State, StateArguments, StateId,
    WeaponChoice, WeaponDefinition, is_string_name,
};

use super::{Block, BlockKind, Patch, Problem, ProblemKind, Property, read};
use crate::translations::long_table_name;

/// Set in a state's `Sprite subnumber` for full brightness. Source:
/// `FF_FULLBRIGHT`.
const FULL_BRIGHT: i32 = 0x8000;
/// The fields of ammunition that the original has.
const ORIGINAL_AMMO: [&str; 2] = ["max ammo", "per ammo"];
/// The `Ammo type` of a weapon that uses none. Source: `am_noammo`.
const NO_AMMO: i32 = 5;
/// The same in ID24. Source: `am_noammo` in its specification.
const NO_AMMO_ID24: i32 = -1;
/// The values of `Monsters Infight`: parts of the machine code that DeHackEd
/// changes.
const INFIGHTING_OFF: i32 = 202;
const INFIGHTING_ON: i32 = 221;

/// The bit of a state's `MBF21 Bits` that halves its tics with fast monsters.
/// Source: `STATEF_SKILL5FAST`.
const SKILL5_FAST: u32 = 0x1;
/// The properties MBF21 added to things, states and weapons, in lower case.
///
/// `Dropped item` is ID24's, but older ports have it too, so it counts from
/// here on, as in Helion.
const MBF21_PROPERTIES: [&str; 9] = [
    "dropped item",
    "infighting group",
    "projectile group",
    "splash group",
    "mbf21 bits",
    "rip sound",
    "fast speed",
    "melee range",
    "ammo per shot",
];

type Change = Result<(), ProblemKind>;

impl Patch {
    /// Makes the patch's changes to `game`, and returns those that could not
    /// be made. The rest of the patch still counts.
    ///
    /// Give the definitions with the patches before this one already applied.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_resources::dehacked::Patch;
    ///
    /// let patch = Patch::read(b"Thing 2\nHit points = 30\nSpeed = fast\n");
    /// let mut game = GameDefinitions::builtin().clone();
    /// let problems = patch.apply(&mut game);
    /// assert_eq!(game.map_thing(3004).map(|it| it.health), Some(30));
    /// let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    /// assert_eq!(problems, ["line 3: `fast` is not a number"]);
    /// ```
    pub fn apply(&self, game: &mut GameDefinitions) -> Vec<Problem> {
        let mut problems = Vec::new();
        self.add_weapons(game);
        for block in &self.blocks {
            let mut report = |line, kind| problems.push(Problem { line, kind });
            if let Err(kind) = block.apply(game, &mut report) {
                report(block.line, kind);
            }
        }
        game.add_missing_states();
        if let Some(line) = self.starting_weapon_line()
            && game
                .weapon_types()
                .filter(|&it| game.weapon(it).choice.starts_raised())
                .count()
                != 1
        {
            problems.push(Problem { line, kind: ProblemKind::StartingWeapon });
        }
        for (line, name) in self.surplus_arguments(game) {
            let kind = ProblemKind::SurplusArgument(name.to_owned());
            problems.push(Problem { line, kind });
        }
        problems
    }

    /// Adds the weapons and ammunition that `game` lacks, so that others can
    /// name them before their own block. What cannot be added is reported with
    /// its block.
    fn add_weapons(&self, game: &mut GameDefinitions) {
        for block in &self.blocks {
            match block.kind {
                BlockKind::Weapon(number) => _ = game.add_weapon(number),
                BlockKind::Ammo(number) => _ = game.add_ammo(number),
                _ => {}
            }
        }
    }

    /// The last line that says what weapon the player starts with.
    fn starting_weapon_line(&self) -> Option<usize> {
        let weapons = |it: &&Block| matches!(it.kind, BlockKind::Weapon(_));
        let properties = self.blocks.iter().filter(weapons);
        properties
            .flat_map(|block| &block.properties)
            .filter(|it| it.name.to_ascii_lowercase().starts_with("initial "))
            .map(|it| it.line)
            .max()
    }

    /// The lines and names of the arguments past those that the action
    /// function of their state takes, which may come later in the patch.
    fn surplus_arguments<'a>(
        &'a self,
        game: &'a GameDefinitions,
    ) -> impl Iterator<Item = (usize, &'a str)> {
        let taken = |frame| {
            let action = game.state(StateId(frame)).and_then(|it| it.action);
            action.map_or(0, ActionFunction::argument_count)
        };
        self.blocks
            .iter()
            .filter(|_| {
                game.newest_standard().includes(CompatibilityStandard::Mbf21)
            })
            .filter_map(move |block| match block.kind {
                BlockKind::Frame(frame) => Some((block, taken(frame))),
                _ => None,
            })
            .flat_map(|(block, taken)| {
                block.properties.iter().filter_map(move |property| {
                    argument_index(&property.name)
                        .filter(|&index| index >= taken)
                        .map(|_| (property.line, property.name.as_str()))
                })
            })
    }
}

impl Block {
    /// Reports the properties it cannot apply. Fails if it cannot apply any.
    fn apply(
        &self,
        game: &mut GameDefinitions,
        report: &mut impl FnMut(usize, ProblemKind),
    ) -> Change {
        let standard = game.newest_standard();
        let mut each = |change: &mut dyn FnMut(&Property) -> Change| {
            for property in &self.properties {
                let allowed = self.kind.allows(property, standard);
                if let Err(kind) = allowed.and_then(|()| change(property)) {
                    report(property.line, kind);
                }
            }
        };
        match &self.kind {
            &BlockKind::Thing(number) => {
                let missing =
                    |known| absent(known, format!("thing {}", signed(number)));
                let known = full().thing_or_new(number).is_some();
                let mut thing =
                    game.thing_or_new(number).ok_or_else(|| missing(known))?;
                each(&mut |property| change_thing(&mut thing, property, game));
                game.replace_thing(number, thing);
            }
            &BlockKind::Frame(number) => {
                let id = StateId(number);
                let mut state = existing_state(game, id)?;
                each(&mut |property| change_state(&mut state, property, game));
                game.replace_state(id, state);
            }
            &BlockKind::Pointer { frame } => {
                let id = StateId(frame);
                let mut state = existing_state(game, id)?;
                each(&mut |property| change_action(&mut state, property, game));
                game.replace_state(id, state);
            }
            &BlockKind::Weapon(number) => {
                let weapon = weapon_type(game, number)?;
                let mut changed = game.weapon(weapon);
                each(&mut |property| {
                    change_weapon(&mut changed, property, game)
                });
                game.replace_weapon(weapon, changed);
            }
            &BlockKind::Ammo(number) => {
                let kind = ammo_type(game, number)?;
                let mut ammo = game.ammo(kind);
                let known = |it: &Property| {
                    ORIGINAL_AMMO.contains(&&*it.name.to_ascii_lowercase())
                };
                if self.properties.iter().all(known) {
                    ammo = ammo.with_original_amounts();
                }
                each(&mut |property| change_ammo(&mut ammo, property));
                game.replace_ammo(kind, ammo);
            }
            BlockKind::Misc => {
                each(&mut |property| change_misc(game, property));
            }
            // Which sound gives way when all channels are busy, which goes by
            // Redlink's own groups. See `SoundPriority`.
            BlockKind::Sound(_) => {}
            BlockKind::Sprite(_) => return Err(unsupported("Sprite")),
            BlockKind::Cheat => {
                each(&mut |property| change_cheat(game, property));
            }
            BlockKind::ActionFunctions => {
                each(&mut |property| name_action(game, property));
            }
            BlockKind::Strings => {
                let unknown = change_strings(game, &self.properties);
                if !unknown.is_empty() {
                    return Err(ProblemKind::UnknownStrings(unknown));
                }
            }
            BlockKind::ParTimes => {
                each(&mut |property| change_par_time(game, property));
            }
            &BlockKind::Names(table) => {
                each(&mut |property| change_name(game, table, property));
            }
            BlockKind::Include { file, .. } => {
                return Err(ProblemKind::IncludeOutsideFile(file.clone()));
            }
            BlockKind::Text { old, new } => {
                if !game.replace_text(old, new) {
                    let old = old.escape_default();
                    let text = format!("text `{old}` in the original");
                    return Err(ProblemKind::Missing(text));
                }
            }
        }
        Ok(())
    }
}

impl BlockKind {
    /// Fails for a property of MBF21 in a WAD made for an older standard.
    fn allows(
        &self,
        property: &Property,
        standard: CompatibilityStandard,
    ) -> Change {
        let name = property.name.to_ascii_lowercase();
        let added =
            matches!(self, Self::Thing(_) | Self::Frame(_) | Self::Weapon(_))
                && (MBF21_PROPERTIES.contains(&name.as_str())
                    || argument_index(&name).is_some());
        let too_new = (added
            && !standard.includes(CompatibilityStandard::Mbf21))
            || (self.is_id24_property(&name)
                && !standard.includes(CompatibilityStandard::Id24));
        if too_new {
            return Err(ProblemKind::TooNew(format!("`{}`", property.name)));
        }
        Ok(())
    }
}

/// Source: DeHackEd's names for the fields of `mobjinfo_t`.
fn change_thing(
    thing: &mut ActorDefinition,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    let number = || number(property);
    let state = || state(property, game);
    let sound = || sound(property, game);
    let (states, sounds) = (&mut thing.states, &mut thing.sounds);
    match property.name.to_ascii_lowercase().as_str() {
        // -1 is for things that no map places.
        "id #" => thing.editor_number = u16::try_from(number()?).ok(),
        "hit points" => thing.health = number()?,
        "reaction time" => thing.reaction_time = number()?,
        "pain chance" => thing.pain_chance = number()?,
        "speed" => thing.speed = number()?,
        "width" => thing.radius = map_units(number()?),
        "height" => thing.height = map_units(number()?),
        "mass" => thing.mass = number()?,
        "missile damage" => thing.damage = number()?,
        "bits" => return change_flags(&mut thing.flags, property, game),
        "initial frame" => states.spawn = state()?,
        "first moving frame" => states.see = state()?,
        "injury frame" => states.pain = state()?,
        "close attack frame" => states.melee = state()?,
        "far attack frame" => states.missile = state()?,
        "death frame" => states.death = state()?,
        "exploding frame" => states.xdeath = state()?,
        "respawn frame" => states.raise = state()?,
        "alert sound" => sounds.see = sound()?,
        "attack sound" => sounds.attack = sound()?,
        "pain sound" => sounds.pain = sound()?,
        "death sound" => sounds.death = sound()?,
        "action sound" => sounds.active = sound()?,
        _ => return change_thing_mbf21(thing, property, game),
    }
    Ok(())
}

/// Source: the MBF21 specification's names for what it adds to things.
fn change_thing_mbf21(
    thing: &mut ActorDefinition,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    let groups = &mut thing.groups;
    match property.name.to_ascii_lowercase().as_str() {
        "infighting group" => groups.infighting = Some(group(property)?),
        "projectile group" => groups.projectile = Some(number(property)?),
        "splash group" => groups.splash = Some(group(property)?),
        "mbf21 bits" => {
            let bits =
                |name: &str| Mbf21Flag::from_name(name).map(Mbf21Flag::bit);
            let (bits, unknown) = flag_bits(property, bits);
            thing.flags.mbf21 = Mbf21Flags::from_bits(bits);
            return unknown;
        }
        "rip sound" => thing.sounds.rip = sound(property, game)?,
        // A negative one leaves the speed as it is.
        "fast speed" => {
            thing.fast_speed =
                Some(number(property)?).filter(|&speed| speed >= 0);
        }
        "melee range" => thing.melee_range = map_units(number(property)?),
        _ => return change_thing_id24(thing, property, game),
    }
    Ok(())
}

/// Source: the ID24 specification's names for what it adds to things.
fn change_thing_id24(
    thing: &mut ActorDefinition,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    let pickup = &mut thing.pickup;
    match property.name.to_ascii_lowercase().as_str() {
        "id24 bits" => {
            let bit = |name: &str| Id24Flag::from_name(name).map(Id24Flag::bit);
            let (bits, unknown) = flag_bits(property, bit);
            thing.flags.id24 = Id24Flags::from_bits(bits);
            return unknown;
        }
        "dropped item" => {
            let item = optional_number(property)?;
            if item.is_some_and(|item| game.thing_or_new(item).is_none()) {
                return Err(missing(property));
            }
            thing.drop_item = item;
        }
        "min respawn tics" => thing.respawning.min_tics = number(property)?,
        "respawn dice" => thing.respawning.dice = number(property)?,
        "pickup ammo type" => pickup.ammo = optional_number(property)?,
        "pickup ammo category" => {
            pickup.ammo_category = optional_number(property)?;
        }
        "pickup weapon type" => pickup.weapon = optional_number(property)?,
        "pickup item type" => pickup.item = optional_number(property)?,
        "pickup bonus count" => pickup.flash = number(property)?,
        "pickup sound" => pickup.sound = sound(property, game)?,
        "pickup message" => {
            let name = property.value.to_ascii_uppercase();
            // Definitions stay in memory until the program ends, as do these.
            pickup.message = (!name.is_empty()).then(|| &*name.leak());
        }
        "translation" => {
            let long = long_table_name(&property.value);
            thing.translation =
                Some(long.map_or_else(|| lump_name(property), Ok)?);
        }
        "self damage factor" => {
            thing.self_damage = f64::from(number(property)?) / 65_536.0;
        }
        _ => return Err(unsupported(&property.name)),
    }
    Ok(())
}

/// A number, unless it is -1, which stands for none.
fn optional_number(property: &Property) -> Result<Option<u32>, ProblemKind> {
    let number = number(property)?;
    Ok((number != -1).then_some(number.cast_unsigned()))
}

fn lump_name(property: &Property) -> Result<LumpName, ProblemKind> {
    let name = property.value.split_whitespace().next().unwrap_or_default();
    let lump = LumpName::parse(name).ok().filter(|_| !name.is_empty());
    lump.ok_or_else(|| ProblemKind::NotAName(name.to_owned()))
}

/// Boom's patches may name the flags instead of adding up their numbers. A
/// name nobody knows does not keep the others from counting.
///
/// Flags newer than the definitions are left out, however they are given.
fn change_flags(
    flags: &mut ActorFlags,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    let mut set = |bits| {
        let mut allowed = bits;
        let mut newer = Vec::new();
        for (name, bit) in ActorFlags::newer_than(game.newest_standard(), bits)
        {
            allowed &= !bit;
            newer.push(name);
        }
        *flags = flags.with_bits(allowed);
        newer
    };
    let too_new = |newer: Vec<&str>| {
        if newer.is_empty() {
            return Ok(());
        }
        Err(ProblemKind::TooNew(format!("flag {}", newer.join(", "))))
    };
    let (bits, unknown) = flag_bits(property, ActorFlags::bit);
    let newer = set(bits);
    unknown.and_then(|()| too_new(newer))
}

/// The number of flags given as one or by their names, which `bit` knows, and
/// whether it knew them all.
fn flag_bits(
    property: &Property,
    bit: impl Fn(&str) -> Option<u32>,
) -> (u32, Change) {
    if let Some(bits) = property.number() {
        return (bits.cast_unsigned(), Ok(()));
    }
    let mut bits = 0;
    let mut unknown = Vec::new();
    let separators = ['+', '|', ',', ' ', '\t'];
    for name in property.value.split(separators).filter(|it| !it.is_empty()) {
        match bit(name) {
            Some(bit) => bits |= bit,
            None => unknown.push(name),
        }
    }
    if unknown.is_empty() {
        return (bits, Ok(()));
    }
    let what = format!("flag {}", unknown.join(", "));
    (bits, Err(ProblemKind::Missing(what)))
}

/// Source: DeHackEd's names for the fields of `state_t`.
fn change_state(
    changed: &mut State,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    if let Some(index) = argument_index(&property.name) {
        changed.arguments.set(index, number(property)?);
        return Ok(());
    }
    match property.name.to_ascii_lowercase().as_str() {
        "sprite number" => {
            let sprite = SpriteId(number(property)?.cast_unsigned());
            // A later line may name it.
            let has = |game: &GameDefinitions| {
                game.sprite(sprite).is_some() || game.takes_new_number(sprite.0)
            };
            if !has(game) {
                return Err(absent(has(full()), described(property)));
            }
            changed.sprite = sprite;
        }
        "sprite subnumber" => {
            let number = number(property)?;
            changed.frame = u8::try_from(number & !FULL_BRIGHT)
                .map_err(|_| missing(property))?;
            changed.bright = number & FULL_BRIGHT != 0;
        }
        "duration" => changed.tics = number(property)?,
        "next frame" => changed.next = state(property, game)?,
        "unknown 1" => changed.misc[0] = number(property)?,
        "unknown 2" => changed.misc[1] = number(property)?,
        "mbf21 bits" => {
            let bit = |name: &str| {
                name.eq_ignore_ascii_case("SKILL5FAST").then_some(SKILL5_FAST)
            };
            let (bits, unknown) = flag_bits(property, bit);
            changed.fast = bits & SKILL5_FAST != 0;
            return unknown;
        }
        "tranmap" => changed.translucency = Some(lump_name(property)?),
        _ => return Err(unsupported(&property.name)),
    }
    Ok(())
}

/// Which argument of a state `name` stands for: 0 for `Args1`.
fn argument_index(name: &str) -> Option<usize> {
    let name = name.to_ascii_lowercase();
    let number: usize = name.strip_prefix("args")?.parse().ok()?;
    (1..=StateArguments::COUNT).contains(&number).then(|| number - 1)
}

fn change_action(
    changed: &mut State,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    if !property.name.eq_ignore_ascii_case("Codep Frame") {
        return Err(unsupported(&property.name));
    }
    let source = state(property, game)?;
    // The action the state had before any patch, whatever its order.
    changed.action = existing_state(full(), source)?.action;
    Ok(())
}

/// Source: DeHackEd's names for the fields of `weaponinfo_t`, and those of
/// the MBF21 specification.
fn change_weapon(
    weapon: &mut WeaponDefinition,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    let state = || state(property, game);
    let states = &mut weapon.states;
    match property.name.to_ascii_lowercase().as_str() {
        "ammo type" => {
            weapon.ammo_type = match number(property)? {
                NO_AMMO => None,
                NO_AMMO_ID24
                    if game
                        .newest_standard()
                        .includes(CompatibilityStandard::Id24) =>
                {
                    None
                }
                kind => {
                    let kind = ammo_type(game, kind.cast_unsigned());
                    Some(kind.map_err(|_| missing(property))?)
                }
            };
        }
        // DeHackEd has the names of these two the wrong way around: the first
        // is `upstate`, which raises the weapon.
        "deselect frame" => states.select = state()?,
        "select frame" => states.deselect = state()?,
        "bobbing frame" => states.ready = state()?,
        "shooting frame" => states.fire = state()?,
        "firing frame" => states.flash = state()?,
        "ammo per shot" => {
            if number(property)? < 0 {
                return Err(missing(property));
            }
            weapon.ammo_per_shot = Some(amount(property)?);
        }
        "mbf21 bits" => {
            let bit =
                |name: &str| WeaponFlag::from_name(name).map(WeaponFlag::bit);
            let (bits, unknown) = flag_bits(property, bit);
            weapon.flags = WeaponFlags::from_bits(bits);
            return unknown;
        }
        _ => return change_weapon_choice(&mut weapon.choice, property, game),
    }
    Ok(())
}

/// Source: the ID24 specification's names for what it adds to weapons.
fn change_weapon_choice(
    choice: &mut WeaponChoice,
    property: &Property,
    game: &GameDefinitions,
) -> Change {
    let flag = || Ok(number(property)? != 0);
    let weapon = || {
        let number = optional_number(property)?;
        let known = |number| weapon_type(game, number).is_ok();
        if number.is_none_or(known) {
            Ok(number)
        } else {
            Err(missing(property))
        }
    };
    match property.name.to_ascii_lowercase().as_str() {
        "slot" => choice.slot = number(property)?,
        "slot priority" => choice.slot_priority = number(property)?,
        "switch priority" => choice.switch_priority = number(property)?,
        "initial owned" => choice.initial_owned = flag()?,
        "initial raised" => choice.initial_raised = flag()?,
        "carousel icon" => choice.icon = lump_name(property)?,
        "no switch with owned weapon" => choice.barred_by_weapon = weapon()?,
        "allow switch with owned weapon" => {
            choice.allowed_by_weapon = weapon()?;
        }
        "no switch with owned item" => {
            choice.barred_by_item = optional_number(property)?;
        }
        "allow switch with owned item" => {
            choice.allowed_by_item = optional_number(property)?;
        }
        _ => return Err(unsupported(&property.name)),
    }
    Ok(())
}

/// Source: DeHackEd's names for `maxammo` and `clipammo`, and those of the
/// ID24 specification.
fn change_ammo(ammo: &mut AmmoDefinition, property: &Property) -> Change {
    let name = property.name.to_ascii_lowercase();
    let factors = &mut ammo.skill_factors;
    if let Some(factor) =
        skill_index(&name).and_then(|skill| factors.get_mut(skill))
    {
        // `amount` would cut it off.
        *factor = number(property)?.max(0).cast_unsigned();
        return Ok(());
    }
    let amount = amount(property)?;
    match name.as_str() {
        "max ammo" => ammo.max = amount,
        "per ammo" => ammo.per_clip = amount,
        "initial ammo" => ammo.initial = amount,
        "max upgraded ammo" => ammo.max_upgraded = Some(amount),
        "box ammo" => ammo.box_amount = Some(amount),
        "backpack ammo" => ammo.backpack_amount = Some(amount),
        "weapon ammo" => ammo.weapon_amount = Some(amount),
        "dropped ammo" => ammo.dropped_clip = Some(amount),
        "dropped box ammo" => ammo.dropped_box = Some(amount),
        "dropped backpack ammo" => ammo.dropped_backpack = Some(amount),
        "dropped weapon ammo" => ammo.dropped_weapon = Some(amount),
        "deathmatch weapon ammo" => ammo.deathmatch_weapon = Some(amount),
        _ => return Err(unsupported(&property.name)),
    }
    Ok(())
}

/// Which skill's multiplier `name` stands for: 0 for `skill 1 multiplier`.
fn skill_index(name: &str) -> Option<usize> {
    let number = name.strip_prefix("skill ")?.strip_suffix(" multiplier")?;
    number.parse::<usize>().ok()?.checked_sub(1)
}

/// Source: DeHackEd's names for numbers in the original's code.
fn change_misc(game: &mut GameDefinitions, property: &Property) -> Change {
    let mut misc = game.misc();
    let amount = || amount(property);
    let class = || Ok(u8::try_from(amount()?).unwrap_or(u8::MAX));
    match property.name.to_ascii_lowercase().as_str() {
        "initial health" => misc.initial_health = amount()?,
        "initial bullets" => {
            let initial = amount()?;
            let bullets = game.ammo(AmmoType::Bullets);
            let changed = AmmoDefinition { initial, ..bullets };
            game.replace_ammo(AmmoType::Bullets, changed);
        }
        "max health" => misc.max_health = amount()?,
        "max armor" => misc.max_armor = amount()?,
        "green armor class" => misc.green_armor_class = class()?,
        "blue armor class" => misc.blue_armor_class = class()?,
        "max soulsphere" => misc.max_soulsphere = amount()?,
        "soulsphere health" => misc.soulsphere_health = amount()?,
        "megasphere health" => misc.megasphere_health = amount()?,
        "god mode health" => misc.god_mode_health = amount()?,
        "idfa armor" => misc.idfa_armor = amount()?,
        "idfa armor class" => misc.idfa_armor_class = class()?,
        "idkfa armor" => misc.idkfa_armor = amount()?,
        "idkfa armor class" => misc.idkfa_armor_class = class()?,
        "bfg cells/shot" => {
            let old = game.weapon(WeaponType::Bfg9000);
            let ammo_use = amount()?;
            // The last one in the patch counts.
            let ammo_per_shot = old.ammo_per_shot.map(|_| ammo_use);
            let bfg = WeaponDefinition { ammo_use, ammo_per_shot, ..old };
            game.replace_weapon(WeaponType::Bfg9000, bfg);
        }
        "monsters infight" => {
            misc.monsters_infight = match number(property)? {
                INFIGHTING_OFF => false,
                INFIGHTING_ON => true,
                _ => return Err(missing(property)),
            };
        }
        _ => return Err(unsupported(&property.name)),
    }
    game.replace_misc(misc);
    Ok(())
}

/// Source: DeHackEd's names for the letters in `st_stuff.c`.
fn change_cheat(game: &mut GameDefinitions, property: &Property) -> Change {
    // DeHackEd writes the byte that ends a code in the original, 255, which
    // is not a character of its own.
    let end = char::REPLACEMENT_CHARACTER;
    let code = property.value.split(end).next().unwrap_or_default();
    if game.replace_cheat(&property.name, code.trim()) {
        Ok(())
    } else {
        Err(unsupported(&property.name))
    }
}

/// Gives a state the action function with a name, as in `Frame 5 = Look`.
/// Source: `deh_procPointer` of Boom.
fn name_action(game: &mut GameDefinitions, property: &Property) -> Change {
    let unknown = || ProblemKind::UnknownText(property.name.clone());
    let frame = property
        .name
        .split_once(|it: char| it.is_ascii_whitespace())
        .filter(|(word, _)| word.eq_ignore_ascii_case("frame"))
        .and_then(|(_, frame)| read::row_number(frame.trim()));
    let id = StateId(frame.ok_or_else(unknown)?);
    let mut state = existing_state(game, id)?;
    // Some patches add a remark after the name.
    let name = property.value.split_whitespace().next().unwrap_or_default();
    state.action = if name.eq_ignore_ascii_case("NULL") {
        None
    } else {
        let action = ActionFunction::from_name(name);
        let action = action.ok_or_else(|| unsupported(name))?;
        if !game.newest_standard().includes(action.introduced_by()) {
            return Err(ProblemKind::TooNew(format!("`{name}`")));
        }
        Some(action)
    };
    game.replace_state(id, state);
    Ok(())
}

/// Returns the names of the strings that Redlink does not show. Other ports
/// have many more than the original, so a patch may well have dozens. Those of
/// ID24 may add their own, whose names start with `USER_`.
/// Source: `deh_procStrings` of Boom.
fn change_strings(
    game: &mut GameDefinitions,
    strings: &[Property],
) -> Vec<String> {
    let id24 = game.newest_standard().includes(CompatibilityStandard::Id24);
    let mut unknown = Vec::new();
    for Property { name, value, .. } in strings {
        let name = name.to_ascii_uppercase();
        let is_own = id24 && name.starts_with("USER_");
        if is_own || is_string_name(&name) {
            game.replace_string(&name, value);
        } else {
            unknown.push(name);
        }
    }
    unknown
}

/// Reads `par 1 1 30` for a map of an episode and `par 1 30` for others.
/// Source: `deh_procPars` of Boom.
fn change_par_time(game: &mut GameDefinitions, property: &Property) -> Change {
    let wrong = || {
        let Property { name, value, .. } = property;
        ProblemKind::NotAParTime(format!("{name} {value}"))
    };
    if !property.name.eq_ignore_ascii_case("par") {
        return Err(wrong());
    }
    let numbers: Vec<u16> = property
        .value
        .split_whitespace()
        .map_while(|number| number.parse().ok())
        .collect();
    let (map, seconds) = match *numbers {
        [episode, map, seconds, ..] => (format!("E{episode}M{map}"), seconds),
        [map, seconds] => (format!("MAP{map:02}"), seconds),
        _ => return Err(wrong()),
    };
    game.replace_par_seconds(&map, seconds);
    Ok(())
}

/// Reads `TROO = FROG` and `0 = FROG`. Names are the original's, whatever a
/// patch calls them.
fn change_name(
    game: &mut GameDefinitions,
    table: NameTable,
    property: &Property,
) -> Change {
    let Property { name: old, value, .. } = property;
    // Some patches add a remark after the name.
    let new = value.split_whitespace().next().unwrap_or_default();
    let lump =
        table.lump(new).ok_or_else(|| ProblemKind::NotAName(new.to_owned()))?;
    let number = read::row_number(old).or_else(|| table.number_of(old));
    if number.is_some_and(|number| game.replace_name(table, number, lump)) {
        return Ok(());
    }
    let what = match table {
        NameTable::Sprites => "sprite",
        NameTable::Sounds => "sound",
        NameTable::Songs => "song",
    };
    Err(ProblemKind::Missing(format!("{what} {old}")))
}

/// The weapon with this number, if the game has it.
fn weapon_type(
    game: &GameDefinitions,
    number: u32,
) -> Result<WeaponType, ProblemKind> {
    let known = || full().weapon_numbered(number).is_some();
    game.weapon_numbered(number).ok_or_else(|| {
        if game.takes_new_weapon(number)
            && game.weapon_types().count() >= GameDefinitions::MOST_WEAPONS
        {
            return ProblemKind::TooMany("weapons");
        }
        absent(known(), format!("weapon {}", signed(number)))
    })
}

/// The ammunition with this number, if the game has it.
fn ammo_type(
    game: &GameDefinitions,
    number: u32,
) -> Result<AmmoType, ProblemKind> {
    let known = || full().ammo_numbered(number).is_some();
    game.ammo_numbered(number).ok_or_else(|| {
        if game.takes_new_weapon(number)
            && game.ammo_types().count() >= GameDefinitions::MOST_AMMO_TYPES
        {
            return ProblemKind::TooMany("kinds of ammunition");
        }
        absent(known(), format!("ammo {}", signed(number)))
    })
}

fn existing_state(
    game: &GameDefinitions,
    id: StateId,
) -> Result<State, ProblemKind> {
    game.state_or_new(id).ok_or_else(|| {
        let known = full().state_or_new(id).is_some();
        absent(known, format!("frame {}", signed(id.0)))
    })
}

fn state(
    property: &Property,
    game: &GameDefinitions,
) -> Result<StateId, ProblemKind> {
    let id = StateId(number(property)?.cast_unsigned());
    let has = |game: &GameDefinitions| game.state_or_new(id).is_some();
    let found = has(game).then_some(id);
    found.ok_or_else(|| absent(has(full()), described(property)))
}

fn sound(
    property: &Property,
    game: &GameDefinitions,
) -> Result<SoundId, ProblemKind> {
    let id = SoundId(number(property)?.cast_unsigned());
    let has = |game: &GameDefinitions| {
        id == SoundId(0)
            || game.sound_lump(id).is_some()
            || game.takes_new_number(id.0)
    };
    let found = has(game).then_some(id);
    found.ok_or_else(|| absent(has(full()), described(property)))
}

fn number(property: &Property) -> Result<i32, ProblemKind> {
    property
        .number()
        .ok_or_else(|| ProblemKind::NotANumber(property.value.clone()))
}

/// The number of a group that things can be in.
fn group(property: &Property) -> Result<i32, ProblemKind> {
    let group = number(property)?;
    if group < 0 { Err(missing(property)) } else { Ok(group) }
}

/// An amount the player carries, from nothing to as much as there can be.
fn amount(property: &Property) -> Result<u16, ProblemKind> {
    let number = number(property)?.max(0);
    Ok(u16::try_from(number).unwrap_or(u16::MAX))
}

/// Widths and heights are in 65,536ths of a map unit. Source: `FRACUNIT`.
fn map_units(number: i32) -> f64 {
    f64::from(number) / 65_536.0
}

fn missing(property: &Property) -> ProblemKind {
    absent(false, described(property))
}

/// The definitions that lack nothing for being too new.
fn full() -> &'static GameDefinitions {
    GameDefinitions::with_id24()
}

fn described(property: &Property) -> String {
    let Property { name, value, .. } = property;
    format!("{} {value}", name.to_ascii_lowercase())
}

/// A row's number as patches write it: ID24's are negative.
const fn signed(number: u32) -> i32 {
    number.cast_signed()
}

/// Why the definitions lack `what`: it is newer than they are if the full
/// tables know it, and else does not exist.
fn absent(known: bool, what: String) -> ProblemKind {
    if known { ProblemKind::TooNew(what) } else { ProblemKind::Missing(what) }
}

fn unsupported(name: &str) -> ProblemKind {
    ProblemKind::Unsupported(name.to_owned())
}
