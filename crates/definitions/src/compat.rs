//! Which rules interpret a map's specials.
//!
//! A profile has two independent axes. The game family decides which
//! special numbering exists at all. The compatibility level names the
//! behavior profile within a family.
//! Behavior that differs between generations asks the profile through a named
//! predicate. The profile keeps its level to itself, so no other code can
//! compare levels.

use std::fmt;

mod options;

pub use options::{CompatOption, CompatOptions};

/// Game whose rules a map was made for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameFamily {
    /// Doom, Doom II, Final Doom, Freedoom and Chex Quest, which share one
    /// special numbering.
    Doom,
    /// Heretic game rules and special numbering.
    Heretic,
    /// Hexen game rules and special numbering.
    Hexen,
    /// Strife game rules and special numbering.
    Strife,
}

/// Historical engine generation or named feature-standard profile.
///
/// The variants are not an ordered capability ladder. A port's numeric
/// complevels are aliases for some of these profiles, not universal IDs.
///
/// ```
/// use redlink_definitions::{CompatLevel, CompatibilityStandard};
///
/// let level = CompatLevel::FinalDoom;
/// assert_eq!(level.standard(), CompatibilityStandard::Vanilla);
/// assert!(level.has_parameters());
/// assert!(!CompatLevel::Id24.has_parameters());
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatLevel {
    /// Doom 1.2, before line specials 99–141 existed.
    Doom12,
    /// Doom 1.666, which added line specials 99–141.
    Doom1666,
    /// Doom and Doom II 1.9.
    Doom19,
    /// Ultimate Doom release profile within the Doom family.
    UltimateDoom,
    /// Final Doom release profile within the Doom family.
    FinalDoom,
    /// Boom 2.02: generalized line and sector specials.
    Boom,
    /// Marine's Best Friend compatibility profile.
    Mbf,
    /// MBF21 compatibility profile.
    Mbf21,
    /// The ID24 feature specification. It has no action parameters yet.
    Id24,
}

/// Named map/gameplay feature standard, independent of engine map limits. From
/// the oldest to the newest, each [includes](Self::includes) those before it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatibilityStandard {
    /// Original Doom-family actions, including the release-specific variants
    /// in [`CompatLevel`]. Redlink always loads these maps limit-removing.
    Vanilla,
    /// Boom 2.02 features.
    Boom,
    /// Marine's Best Friend features.
    Mbf,
    /// MBF21 specification features.
    Mbf21,
    /// ID24 specification features.
    Id24,
}

impl CompatibilityStandard {
    /// The newest standard that added anything Redlink's tables hold.
    pub const NEWEST: Self = Self::Mbf21;

    /// Whether content made for `older` works under this standard. Each
    /// standard adds to the one before it; only rules may change back.
    ///
    /// ```
    /// use redlink_definitions::CompatibilityStandard as Standard;
    ///
    /// assert!(Standard::Mbf.includes(Standard::Boom));
    /// assert!(!Standard::Boom.includes(Standard::Mbf));
    /// ```
    #[must_use]
    pub const fn includes(self, older: Self) -> bool {
        self as u8 >= older as u8
    }
}

impl CompatLevel {
    /// The named standard represented by this engine-generation profile.
    /// See the [example](Self).
    #[must_use]
    pub const fn standard(self) -> CompatibilityStandard {
        match self {
            Self::Doom12
            | Self::Doom1666
            | Self::Doom19
            | Self::UltimateDoom
            | Self::FinalDoom => CompatibilityStandard::Vanilla,
            Self::Boom => CompatibilityStandard::Boom,
            Self::Mbf => CompatibilityStandard::Mbf,
            Self::Mbf21 => CompatibilityStandard::Mbf21,
            Self::Id24 => CompatibilityStandard::Id24,
        }
    }

    /// Whether Redlink has any parameter set for the selected standard. This is
    /// deliberately separate from partial action coverage within a configured
    /// standard. ID24 remains a named standard but cannot yet configure a
    /// runtime map. See the [example](Self).
    #[must_use]
    pub const fn has_parameters(self) -> bool {
        !matches!(self, Self::Id24)
    }
}

