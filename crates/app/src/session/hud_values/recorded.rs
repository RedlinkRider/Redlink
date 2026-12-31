//! What both HUDs draw, compared with `src/testdata/hud.txt`.

use redlink_definitions::{
    GameDefinitions, MapData, MapFormat, MapLinedef, MapSector, MapSeg,
    MapSidedef, MapSubsector, MapThing, MapVertex,
};
use redlink_engine::{
    CompatibilityProfile, LevelOptions, PlayerBody, RuntimeLevel,
};
use redlink_render::ScreenSprite;

use super::hud_values;
use crate::screen::recording::{Fixture, assert_recorded};
use redlink_ui::{Expression, Face, HudArt};

#[test]
fn both_huds_draw_what_the_record_says() {
    let start = player();
    let mut armed = player();
    armed.give_all_weapons(true);
    armed.apply_damage(93);
    let grin =
        Face::Expression { expression: Expression::EvilGrin, pain_level: 4 };
    let mut record = String::new();
    for (art, fixture) in [
        ("artwork", Fixture::new(names())),
        ("no icons", Fixture::new(names().filter(|name| !is_icon(name)))),
        ("no artwork", Fixture::new([])),
    ] {
        let hud = HudArt::new(&fixture.pictures);
        for width in [320.0, 427.0, 240.0] {
            for (state, player, face) in [
                ("start", &start, Face::God),
                ("armed", &armed, grin),
                ("dead", &armed, Face::Dead),
            ] {
                let mut sprites = Vec::new();
                draw_status_bar(&hud, &mut sprites, width, player, face);
                let title = format!("status bar, {state}, {width}, {art}");
                fixture.write(&mut record, &title, &sprites);
            }
            for (state, player) in [("start", &start), ("armed", &armed)] {
                let mut sprites = Vec::new();
                let top = draw_fullscreen(&hud, &mut sprites, width, player);
                let title =
                    format!("fullscreen, {state}, {width}, {art}, top {top}");
                fixture.write(&mut record, &title, &sprites);
            }
        }
    }
    assert_recorded("hud.txt", include_str!("../../testdata/hud.txt"), &record);
}

fn draw_status_bar(
    hud: &HudArt,
    sprites: &mut Vec<ScreenSprite>,
    width: f32,
    player: &PlayerBody,
    face: Face,
) {
    hud.append_status_bar(sprites, width, &hud_values(player), face);
}

fn draw_fullscreen(
    hud: &HudArt,
    sprites: &mut Vec<ScreenSprite>,
    width: f32,
    player: &PlayerBody,
) -> f32 {
    hud.append_fullscreen(sprites, width, &hud_values(player))
}

fn is_icon(name: &str) -> bool {
    name.ends_with("A0")
}

/// Every picture either HUD may draw.
fn names() -> impl Iterator<Item = String> {
    let digits = ["STTNUM", "STYSNUM", "STGNUM"]
        .into_iter()
        .flat_map(|set| (0..10).map(move |digit| format!("{set}{digit}")));
    [
        "STBAR", "STARMS", "STTPRCNT", "STFGOD0", "STFDEAD0", "STIMA0",
        "ARM1A0", "CLIPA0", "SHELA0", "CELLA0", "ROCKA0",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain(digits)
    .chain((0..6).map(|index| format!("STKEYS{index}")))
    .chain((0..5).map(|level| format!("STFEVL{level}")))
}

fn player() -> PlayerBody {
    PlayerBody::spawn(&level()).unwrap()
}

pub(in crate::session) fn level() -> RuntimeLevel {
    RuntimeLevel::start(
        &room(),
        CompatibilityProfile::DEFAULT,
        GameDefinitions::builtin(),
        &|_| None,
        &[],
        LevelOptions::default(),
        None,
    )
    .unwrap()
}

fn room() -> MapData {
    let corner = |x, y| MapVertex { x, y };
    MapData {
        name: "MAP01".into(),
        format: MapFormat::Doom,
        strife: false,
        vertices: vec![
            corner(-128.0, 128.0),
            corner(128.0, 128.0),
            corner(128.0, -128.0),
            corner(-128.0, -128.0),
        ],
        linedefs: (0..4)
            .map(|index| MapLinedef {
                start: index,
                end: (index + 1) % 4,
                front: Some(index),
                back: None,
                flags: 0,
                special: 0,
                tag: 0,
            })
            .collect(),
        sidedefs: (0..4)
            .map(|_| MapSidedef {
                sector: 0,
                x_offset: 0,
                y_offset: 0,
                upper: None,
                lower: None,
                middle: None,
            })
            .collect(),
        sectors: vec![MapSector {
            floor_height: 0,
            ceiling_height: 128,
            floor_flat: None,
            ceiling_flat: None,
            light_level: 160,
            special: 0,
            tag: 0,
        }],
        segs: (0..4)
            .map(|index| MapSeg {
                start: index,
                end: (index + 1) % 4,
                linedef: Some(index),
                direction: 0,
            })
            .collect(),
        subsectors: vec![MapSubsector { first_seg: 0, seg_count: 4 }],
        nodes: Vec::new(),
        things: vec![MapThing {
            x: 0.0,
            y: 0.0,
            height: 0.0,
            angle: 0,
            type_id: 1,
            flags: 7,
        }],
        reject: Vec::new(),
        blockmap_origin: None,
    }
}
