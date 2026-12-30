use redlink_definitions::actors::{
    ActionFunction, ActorClass, ActorFlags, AmmoType, Mbf21Flag, WeaponFlags,
    WeaponType,
};
use redlink_definitions::{
    ActorDefinition, ActorSounds, Cheat, FirstStates, GameDefinitions,
    GameMessage, GameMission, MiscDefinition, SoundEffect, SoundId, SpriteId,
    StateId, ThingGroups, WeaponDefinition, WeaponFirstStates,
};

use super::{BlockKind, Patch, Problem, ProblemKind, Property};

mod id24;

fn problems(patch: &Patch) -> Vec<String> {
    patch.problems.iter().map(ToString::to_string).collect()
}

fn kinds(patch: &Patch) -> Vec<(usize, BlockKind)> {
    patch.blocks.iter().map(|it| (it.line, it.kind.clone())).collect()
}

fn text(old: &str, new: &str) -> BlockKind {
    BlockKind::Text { old: old.into(), new: new.into() }
}

#[test]
fn every_kind_of_block_is_read_with_its_line() {
    let patch = Patch::read(
        b"Patch File for DeHackEd v3.0\n\
          # A comment\n\
          Doom version = 19\n\
          Patch format = 6\n\
          Thing 2 (Trooper)\n\
          Frame 185\n\
          Pointer 7 (Frame 52)\n\
          weapon 3 (Chaingun)\n\
          Ammo 0 (Bullets)\n\
          Misc 0\n\
          Sound 9\n\
          Sprite 4\n\
          Cheat 0\n\
          Text 4 4\n\
          TROOIMPS\n\
          Thing 3\n",
    );
    let expected = [
        (5, BlockKind::Thing(2)),
        (6, BlockKind::Frame(185)),
        (7, BlockKind::Pointer { frame: 52 }),
        (8, BlockKind::Weapon(3)),
        (9, BlockKind::Ammo(0)),
        (10, BlockKind::Misc),
        (11, BlockKind::Sound(9)),
        (12, BlockKind::Sprite(4)),
        (13, BlockKind::Cheat),
        (14, text("TROO", "IMPS")),
        (16, BlockKind::Thing(3)),
    ];
    assert_eq!(kinds(&patch), expected);
    assert_eq!(problems(&patch), [""; 0]);
}

#[test]
fn blank_lines_and_comments_do_not_end_a_block() {
    let patch = Patch::read(
        b"Frame 1\r\nSprite number = 5\r\n\r\n# Next\r\n  Next frame=6 = x\r\n",
    );
    let property = |line, name: &str, value: &str| Property {
        line,
        name: name.into(),
        value: value.into(),
    };
    let expected =
        [property(2, "Sprite number", "5"), property(5, "Next frame", "6 = x")];
    assert_eq!(patch.blocks[0].properties, expected);
    assert_eq!(problems(&patch), [""; 0]);
}

#[test]
fn texts_are_cut_by_length_and_may_hold_anything() {
    // The line ends within the texts count as one byte, whatever the file has.
    let patch = Patch::read(
        b"Text 5 14\r\na\r\nb\r\n#\r\nThing 1\r\n = \r\n\r\nText 0 2\r\nxy\r\nFrame 3",
    );
    let expected = [
        (1, text("a\nb\n#", "\nThing 1\n = \n\n")),
        (8, text("", "xy")),
        (10, BlockKind::Frame(3)),
    ];
    assert_eq!(kinds(&patch), expected);
}

#[test]
fn text_with_wrong_lengths_is_reported_and_the_rest_read() {
    let patch = Patch::read(b"Text 4 3\nTROOIMPS\nText 90 90\nabc\nThing 1\n");
    assert_eq!(
        kinds(&patch),
        [(1, text("TROO", "IMP")), (5, BlockKind::Thing(1))]
    );
    let expected = [
        "line 2: unknown text `S`",
        "line 3: the text is 168 bytes shorter than its heading says",
    ];
    assert_eq!(problems(&patch), expected);
}