/// Switches for single engine quirks, documented in
/// `docs/compatibility/flags.md`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompatibilityFlags {
    /// Hitscans and autoaim test a thing along the diagonal of its box, as
    /// the original does, not the whole box.
    pub hitscan_thing_diagonal: bool,
    /// Hitscans miss a thing whose centre is outside the blockmap blocks
    /// the shot crosses.
    pub blockmap_hitscan_miss: bool,
    /// Movement checks find only actors whose centre lies in a blockmap
    /// block within 32 units of the mover, so they miss parts of wider
    /// ones, as the original does. Off, every touching actor is found.
    pub blocklink_misses: bool,
    /// Solid things block walking bodies whatever their heights, as the
    /// original does; only missiles pass over and under them.
    pub infinitely_tall_things: bool,
    /// A blocked player slides along walls as the original does: corner
    /// traces find the wall, and the body keeps only the rest of its move
    /// along it. Off, the move is projected along each wall at full speed.
    pub classic_wall_sliding: bool,
    /// The sky keeps its colours under invulnerability's inverse colormap,
    /// as the original draws it. Off, the sky turns grey with the rest.
    pub sky_unaffected_by_invulnerability: bool,
    /// Every cheat but the level warp and the map cheat does nothing on
    /// Nightmare, as the released executables behave.
    pub nightmare_refuses_cheats: bool,
    /// A move of over 15 units is tried in halves only toward positive x
    /// or y, as the original does, so fast bodies moving the other ways
    /// can skip thin walls. Off, every fast move is split.
    pub positive_moves_split_only: bool,
    /// On MAP30 alone, a monster that teleports or a boss cube brings kills
    /// whatever stands where it lands, the player too, as the original
    /// does. From MBF on, those of boss cubes do so on every map, and no
    /// others. Off, monsters never telefrag.
    pub monsters_telefrag_on_map30: bool,
    /// A slide trace of 16 units or less along each axis meets any wall in
    /// the blockmap blocks it crosses whose line, extended without end,
    /// it crosses, as the original does. Off, only walls it reaches.
    pub slide_traces_whole_lines: bool,
    /// A corpse, the dead player's too, half off a step keeps sliding with
    /// no friction while it moves over 1/4 unit a tic, as the original does.
    /// Off, friction slows every body on the floor.
    pub corpses_slide_off_steps: bool,
    /// A bullet flies on through the floor or ceiling it meets and stops
    /// only at a wall, where its puff appears, as the original does. Off,
    /// it stops at the floor or ceiling.
    pub shots_pass_through_planes: bool,
    /// Where the map draws nothing, as on a wall without a texture, the view
    /// keeps the earlier frames' pixels, as the original does. Off, it
    /// shows a plain background colour.
    pub hall_of_mirrors: bool,
    /// Pain elementals stop spawning Lost Souls while the map holds more than twenty.
    pub lost_soul_limit: bool,
    /// Removing an actor stops its sound at once, as the original does.
    /// Off, the sound plays out from the actor's last position.
    pub sounds_cut_on_removal: bool,
}

impl CompatibilityFlags {
    /// The default flags: original Doom 1.9 rules, except where a flag's
    /// documentation says otherwise.
    pub const DEFAULT: Self = Self {
        hitscan_thing_diagonal: false,
        blockmap_hitscan_miss: true,
        blocklink_misses: false,
        infinitely_tall_things: true,
        classic_wall_sliding: true,
        sky_unaffected_by_invulnerability: true,
        nightmare_refuses_cheats: true,
        positive_moves_split_only: true,
        monsters_telefrag_on_map30: true,
        slide_traces_whole_lines: true,
        corpses_slide_off_steps: true,
        shots_pass_through_planes: false,
        hall_of_mirrors: true,
        lost_soul_limit: true,
        sounds_cut_on_removal: false,
    };
}

impl Default for CompatibilityFlags {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Rules used to translate and execute one map's specials.
///
/// ```
/// use redlink_definitions::{
///     CompatLevel, CompatibilityProfile, CompatibilityStandard, GameFamily,
/// };
///
/// let classic = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Doom19);
/// let boom = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
/// assert!(classic.has_doom_1666_specials());
/// assert!(classic.zero_tag_selects_untagged_sectors());
/// assert!(!boom.zero_tag_selects_untagged_sectors());
/// assert!(boom.has_generalized_specials());
///
/// // A floor and a door can move in one sector only from Boom on, which also
/// // reads its own lumps for animated textures and switches.
/// assert!(classic.shares_sector_mover_slot());
/// assert!(boom.has_texture_definition_lumps());
///
/// // A walk-over line without a target is gone in Doom, but not in Boom.
/// assert!(classic.uses_up_idle_triggers());
/// assert!(!boom.uses_up_idle_triggers());
///
/// // A Boom floor stops at the ceiling.
/// assert!(boom.planes_hold_at_obstacles());
///
/// // A side without a texture has no height for a floor to rise by.
/// assert!(boom.ignores_missing_textures());
///
/// // A door may light other sectors as it opens.
/// assert!(boom.doors_light_tagged_sectors());
///
/// // A step that is already moving adds nothing to the steps after it.
/// assert!(!boom.counts_busy_stairs());
///
/// // A push may carry a monster over a ledge it would not walk off.
/// assert!(boom.momentum_crosses_ledges());
///
/// // A corpse or an item on a conveyor slides past what blocks others.
/// assert!(boom.nonsolid_actors_pass_bodies());
///
/// // The view bobs as the player walks, not as a conveyor carries them.
/// assert!(boom.view_bobs_by_own_thrust());
///
/// // Boom mends how Doom raises crushed corpses and spits lost souls.
/// assert!(classic.crushed_corpses_rise_as_ghosts() && classic.limits_lost_souls());
/// assert!(!boom.crushed_corpses_rise_as_ghosts() && !boom.limits_lost_souls());
/// assert!(!boom.lost_souls_appear_behind_walls());
///
/// // Monsters free themselves from door tracks, walls below a sky stop shots,
/// // and god mode stops everything.
/// assert!(!boom.monsters_stick_in_door_tracks());
/// assert!(!boom.walls_below_sky_swallow_shots());
/// assert!(!boom.god_mode_has_limits());
///
/// // Boom's sectors look only at others, for heights and for light.
/// assert!(!boom.sectors_neighbor_themselves());
/// assert!(!boom.first_brightest_light_goes_to_all());
///
/// // Its doors, platforms and stairs differ in small ways, too.
/// assert!(!boom.blazing_doors_sound_twice() && !boom.changing_platforms_retry());
/// assert!(boom.fast_stairs_crush() && !classic.fast_stairs_crush());
///
/// // Boom's pass-through flag lets one use work several lines.
/// assert!(boom.has_pass_use_flag());
///
/// // MBF21 adds lines that stop walking monsters, 4096, or players, 8192. Flag
/// // 2048 means that a line's higher flags are left from an old tool.
/// let mbf21 = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Mbf21);
/// assert_eq!((boom.line_flags(0x3204), mbf21.line_flags(0x3204)), (0x204, 0x3204));
/// assert_eq!(mbf21.line_flags(0x3A04), 0x4);
/// assert!(mbf21.has_mbf21_specials() && !boom.has_mbf21_specials());
///
/// // In MBF only a monster out of a boss cube kills what it lands on, and
/// // a dead player who slides over an exit no longer leaves the level.
/// let mbf = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Mbf);
/// assert!(mbf.only_cube_monsters_telefrag() && !mbf.dead_players_exit());
/// assert!(!boom.only_cube_monsters_telefrag() && boom.dead_players_exit());
///
/// // Boom's monsters remember their last enemy. Only MBF's look for another
/// // one while they do not see it, and no level has them help each other.
/// assert!(!classic.monsters_remember_enemies() && boom.monsters_remember_enemies());
/// assert!(!boom.monsters_rethink_targets() && mbf.monsters_rethink_targets());
/// assert!(mbf.monsters_infight() && !mbf.monsters_help_friends());
///
/// // MBF's monsters watch out for crushers, and ride lifts with their target.
/// assert!(!boom.monsters_avoid_moving_ceilings() && !boom.monsters_stay_on_lifts());
/// assert!(mbf.monsters_avoid_moving_ceilings() && mbf.monsters_stay_on_lifts());
///
/// // They step back from a ledge they hang over, but climb no steep stairs. Dogs
/// // jump down to a friend. In MBF21 a push no longer moves anyone over a ledge.
/// assert!(mbf.monsters_step_back_from_ledges() && !mbf.monsters_climb_steep_stairs());
/// assert!(mbf.dogs_jump_down() && !boom.dogs_jump_down());
/// let mbf21 = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Mbf21);
/// assert!(mbf.momentum_crosses_ledges() && !mbf21.momentum_crosses_ledges());
///
/// // Corpses and barrels tip over the ledges they hang from.
/// assert!(mbf.objects_tip_over_ledges() && !boom.objects_tip_over_ledges());
///
/// // Only a WAD's own options have monsters back away from the player's fist,
/// // or change how friction and friends work.
/// assert!(!mbf.monsters_back_away() && mbf.friction_works_on_monsters());
/// assert_eq!(mbf.friend_distance(), 128);
///
/// // MBF21 mends what Boom and MBF left of Doom's defects.
/// for mends in [
///     CompatibilityProfile::spawned_monsters_respawn,
///     CompatibilityProfile::lost_souls_bounce_off_ceilings,
///     CompatibilityProfile::slow_conveyors_carry_dolls,
/// ] {
///     assert!(!mends(mbf) && mends(mbf21));
/// }
/// assert!(mbf21.spawned_things_take_sides());
///
/// // A map cannot run by ID24's rules yet.
/// let id24 = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Id24);
/// assert_eq!(id24.unsupported_standard(), Some(CompatibilityStandard::Id24));
/// assert_eq!(boom.unsupported_standard(), None);
///
/// // The log shows the level a map runs at.
/// assert_eq!(mbf.to_string(), "Mbf");
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompatibilityProfile {
    /// Game family whose action numbering and rules interpret the map.
    pub game: GameFamily,
    /// Engine generation or named feature standard used for this map. Private,
    /// so that others must ask for a rule by its name.
    level: CompatLevel,
    /// What the map's WAD says in its `OPTIONS` lump, which counts from Boom's
    /// rules on.
    pub options: CompatOptions,
    /// Independent switches that select individual compatibility behaviors.
    pub flags: CompatibilityFlags,
}

impl CompatibilityProfile {
    /// Doom 1.9 rules. Vanilla maps are always limit-removing; this profile
    /// does not restore original map-size limits.
    pub const DEFAULT: Self = Self {
        game: GameFamily::Doom,
        level: CompatLevel::Doom19,
        options: CompatOptions::NONE,
        flags: CompatibilityFlags::DEFAULT,
    };