#[test]
fn damaged_lines_are_reported_with_their_number() {
    let patch = Patch::read(
        b"Patch format = 5\n\
          Speed = 3\n\
          Thing two\n\
          Pointer 7\n\
          Codep Frame = 5\n\
          Text 4\n\
          Thing 1\n\
          Hit points\n",
    );
    let expected = [
        "line 1: patch format 5 is not supported; reading it as format 6",
        "line 2: `Speed = 3` belongs to no block",
        "line 3: unknown text `Thing two`",
        "line 4: the pointer names no frame, as in `Pointer 1 (Frame 2)`",
        "line 6: unknown text `Text 4`",
        "line 8: unknown text `Hit points`",
    ];
    assert_eq!(problems(&patch), expected);
    assert_eq!(kinds(&patch), [(7, BlockKind::Thing(1))]);
}

#[test]
fn unknown_sections_are_left_out_as_a_whole() {
    let patch = Patch::read(
        b"\n\
          [HELPER]\n\
          type = 5\n\
          Frame 6 (Look)\n\
          Duration = 3\n",
    );
    assert_eq!(problems(&patch), ["line 2: `[HELPER]` is not supported yet"]);
    assert_eq!(kinds(&patch), [(4, BlockKind::Frame(6))]);
}

#[test]
fn numbers_read_as_the_original_reads_them() {
    let numbers = [
        ("30", Some(30)),
        (" -1", Some(-1)),
        ("+5", Some(5)),
        ("0", Some(0)),
        ("017", Some(15)),
        ("08", Some(8)),
        ("0XfF", Some(255)),
        ("12abc", Some(12)),
        ("4294967295", Some(-1)),
        ("4294967296", None),
        ("99999999999999999999", None),
        ("", None),
        ("-", None),
        ("0x", None),
    ];
    for (value, expected) in numbers {
        let property =
            Property { line: 1, name: String::new(), value: value.into() };
        assert_eq!(property.number(), expected, "{value}");
    }
}

proptest::proptest! {
    #[test]
    fn any_bytes_read_without_panic(
        start in "(Text [0-9]{1,20} [0-9]{1,20}|Pointer 1 \\(|Thing 1|\\[)?",
        bytes: Vec<u8>,
    ) {
        let patch = Patch::read(&[start.as_bytes(), b"\n", &bytes].concat());
        let last = bytes.iter().filter(|&&it| it == b'\n').count() + 2;
        let lines = patch.blocks.iter().map(|it| it.line);
        for line in lines.chain(patch.problems.iter().map(|it| it.line)) {
            proptest::prop_assert!((1..=last).contains(&line));
        }
    }
}

fn applied(text: &[u8]) -> (GameDefinitions, Vec<String>) {
    let mut game = GameDefinitions::builtin().clone();
    let problems = Patch::read(text).apply(&mut game);
    (game, problems.iter().map(ToString::to_string).collect())
}

#[test]
fn things_take_every_classic_property() {
    let (game, problems) = applied(
        b"Thing 12 (Imp)\n\
          ID # = 7000\n\
          Initial frame = 1\n\
          Hit points = 2\n\
          First moving frame = 3\n\
          Alert sound = 4\n\
          Reaction time = 5\n\
          Attack sound = 6\n\
          Injury frame = 7\n\
          Pain chance = 8\n\
          Pain sound = 9\n\
          Close attack frame = 10\n\
          Far attack frame = 11\n\
          Death frame = 12\n\
          Exploding frame = 13\n\
          Death sound = 14\n\
          Speed = 15\n\
          Width = 1048576\n\
          Height = 98304\n\
          Mass = 18\n\
          Missile damage = 19\n\
          Action sound = 20\n\
          Bits = 4194310\n\
          Respawn frame = 22\n",
    );
    assert_eq!(problems, [""; 0]);
    let old = *GameDefinitions::builtin().thing(12).unwrap();
    let expected = ActorDefinition {
        editor_number: Some(7000),
        health: 2,
        reaction_time: 5,
        pain_chance: 8,
        speed: 15,
        radius: 16.0,
        height: 1.5,
        mass: 18,
        damage: 19,
        states: FirstStates {
            spawn: StateId(1),
            see: StateId(3),
            pain: StateId(7),
            melee: StateId(10),
            missile: StateId(11),
            death: StateId(12),
            xdeath: StateId(13),
            raise: StateId(22),
        },
        sounds: ActorSounds {
            see: SoundId(4),
            attack: SoundId(6),
            pain: SoundId(9),
            death: SoundId(14),
            active: SoundId(20),
            ..ActorSounds::default()
        },
        ..old
    };
    // Its flags are the original imp's: solid, shootable and counted.
    assert_eq!(game.map_thing(7000), Some(&expected));
    assert!(game.map_thing(3001).is_none());
}