    #[must_use]
    /// Creates a profile with the specified game family and compatibility
    /// level, using default compatibility flags. See the [example](Self).
    pub const fn new(game: GameFamily, level: CompatLevel) -> Self {
        Self {
            game,
            level,
            options: CompatOptions::NONE,
            flags: CompatibilityFlags::DEFAULT,
        }
    }

    /// This profile with what the map's WAD says in its `OPTIONS` lump.
    /// See the [example](CompatOptions).
    #[must_use]
    pub const fn with_options(self, options: CompatOptions) -> Self {
        Self { options, ..self }
    }

    /// The standard this profile asks for, if Redlink has no
    /// [parameters](CompatLevel::has_parameters) for it.
    /// See the [example](Self).
    #[must_use]
    pub fn unsupported_standard(self) -> Option<CompatibilityStandard> {
        (!self.level.has_parameters()).then(|| self.level.standard())
    }

    /// Whether `option` is on: as the WAD says, or else as its level has it.
    /// A level older than the option does not let the WAD set it.
    fn turns_on(self, option: CompatOption) -> bool {
        let standard = self.level.standard();
        let default = option.default_under(standard);
        if !option.can_be_set_under(standard) {
            return default;
        }
        self.options.get(option).unwrap_or(default)
    }

    /// Whether classic line specials 99–141 exist. See the [example](Self).
    #[must_use]
    pub fn has_doom_1666_specials(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Doom1666
                | CompatLevel::Doom19
                | CompatLevel::UltimateDoom
                | CompatLevel::FinalDoom
                | CompatLevel::Boom
                | CompatLevel::Mbf
                | CompatLevel::Mbf21
        )
    }

    /// Whether a tagged action on a line with tag 0 selects every sector whose
    /// tag is 0. Classic engines do; Boom made such lines inert, except those
    /// that only change light.
    /// See the [example](Self).
    #[must_use]
    pub fn zero_tag_selects_untagged_sectors(self) -> bool {
        self.turns_on(CompatOption::ZeroTags)
    }