#[test]
fn flags_may_be_named() {
    let (game, problems) = applied(
        b"Thing 116\n\
          Bits = SOLID+shootable | COUNTKILL,FLOAT NOGRAVITY\n\
          Thing 2\n\
          Bits = PCROSS+SOLID+IMPACT\n",
    );
    assert_eq!(problems, ["line 4: there is no flag PCROSS, IMPACT"]);
    let flags = |number| game.thing(number).unwrap().flags;
    let expected = ActorFlags {
        solid: true,
        shootable: true,
        count_kill: true,
        float: true,
        no_gravity: true,
        ..ActorFlags::default()
    };
    assert_eq!(flags(116), expected);
    let solid = ActorFlags { solid: true, ..ActorFlags::default() };
    assert_eq!(flags(2), solid);
}

#[test]
fn things_have_the_properties_mbf21_gave_them() {
    let (game, problems) = applied(
        b"Thing 12\n\
          Infighting group = 1\n\
          Projectile group = -1\n\
          Splash group = 0\n\
          MBF21 Bits = LOGRAV+dmgignored+LOUD\n\
          Rip sound = 9\n\
          Fast speed = 20\n\
          Melee range = 6553600\n\
          Thing 13\n\
          Infighting group = -1\n\
          MBF21 Bits = 131072\n\
          Fast speed = -1\n",
    );
    assert_eq!(
        problems,
        [
            "line 5: there is no flag LOUD",
            "line 10: there is no infighting group -1",
        ]
    );
    let imp = game.thing(12).unwrap();
    let groups = ThingGroups {
        infighting: Some(1),
        projectile: Some(-1),
        splash: Some(0),
    };
    assert_eq!(imp.groups, groups);
    assert_eq!(imp.flags.mbf21.bits(), 0x5);
    assert!(imp.flags.solid);
    assert_eq!((imp.sounds.rip, imp.fast_speed), (SoundId(9), Some(20)));
    assert_eq!(imp.melee_range, 100.0);
    let demon = game.thing(13).unwrap();
    assert_eq!(demon.groups, ThingGroups::default());
    assert!(demon.flags.mbf21.has(Mbf21Flag::Rip));
    assert_eq!(demon.fast_speed, None);
}

#[test]
fn a_state_can_be_fast_on_nightmare() {
    let (game, problems) = applied(
        b"Frame 442\n\
          MBF21 Bits = SKILL5FAST\n\
          Frame 477\n\
          MBF21 Bits = 0\n",
    );
    assert_eq!(problems, [""; 0]);
    let fast = |state| game.state(StateId(state)).unwrap().fast;
    assert!(fast(442) && !fast(477));
}

#[test]
fn states_have_arguments_for_their_action_functions() {
    let (game, problems) = applied(
        b"Frame 442\n\
          Args1 = 40\n\
          Args2 = 0\n\
          Args3 = 7\n\
          Args9 = 1\n\
          Frame 443\n\
          Args1 = 1\n\
          [CODEPTR]\n\
          Frame 442 = RadiusDamage\n",
    );
    assert_eq!(
        problems,
        [
            "line 5: `Args9` is not supported yet",
            "line 4: the action function of this frame takes no `Args3`",
            "line 7: the action function of this frame takes no `Args1`",
        ]
    );
    let state = game.state(StateId(442)).unwrap();
    assert_eq!(state.action, Some(ActionFunction::RadiusDamage));
    let arguments = [0, 1, 3].map(|it| state.arguments.get(it));
    assert_eq!(arguments, [Some(40), Some(0), None]);
}