    /// Classic sectors share one owner slot across floor and ceiling movers.
    /// See the [example](Self).
    #[must_use]
    pub fn shares_sector_mover_slot(self) -> bool {
        matches!(self.level.standard(), CompatibilityStandard::Vanilla)
    }

    /// Whether Boom's `ANIMATED` and `SWITCHES` lumps, when present, replace
    /// the built-in animated ranges and switch pairs. See the [example](Self).
    #[must_use]
    pub fn has_texture_definition_lumps(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Boom | CompatLevel::Mbf | CompatLevel::Mbf21
        )
    }

    /// Whether a once-only line that is walked over or shot is used up even
    /// when it started nothing. Classic engines do so; Boom keeps such a line
    /// for another try. See the [example](Self).
    #[must_use]
    pub fn uses_up_idle_triggers(self) -> bool {
        matches!(self.level.standard(), CompatibilityStandard::Vanilla)
    }

    /// Whether a moving floor or ceiling holds at what is in its way: at the
    /// other plane, and a crushing floor at the body it damages. Classic
    /// planes pass through both, but do not come down from under a body
    /// that is stuck. Source: `comp_floors`. See the [example](Self).
    #[must_use]
    pub fn planes_hold_at_obstacles(self) -> bool {
        !self.turns_on(CompatOption::Floors)
    }

    /// Whether only sides with a texture count for the shortest texture that
    /// a floor or ceiling moves by. Classic engines count a side without one
    /// as the first texture. Source: Boom's `P_FindShortestTextureAround`.
    /// See the [example](Self).
    #[must_use]
    pub fn ignores_missing_textures(self) -> bool {
        !self.turns_on(CompatOption::Model)
    }

    /// Whether the tag of a door that is opened through its own line selects
    /// sectors that brighten with it. Source: `comp_doorlight`.
    /// See the [example](Self).
    #[must_use]
    pub fn doors_light_tagged_sectors(self) -> bool {
        !self.turns_on(CompatOption::DoorLight)
    }

    /// Whether stairs grow by a step at each busy sector they pass over, and
    /// look for more stairs only past the last step built. Boom's stairs do
    /// neither. Source: `comp_stairs`. See the [example](Self).
    #[must_use]
    pub fn counts_busy_stairs(self) -> bool {
        self.turns_on(CompatOption::Stairs)
    }

    /// Whether momentum carries any actor over a ledge, as a conveyor does at
    /// its end. In classic engines a ledge of more than a step stops all but
    /// corpses and actors with `MF_DROPOFF` or `MF_FLOAT`, and in MBF21 all
    /// but those and what a conveyor carries. Source: Boom's `dropoff` of
    /// `P_TryMove`, and `comp_ledgeblock`. See the [example](Self).
    #[must_use]
    pub fn momentum_crosses_ledges(self) -> bool {
        !self.turns_on(CompatOption::LedgeBlock)
    }

    /// Whether a monster that hangs over a ledge steps back from it, where it
    /// would otherwise be stuck. Source: `comp_dropoff`.
    /// See the [example](Self).
    #[must_use]
    pub fn monsters_step_back_from_ledges(self) -> bool {
        !self.turns_on(CompatOption::Dropoff)
    }

    /// Whether monsters go up and down stairs that are too steep for others,
    /// as long as no single step is too high. Source: `monkeys`.
    /// See the [example](Self).
    #[must_use]
    pub fn monsters_climb_steep_stairs(self) -> bool {
        self.turns_on(CompatOption::Monkeys)
    }

    /// Whether dogs jump down to a friend from heights that stop monsters.
    /// Source: `dog_jumping`. See the [example](Self).
    #[must_use]
    pub fn dogs_jump_down(self) -> bool {
        self.turns_on(CompatOption::DogJumping)
    }

    /// Whether a moving actor that blocks nothing, such as a corpse or an
    /// item on a conveyor, passes through solid bodies. Source: Boom's
    /// `PIT_CheckThing`. See the [example](Self).
    #[must_use]
    pub fn nonsolid_actors_pass_bodies(self) -> bool {
        self.level.standard() != CompatibilityStandard::Vanilla
    }

    /// Whether only the player's own moves bob the view and the weapon, not
    /// what pushes or carries the player. Boom itself still bobs by the whole
    /// momentum; this is MBF's correction. Source: MBF's `P_Bob`.
    /// See the [example](Self).
    #[must_use]
    pub fn view_bobs_by_own_thrust(self) -> bool {
        self.level.standard() != CompatibilityStandard::Vanilla
    }

    /// Whether a crushed corpse that an arch-vile raises keeps its size of
    /// nothing. Boom's gets its class's size back. Source: `comp_vile`.
    /// See the [example](Self).
    #[must_use]
    pub fn crushed_corpses_rise_as_ghosts(self) -> bool {
        self.turns_on(CompatOption::Vile)
    }

    /// Whether pain elementals stop spitting lost souls while there are many:
    /// in classic engines, unless [`CompatibilityFlags::lost_soul_limit`] is
    /// off. Source: `comp_pain`. See the [example](Self).
    #[must_use]
    pub fn limits_lost_souls(self) -> bool {
        self.flags.lost_soul_limit && self.turns_on(CompatOption::Pain)
    }

    /// Whether a pain elemental can spit a lost soul past a line that stops
    /// monsters, or into a floor. In Boom the first is not spat, and the
    /// second dies. Source: `comp_skull`. See the [example](Self).
    #[must_use]
    pub fn lost_souls_appear_behind_walls(self) -> bool {
        self.turns_on(CompatOption::Skull)
    }

    /// Whether a blocked monster always stops at the door it opens, even if
    /// the door's track is what blocks it. Source: `comp_doorstuck`.
    /// See the [example](Self).
    #[must_use]
    pub fn monsters_stick_in_door_tracks(self) -> bool {
        self.turns_on(CompatOption::DoorStuck)
    }

    /// Whether a wall below a sky behind it swallows shots and missiles, as
    /// one above the sky does. Source: `PTR_ShootTraverse` and
    /// `P_XYMovement`, with Boom's `demo_compatibility`.
    /// See the [example](Self).
    #[must_use]
    pub fn walls_below_sky_swallow_shots(self) -> bool {
        matches!(self.level.standard(), CompatibilityStandard::Vanilla)
    }

    /// Whether god mode ends in a sector that ends the level, and does not
    /// stop damage of 1000 or more. Source: `comp_god`.
    /// See the [example](Self).
    #[must_use]
    pub fn god_mode_has_limits(self) -> bool {
        self.turns_on(CompatOption::God)
    }

    /// Whether a sector counts as its own neighbor across a line that has it on
    /// both sides, as when a floor looks for the lowest one around. Source:
    /// `getNextSector`, with Boom's `comp_model`. See the [example](Self).
    #[must_use]
    pub fn sectors_neighbor_themselves(self) -> bool {
        self.turns_on(CompatOption::Model)
    }

    /// Whether the brightest light around the first sector of a tag goes to
    /// all of them. In Boom each gets the brightest around itself. Source:
    /// `EV_LightTurnOn`, with Boom's `comp_model`. See the [example](Self).
    #[must_use]
    pub fn first_brightest_light_goes_to_all(self) -> bool {
        self.turns_on(CompatOption::Model)
    }

    /// Whether a blazing door sounds again when it has shut. Source:
    /// `comp_blazing`. See the [example](Self).
    #[must_use]
    pub fn blazing_doors_sound_twice(self) -> bool {
        self.turns_on(CompatOption::Blazing)
    }

    /// Whether a rising floor that takes on another flat tries again after a
    /// body sent it back down. In Boom it stays down. Source: `T_PlatRaise`,
    /// with Boom's `comp_floors`. See the [example](Self).
    #[must_use]
    pub fn changing_platforms_retry(self) -> bool {
        self.turns_on(CompatOption::Floors)
    }

    /// Whether fast stairs of 16 units a step crush what they lift against the
    /// ceiling. Source: `turbo16` in Boom's `EV_BuildStairs`.
    /// See the [example](Self).
    #[must_use]
    pub fn fast_stairs_crush(self) -> bool {
        self.level.standard() != CompatibilityStandard::Vanilla
    }

    /// Whether a monster from a boss cube, and no other, kills what stands
    /// where it lands, on every map. Classic engines and Boom allow it to all
    /// monsters, but on MAP30 alone. Source: `comp_telefrag`.
    /// See the [example](Self).
    #[must_use]
    pub fn only_cube_monsters_telefrag(self) -> bool {
        !self.turns_on(CompatOption::Telefrag)
    }

    /// Whether a dead player, or a voodoo doll of one, leaves the level when
    /// carried over an exit line. MBF stops that, and MBF21 allows it again.
    /// Source: `comp_zombie`. See the [example](Self).
    #[must_use]
    pub fn dead_players_exit(self) -> bool {
        self.turns_on(CompatOption::Zombie)
    }

    /// Whether a monster whose target dies or is out of sight goes back to the
    /// enemy it had before, rather than to sleep. Source:
    /// `monsters_remember`. See the [example](Self).
    #[must_use]
    pub fn monsters_remember_enemies(self) -> bool {
        self.turns_on(CompatOption::MonstersRemember)
    }

    /// Whether monsters turn on other monsters that hurt them. Friends and
    /// enemies fight in any case. Source: `monster_infighting`.
    /// See the [example](Self).
    #[must_use]
    pub fn monsters_infight(self) -> bool {
        self.turns_on(CompatOption::MonsterInfighting)
    }

    /// Whether a monster looks for someone else from time to time while it does
    /// not see its target, and stays after a player it has found for a
    /// while. Source: `comp_pursuit`. See the [example](Self).
    #[must_use]
    pub fn monsters_rethink_targets(self) -> bool {
        !self.turns_on(CompatOption::Pursuit)
    }

    /// Whether monsters turn back from ceilings that move, such as crushers.
    /// Source: `monster_avoid_hazards`. See the [example](Self).
    #[must_use]
    pub fn monsters_avoid_moving_ceilings(self) -> bool {
        self.turns_on(CompatOption::MonsterAvoidHazards)
    }

    /// Whether monsters mostly stay on a lift that their target is on, too.
    /// Source: `comp_staylift`. See the [example](Self).
    #[must_use]
    pub fn monsters_stay_on_lifts(self) -> bool {
        !self.turns_on(CompatOption::StayLift)
    }

    /// Whether monsters turn on those that hurt a friend of theirs badly.
    /// Source: `help_friends`. See the [example](Self).
    #[must_use]
    pub fn monsters_help_friends(self) -> bool {
        self.turns_on(CompatOption::HelpFriends)
    }

    /// Whether a monster that shoots backs away from an enemy near it that only
    /// fights with its hands. Source: `monster_backing`.
    /// See the [example](Self).
    #[must_use]
    pub fn monsters_back_away(self) -> bool {
        self.turns_on(CompatOption::MonsterBacking)
    }

    /// Whether ice and mud work on walking monsters. Boom itself has them work
    /// on players alone. Source: `monster_friction`.
    /// See the [example](Self).
    #[must_use]
    pub fn friction_works_on_monsters(self) -> bool {
        self.turns_on(CompatOption::MonsterFriction)
    }

    /// Whether what a patch's `Spawn` places fights on the side of the thing
    /// that places it, rather than on that of its class. Source:
    /// `comp_friendlyspawn`. See the [example](Self).
    #[must_use]
    pub fn spawned_things_take_sides(self) -> bool {
        self.turns_on(CompatOption::FriendlySpawn)
    }

    /// Whether monsters that came into the level in play respawn, too, where
    /// they died. Source: `comp_respawn`. See the [example](Self).
    #[must_use]
    pub fn spawned_monsters_respawn(self) -> bool {
        !self.turns_on(CompatOption::Respawn)
    }

    /// Whether a charging lost soul bounces off ceilings as it does off floors.
    /// Source: `comp_soul`. See the [example](Self).
    #[must_use]
    pub fn lost_souls_bounce_off_ceilings(self) -> bool {
        !self.turns_on(CompatOption::Soul)
    }

    /// Whether voodoo dolls move as fast as any conveyor below them, however
    /// slow. Source: `comp_voodooscroller`. See the [example](Self).
    #[must_use]
    pub fn slow_conveyors_carry_dolls(self) -> bool {
        !self.turns_on(CompatOption::VoodooScroller)
    }

    /// Whether corpses, barrels and items that hang over a ledge tip over it.
    /// Source: `comp_falloff`. See the [example](Self).
    #[must_use]
    pub fn objects_tip_over_ledges(self) -> bool {
        !self.turns_on(CompatOption::Falloff)
    }

    /// Whether the flags of the weapons decide which of them new ammunition
    /// brings into the player's hand. Source: MBF21's changes to
    /// `P_GiveAmmo`. See the [example](Self).
    #[must_use]
    pub fn ammo_changes_weapons_by_flags(self) -> bool {
        self.level.standard().includes(CompatibilityStandard::Mbf21)
    }

    /// How near a friend comes to the one it follows, in map units. Source:
    /// `friend_distance`. See the [example](Self).
    #[must_use]
    pub fn friend_distance(self) -> u16 {
        const USUAL: u16 = 128;
        let own_rules =
            self.level.standard().includes(CompatibilityStandard::Mbf);
        self.options.friend_distance.filter(|_| own_rules).unwrap_or(USUAL)
    }

    /// Whether a line flag passes the player's use on to the lines behind it.
    /// See the [example](Self).
    #[must_use]
    pub fn has_pass_use_flag(self) -> bool {
        self.has_generalized_specials()
    }

    /// The `flags` of a map's line without those that this level does not have.
    /// Tools of the original's time left the bits beyond its own flags set, and
    /// often flag 2048 with them, which says to ignore them. Source:
    /// `comp_reservedlineflag` and MBF21's line flags. See the
    /// [example](Self).
    #[must_use]
    pub fn line_flags(self, flags: u32) -> u32 {
        const DOOMS: u32 = 0x1FF;
        const RESERVED: u32 = 0x800;
        const MBF21S: u32 = 0x3000;
        if flags & RESERVED != 0
            && self.turns_on(CompatOption::ReservedLineFlag)
        {
            return flags & DOOMS;
        }
        if self.has_mbf21_specials() { flags } else { flags & !MBF21S }
    }

    /// Whether the line and sector types and the line flags that MBF21 added
    /// exist. A WAD that names no level has them too, as many use them without
    /// saying so. See the [example](Self).
    #[must_use]
    pub fn has_mbf21_specials(self) -> bool {
        self.options.open_level
            || self.level.standard().includes(CompatibilityStandard::Mbf21)
    }

    /// Whether Boom generalized line and sector specials exist.
    /// See the [example](Self).
    #[must_use]
    pub fn has_generalized_specials(self) -> bool {
        matches!(
            self.level,
            CompatLevel::Boom | CompatLevel::Mbf | CompatLevel::Mbf21
        )
    }
}