#[test]
fn states_change_for_every_actor_that_shares_them() {
    // The demon and the spectre share state 477.
    let (game, problems) = applied(
        b"Frame 477\n\
          Sprite number = 28\n\
          Sprite subnumber = 32770\n\
          Duration = -1\n\
          Next frame = 0\n\
          Unknown 1 = -4\n\
          Unknown 2 = 40\n",
    );
    assert_eq!(problems, [""; 0]);
    for class in [ActorClass::Demon, ActorClass::Spectre] {
        let state = game.state(game.first_states(class).see).unwrap();
        assert_eq!((state.sprite, state.frame), (SpriteId(28), 2));
        assert_eq!((state.bright, state.tics), (true, -1));
        assert_eq!((state.next, state.misc), (StateId::NULL, [-4, 40]));
    }
}

#[test]
fn pointers_copy_the_action_a_state_had_before_any_patch() {
    let (game, problems) = applied(
        b"Pointer 1 (Frame 442)\n\
          Codep Frame = 477\n\
          Pointer 2 (Frame 477)\n\
          Codep Frame = 442\n\
          Pointer 3 (Frame 174)\n\
          Codep Frame = 0\n",
    );
    assert_eq!(problems, [""; 0]);
    let action = |state| game.state(StateId(state)).unwrap().action;
    assert_eq!(action(442), Some(ActionFunction::Chase));
    assert_eq!(action(477), Some(ActionFunction::Look));
    assert_eq!(action(174), None);
}

#[test]
fn weapons_and_ammunition_take_every_classic_property() {
    let (game, problems) = applied(
        b"Weapon 2 (Shotgun)\n\
          Ammo type = 3\n\
          Deselect frame = 11\n\
          Select frame = 12\n\
          Bobbing frame = 13\n\
          Shooting frame = 14\n\
          Firing frame = 15\n\
          Weapon 1 (Pistol)\n\
          Ammo type = 5\n\
          Ammo 2 (Cells)\n\
          Max ammo = 99999\n\
          Per ammo = -1\n",
    );
    assert_eq!(problems, [""; 0]);
    let old = GameDefinitions::builtin().weapon(WeaponType::Shotgun);
    let expected = WeaponDefinition {
        ammo_type: Some(AmmoType::Rockets),
        states: WeaponFirstStates {
            // DeHackEd's names of these two are the wrong way around.
            select: StateId(11),
            deselect: StateId(12),
            ready: StateId(13),
            fire: StateId(14),
            flash: StateId(15),
        },
        ..old
    };
    assert_eq!(game.weapon(WeaponType::Shotgun), expected);
    assert_eq!(game.weapon(WeaponType::Pistol).ammo_type, None);
    let cells = game.ammo(AmmoType::Cells);
    assert_eq!((cells.max, cells.per_clip), (u16::MAX, 0));
}

#[test]
fn misc_takes_every_classic_property() {
    let (game, problems) = applied(
        b"Misc 0\n\
          Initial Health = 1\n\
          Initial Bullets = 2\n\
          Max Health = 3\n\
          Max Armor = 4\n\
          Green Armor Class = 5\n\
          Blue Armor Class = 999\n\
          Max Soulsphere = 7\n\
          Soulsphere Health = 8\n\
          Megasphere Health = 9\n\
          God Mode Health = 10\n\
          IDFA Armor = 11\n\
          IDFA Armor Class = 12\n\
          IDKFA Armor = 13\n\
          IDKFA Armor Class = 14\n\
          BFG Cells/Shot = 15\n\
          Monsters Infight = 221\n",
    );
    assert_eq!(problems, [""; 0]);
    let expected = MiscDefinition {
        initial_health: 1,
        max_health: 3,
        max_armor: 4,
        green_armor_class: 5,
        blue_armor_class: 255,
        max_soulsphere: 7,
        soulsphere_health: 8,
        megasphere_health: 9,
        god_mode_health: 10,
        idfa_armor: 11,
        idfa_armor_class: 12,
        idkfa_armor: 13,
        idkfa_armor_class: 14,
        monsters_infight: true,
    };
    assert_eq!(game.misc(), expected);
    assert_eq!(game.ammo(AmmoType::Bullets).initial, 2);
    assert_eq!(game.weapon(WeaponType::Bfg9000).ammo_use, 15);
}