/// The line specials Boom decodes as bit fields, its generalized linedefs.
pub const GENERALIZED_LINE_SPECIALS: std::ops::Range<i32> = 0x2F80..0x8000;

/// Whether `raw` is a line special that does nothing in Doom 1.9 and
/// something from Boom or MBF on.
///
/// These are Boom's extended specials 78, 85 and 142 to 269, MBF's sky
/// transfers 271 and 272, and [`GENERALIZED_LINE_SPECIALS`].
///
/// ```
/// use redlink_definitions::{is_boom_line_special, is_boom_sector_special};
///
/// assert!(is_boom_line_special(242)); // Deep water.
/// assert!(!is_boom_line_special(141)); // Doom's own silent crusher.
/// assert!(is_boom_sector_special(128)); // Secret.
/// assert!(!is_boom_sector_special(9)); // Doom's own secret.
/// ```
#[must_use]
pub fn is_boom_line_special(raw: i32) -> bool {
    matches!(raw, 78 | 85 | 142..=269 | 271 | 272)
        || GENERALIZED_LINE_SPECIALS.contains(&raw)
}

/// Whether `raw` is a sector special only Boom's generalized sectors use: 32 to
/// 1023, where bits 5 to 9 add to a classic light effect.
/// See the [example](is_boom_line_special).
#[must_use]
pub const fn is_boom_sector_special(raw: i32) -> bool {
    matches!(raw, 32..=1023)
}

/// The name of the level, for the log.
impl fmt::Display for CompatibilityProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.level)
    }
}

impl Default for CompatibilityProfile {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests;