#[test]
fn weapons_have_the_properties_mbf21_gave_them() {
    let (game, problems) = applied(
        b"Weapon 1\n\
          MBF21 Bits = SILENT+NOAUTOFIRE\n\
          Ammo per shot = 3\n\
          Weapon 3\n\
          Ammo per shot = -1\n\
          Weapon 6\n\
          Ammo per shot = 5\n\
          Misc 0\n\
          BFG Cells/Shot = 15\n",
    );
    assert_eq!(problems, ["line 5: there is no ammo per shot -1"]);
    let pistol = game.weapon(WeaponType::Pistol);
    assert_eq!(pistol.flags, WeaponFlags::from_bits(6));
    assert_eq!((pistol.ammo_use, pistol.ammo_per_shot), (1, Some(3)));
    assert_eq!(game.weapon(WeaponType::Chaingun).ammo_per_shot, None);
    assert_eq!(game.weapon(WeaponType::Bfg9000).ammo_needed(), 15);
}

#[test]
fn text_blocks_replace_every_string_with_the_old_text() {
    let (game, problems) = applied(
        b"Text 21 5\n\
          Picked up a stimpack.Ouch!\n\
          Text 7 5\n\
          RROCK07FLAT1\n\
          Text 3 3\n\
          a\n\
          bxyz\n",
    );
    assert_eq!(problems, ["line 5: there is no text `a\\nb` in the original"]);
    assert_eq!(game.common_string("GOTSTIM"), Some("Ouch!"));
    let flat = |mission| game.string(mission, "BGFLAT20");
    assert_eq!(flat(GameMission::DoomII), Some("FLAT1"));
    assert_eq!(flat(GameMission::Plutonia), Some("FLAT1"));
}

#[test]
fn text_blocks_rename_what_the_original_calls_so() {
    let (game, problems) = applied(
        b"Text 4 4\nTROOPOSS\n\
          Text 4 4\nPOSSFROG\n\
          Text 6 3\npistolbow\n\
          Text 6 5\nrunninwalks\n\
          Text 4 9\nSPOSLONGNAMES\n\
          Sound 1\nValue = 5\n",
    );
    assert_eq!(problems, ["line 9: there is no text `SPOS` in the original"]);
    // Patches name the original's texts, not those changed before.
    let imp = game.map_thing(3001).unwrap().states.spawn;
    let zombie = game.map_thing(3004).unwrap().states.spawn;
    let sprite = |id| game.sprite(game.state(id).unwrap().sprite);
    assert_eq!((sprite(imp), sprite(zombie)), (Some("POSS"), Some("FROG")));
    assert_eq!(game.effect_lump(SoundEffect::Pistol), "DSBOW");
    let first = "D_RUNNIN".parse().unwrap();
    assert_eq!(game.music_lump(first).as_str(), "D_WALKS");
}

#[test]
fn cheat_blocks_change_the_codes() {
    let (game, problems) = applied(
        b"Cheat 0\n\
          God mode = MIGHTY\xff\n\
          No Clipping 1 = ghost\n\
          Free pizza = pizza\n",
    );
    assert_eq!(problems, ["line 4: `Free pizza` is not supported yet"]);
    assert_eq!(game.cheat_code(Cheat::GodMode), "mighty");
    assert_eq!(game.cheat_code(Cheat::NoClipping), "ghost");
    assert_eq!(game.cheat_code(Cheat::NoClippingDoomII), "idclip");
}

#[test]
fn states_take_action_functions_by_name() {
    let (game, problems) = applied(
        b"[CODEPTR]\n\
          Frame 1 = FirePistol with a remark\n\
          # A comment\n\
          \n\
          FRAME 2 = look\n\
          Frame 10 = NULL\n\
          Frame 3 = BetaSkullAttack\n\
          Frame -5 = Look\n\
          Thing = Look\n",
    );
    let expected = [
        "line 7: `BetaSkullAttack` is not supported yet",
        "line 8: there is no frame -5",
        "line 9: unknown text `Thing`",
    ];
    assert_eq!(problems, expected);
    let action = |id| game.state(StateId(id)).unwrap().action;
    assert_eq!(action(1), Some(ActionFunction::FirePistol));
    assert_eq!(action(2), Some(ActionFunction::Look));
    assert_eq!(action(10), None);
    let original = GameDefinitions::builtin().state(StateId(3)).unwrap();
    assert_eq!(action(3), original.action);
}

#[test]
fn strings_change_by_name_and_may_take_several_lines() {
    let (game, problems) = applied(
        b"[STRINGS]\n\
          hustr_1 = One = first\n\
          E1TEXT = Up\\nand \\\n\
          \x20   down\\\n\
          # and away\n\
          GOTPIZZA = Pizza\n\
          GOTARMOR = A coat.\n\
          PD_BLUEC = No card.\n\
          OB_IMP = burnt\n\
          Thing 12\n\
          Hit points = 5\n",
    );
    assert_eq!(problems, ["line 1: there are no strings GOTPIZZA, OB_IMP"]);
    let string = |mission: GameMission, name| game.string(mission, name);
    assert_eq!(string(GameMission::DoomII, "HUSTR_1"), Some("One = first"));
    let text = string(GameMission::Doom, "E1TEXT");
    assert_eq!(text, Some("Up\nand down# and away"));
    assert_eq!(game.common_string("GOTARMOR"), Some("A coat."));
    assert_eq!(GameMessage::NeedBlueCard.text(&game), "No card.");
    assert_eq!(game.map_thing(3001).unwrap().health, 5);
}

#[test]
fn par_times_are_for_maps_of_episodes_or_without() {
    let (game, problems) = applied(
        b"[PARS]\n\
          par 1 2 10\n\
          par 4 1 20 # four\n\
          PAR  7\t30\n\
          par 8\n\
          pare 1 2 3\n",
    );
    let expected = [
        "line 5: `par 8` is no par time, as in `par 1 30` or `par 1 1 30`",
        "line 6: `pare 1 2 3` is no par time, as in `par 1 30` or \
         `par 1 1 30`",
    ];
    assert_eq!(problems, expected);
    let pars = ["E1M2", "E4M1", "MAP07", "MAP08"];
    let pars = pars.map(|map| game.par_seconds(map));
    assert_eq!(pars, [Some(10), Some(20), Some(30), Some(120)]);
}

#[test]
fn sections_rename_by_number_or_by_the_original_name() {
    let (game, problems) = applied(
        b"[SPRITES]\n\
          troo = POSS with a remark\n\
          29 = FROG\n\
          SPOS = LONG1\n\
          247 = NEWS\n\
          [SOUNDS]\n\
          1 = bow\n\
          0 = none\n\
          SHOTGN = boom\n\
          [Music]\n\
          runnin = walks\n\
          shotgn = walks\n",
    );
    let expected = [
        "line 4: `LONG1` cannot be the name of a lump of this kind",
        "line 8: there is no sound 0",
        "line 12: there is no song shotgn",
    ];
    assert_eq!(problems, expected);
    let sprites = [0, 29, 247].map(|id| game.sprite(SpriteId(id)));
    assert_eq!(sprites, [Some("POSS"), Some("FROG"), Some("NEWS")]);
    assert_eq!(game.effect_lump(SoundEffect::Pistol), "DSBOW");
    assert_eq!(game.effect_lump(SoundEffect::Shotgun), "DSBOOM");
    let first = "D_RUNNIN".parse().unwrap();
    assert_eq!(game.music_lump(first).as_str(), "D_WALKS");
}

#[test]
fn patches_can_add_things_states_sprites_and_sounds() {
    let (game, problems) = applied(
        b"Thing 2005 (New)\n\
          ID # = 20005\n\
          Initial frame = 10667\n\
          Alert sound = 720\n\
          Pain sound = 500\n\
          Frame 10667\n\
          Sprite number = 260\n\
          Duration = 5\n\
          Next frame = 10668\n\
          [CODEPTR]\n\
          Frame 10700 = Look\n\
          [SPRITES]\n\
          260 = NEWS\n\
          SP00 = OLDS\n\
          [SOUNDS]\n\
          720 = bark\n",
    );
    assert_eq!(problems, [""; 0]);
    let thing = game.map_thing(20_005).unwrap();
    assert_eq!(thing.class, ActorClass::Thing(2005));
    assert_eq!(game.sound_lump(thing.sounds.see), Some("DSBARK"));
    assert_eq!(game.sound_lump(thing.sounds.pain), Some("DSFRE000"));
    let state = game.state(thing.states.spawn).unwrap();
    assert_eq!(game.sprite(state.sprite), Some("NEWS"));
    assert_eq!(game.sprite(SpriteId(145)), Some("OLDS"));
    // Nothing describes the next one, which stays forever and unseen.
    let last = game.state(state.next).unwrap();
    assert_eq!((last.next, last.tics), (state.next, -1));
    let action = game.state(StateId(10_700)).unwrap().action;
    assert_eq!(action, Some(ActionFunction::Look));
}

#[test]
fn things_can_have_numbers_beyond_16_bits() {
    let (game, problems) = applied(
        b"Thing 70000\n\
          ID # = 20005\n\
          Initial frame = 442\n",
    );
    assert_eq!(problems, [""; 0]);
    let class = game.map_thing(20_005).unwrap().class;
    assert_eq!(class, ActorClass::Thing(70_000));
    assert_eq!(game.actor(class).states.spawn, StateId(442));
}

#[test]
fn patches_cannot_add_rows_under_negative_numbers() {
    let (game, problems) = applied(
        b"Frame -1610612736\n\
          Duration = 1\n\
          Pointer 1 (Frame -1610612736)\n\
          Codep Frame = 1\n\
          [CODEPTR]\n\
          Frame -1610612736 = Look\n\
          [SPRITES]\n\
          -1610612736 = NEWS\n",
    );
    let expected = [
        "line 1: there is no frame -1610612736",
        "line 3: there is no frame -1610612736",
        "line 6: there is no frame -1610612736",
        "line 8: there is no sprite -1610612736",
    ];
    assert_eq!(problems, expected);
    assert_eq!(&game, GameDefinitions::builtin());
}

#[test]
fn what_cannot_be_applied_is_reported_and_changes_nothing() {
    let (game, problems) = applied(
        b"Thing 0\n\
          Hit points = 1\n\
          Thing -7\n\
          Ammo 5\n\
          Thing 2\n\
          Hit points = many\n\
          Death frame = -7\n\
          Pain sound = -5\n\
          Retro Bits = 3\n\
          Frame 174\n\
          Sprite number = -3\n\
          Sprite subnumber = 1000\n\
          Weapon 1\n\
          Ammo type = 4\n\
          Weapon 9\n\
          Ammo 4\n\
          Misc 0\n\
          Monsters Infight = 1\n",
    );
    let expected = [
        "line 1: there is no thing 0",
        "line 3: there is no thing -7",
        "line 4: there is no ammo 5",
        "line 6: `many` is not a number",
        "line 7: there is no death frame -7",
        "line 8: there is no pain sound -5",
        "line 9: `Retro Bits` is not supported yet",
        "line 11: there is no sprite number -3",
        "line 12: there is no sprite subnumber 1000",
        "line 14: there is no ammo type 4",
        "line 15: there is no weapon 9",
        "line 16: there is no ammo 4",
        "line 18: there is no monsters infight 1",
    ];
    assert_eq!(problems, expected);
    assert_eq!(&game, GameDefinitions::builtin());
}
