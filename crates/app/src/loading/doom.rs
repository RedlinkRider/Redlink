//! Doom and Doom II lump adapter plus the classic loading-screen layout.
//! Each game mission draws only lumps its own game uses.

use redlink_definitions::GameMission;
use redlink_resources::{
    IndexedImage, LumpName, Namespace, Palette, ResourceStore,
};
use tracing::warn;

use super::{
    AnimationPhase, LoadingAnimation, LoadingBackground, LoadingComposition,
    LoadingElement, LoadingGlyph, LoadingImage, LoadingPosition, LoadingText,
};
use crate::ui::ScreenColumn;

/// The items stack down from here, each a gap apart, and never overlap.
const TOP: f32 = 12.0;
const GAP: f32 = if cfg!(target_arch = "wasm32") { 6.0 } else { 3.0 };
/// The skulls' distance from the screen's sides.
const SKULL_INSET: f32 = 4.0;
const FLYER_INSET: f32 = 32.0;
/// Where the stack ends, and the flyer stands.
const BOTTOM: f32 = 196.0;
const FLYER_FLIGHT_SECONDS: f32 = 2.5;
const SKULL_FRAME_SECONDS: f32 = 8.0 / 35.0;
/// Half a second, as the status bar face holds a glance.
/// Source: `ST_STRAIGHTFACECOUNT`.
const FACE_FRAME_SECONDS: f32 = 17.0 / 35.0;
/// The face glancing around, then grinning.
const FACE_LUMPS: [&str; 10] = [
    "STFST01", "STFST00", "STFST01", "STFST02", "STFST01", "STFTL00",
    "STFST01", "STFTR00", "STFST01", "STFEVL0",
];

/// The loading art a game draws, from its own lumps only.
struct MissionArt {
    /// The view border flat. Source: `R_FillBackScreen`.
    flat: &'static str,
    /// What flies across the bottom, at its state's tics per frame.
    flyer: &'static [&'static str],
    flyer_tics: u8,
    /// What it turns into at the end of its flight.
    burst: &'static [&'static str],
    burst_tics: u8,
}

/// An imp fireball flying across and bursting.
const DOOM_ART: MissionArt = MissionArt {
    flat: "FLOOR7_2",
    flyer: &["BAL1A0", "BAL1B0"],
    flyer_tics: 4,
    burst: &["BAL1C0", "BAL1D0", "BAL1E0"],
    burst_tics: 6,
};

/// A boss spawn cube flying across and landing in its spawn fire.
const COMMERCIAL_ART: MissionArt = MissionArt {
    flat: "GRNROCK",
    flyer: &["BOSFA0", "BOSFB0", "BOSFC0", "BOSFD0"],
    flyer_tics: 3,
    burst: &[
        "FIREA0", "FIREB0", "FIREC0", "FIRED0", "FIREE0", "FIREF0", "FIREG0",
        "FIREH0",
    ],
    burst_tics: 4,
};

const fn mission_art(mission: GameMission) -> &'static MissionArt {
    match mission {
        GameMission::Doom => &DOOM_ART,
        GameMission::DoomII | GameMission::Tnt | GameMission::Plutonia => {
            &COMMERCIAL_ART
        }
    }
}

/// The loading screen of `mission`, naming `map` when one is loading.
pub(crate) fn load(
    resources: &ResourceStore,
    mission: GameMission,
    map: Option<LumpName>,
) -> Option<LoadingComposition> {
    let map_label = map.map(|map| map_label(resources, map.as_str()));
    let assets = DoomAssets::load(
        resources,
        mission_art(mission),
        map_label.as_deref(),
    )?;
    Some(DoomLayout::compose(assets, map_label))
}

struct DoomAssets {
    palette: Vec<u8>,
    background: LoadingBackground,
    logo: Option<LoadingImage>,
    skulls: [Option<LoadingImage>; 2],
    face_frames: Vec<LoadingImage>,
    flyer_frames: Vec<LoadingImage>,
    burst_frames: Vec<LoadingImage>,
    art: &'static MissionArt,
    map_font: Vec<LoadingGlyph>,
}

impl DoomAssets {
    fn load(
        resources: &ResourceStore,
        art: &'static MissionArt,
        map_label: Option<&str>,
    ) -> Option<Self> {
        let palette_name = LumpName::parse("PLAYPAL").ok()?;
        let palette_id = resources.find(Namespace::Global, palette_name)?;
        let palette_set = match resources.decode_palette_set(palette_id) {
            Ok(palettes) => palettes,
            Err(error) => {
                warn!(%error, "PLAYPAL could not be decoded for loading art");
                return None;
            }
        };
        let Some(palette) = palette_set.palettes().first() else {
            warn!("PLAYPAL contains no palettes for loading art");
            return None;
        };
        let background = find_flat(resources, art.flat)
            .map(|flat| LoadingBackground::Tiled(loading_image(&flat)))
            .unwrap_or(LoadingBackground::Solid(0));
        let face_frames = FACE_LUMPS
            .iter()
            .filter_map(|name| find_picture(resources, name, palette))
            .collect();
        Some(Self {
            palette: rgba_palette(palette),
            background,
            logo: find_picture(resources, "M_DOOM", palette),
            skulls: [
                find_picture(resources, "M_SKULL1", palette),
                find_picture(resources, "M_SKULL2", palette),
            ],
            face_frames,
            flyer_frames: find_sprites(resources, art.flyer, palette),
            burst_frames: find_sprites(resources, art.burst, palette),
            art,
            map_font: find_map_glyphs(
                resources,
                palette,
                map_label.unwrap_or_default(),
            ),
        })
    }
}

struct DoomLayout;

impl DoomLayout {
    /// Stacks the logo, the map name, and the face between the skulls from
    /// the top, then the flyer's lane at the bottom if room is left. When the
    /// face's row does not fit below, the face moves beside the logo.
    fn compose(
        assets: DoomAssets,
        map_label: Option<String>,
    ) -> LoadingComposition {
        let mut column = ScreenColumn::new(TOP, BOTTOM, GAP);
        let mut elements = Vec::new();
        let logo = assets.logo.and_then(|image| {
            let width = image.width as f32;
            let height = image.height as f32;
            column.place(height).map(|y| (image, [width, height], y))
        });
        let row = row_height(&assets.face_frames, &assets.skulls);
        let mut row_on_logo = None;
        if let Some((image, [_, height], y)) = logo {
            let below: Vec<f32> = map_label
                .as_ref()
                .map(|_| line_height(&assets.map_font))
                .into_iter()
                .chain(row)
                .collect();
            if row.is_some() && !column.fits(&below) {
                row_on_logo = Some((y, height));
            }
            elements.push(LoadingElement::Picture {
                image,
                position: LoadingPosition::center(y),
            });
        }
        if let Some(value) = map_label
            && let Some(y) = column.place(line_height(&assets.map_font))
        {
            elements.push(LoadingElement::Text(LoadingText {
                value,
                center: LoadingPosition::center(y),
            }));
        }
        let row_top = match (row_on_logo, row) {
            (Some((y, height)), Some(row)) => {
                Some((y + (height - row) * 0.5, row))
            }
            (None, Some(row)) => column.place(row).map(|y| (y, row)),
            _ => None,
        };
        if let Some((top, height)) = row_top {
            face_row(
                &mut elements,
                assets.face_frames,
                assets.skulls,
                [top, height],
            );
        }
        if !assets.flyer_frames.is_empty() {
            let lane = tallest(&assets.flyer_frames)
                .max(tallest(&assets.burst_frames));
            if let Some(top) = column.hold_bottom(lane) {
                elements.push(LoadingElement::Animation(flyer_animation(
                    assets.art,
                    assets.flyer_frames,
                    assets.burst_frames,
                    top + lane,
                )));
            }
        }
        // Tall replacement logos can leave room only above the stack.
        let height = line_height(&assets.map_font);
        let status_y = if cfg!(target_arch = "wasm32") {
            None
        } else {
            column
                .place(height)
                .or_else(|| (height < TOP).then_some((TOP - height) * 0.5))
        };
        LoadingComposition {
            status_y,
            palette: assets.palette,
            background: assets.background,
            font: assets.map_font,
            elements,
        }
    }
}

/// The height of a line of the map-name font.
fn line_height(font: &[LoadingGlyph]) -> f32 {
    font.iter().map(|glyph| glyph.image.height as f32).fold(8.0, f32::max)
}

fn skull_frames(skulls: [Option<LoadingImage>; 2]) -> Vec<LoadingImage> {
    let first = skulls[0].clone().or_else(|| skulls[1].clone());
    let second = skulls[1].clone().or_else(|| skulls[0].clone());
    first.into_iter().chain(second).collect()
}

/// The height of the face and skulls' row, if it has anything.
fn row_height(
    face_frames: &[LoadingImage],
    skulls: &[Option<LoadingImage>; 2],
) -> Option<f32> {
    let skull_height = tallest(&skull_frames(skulls.clone()));
    let height = tallest(face_frames).max(skull_height);
    (height > 0.0).then_some(height)
}

/// Places the face `face_offset` right of the centre and a skull at each
/// side of the screen, centred on a row at `top` and `height` tall.
fn face_row(
    elements: &mut Vec<LoadingElement>,
    face_frames: Vec<LoadingImage>,
    skulls: [Option<LoadingImage>; 2],
    [top, height]: [f32; 2],
) {
    let face_height = tallest(&face_frames);
    let skull_frames = skull_frames(skulls);
    let skull_height = tallest(&skull_frames);
    if !face_frames.is_empty() {
        let y = top + (height - face_height) * 0.5;
        elements.push(looping_animation(
            face_frames,
            FACE_FRAME_SECONDS,
            LoadingPosition::center(y),
        ));
    }
    if !skull_frames.is_empty() {
        let y = top + (height - skull_height) * 0.5;
        let mut reversed = skull_frames.clone();
        reversed.reverse();
        elements.push(looping_animation(
            skull_frames,
            SKULL_FRAME_SECONDS,
            LoadingPosition::left(SKULL_INSET, y),
        ));
        elements.push(looping_animation(
            reversed,
            SKULL_FRAME_SECONDS,
            LoadingPosition::right(SKULL_INSET, y),
        ));
    }
}

/// The flyer crossing left to right, standing on `bottom`, then its burst
/// at the right end.
fn flyer_animation(
    art: &MissionArt,
    flyer_frames: Vec<LoadingImage>,
    burst_frames: Vec<LoadingImage>,
    bottom: f32,
) -> LoadingAnimation {
    let y = bottom - tallest(&flyer_frames);
    let mut phases = vec![AnimationPhase {
        frames: flyer_frames,
        frame_seconds: tics_seconds(art.flyer_tics),
        duration: FLYER_FLIGHT_SECONDS,
        from: LoadingPosition::left(FLYER_INSET, y),
        to: LoadingPosition::right(FLYER_INSET, y),
    }];
    if !burst_frames.is_empty() {
        let y = bottom - tallest(&burst_frames);
        let frame_seconds = tics_seconds(art.burst_tics);
        let end = LoadingPosition::right(FLYER_INSET, y);
        phases.push(AnimationPhase {
            duration: frame_seconds * burst_frames.len() as f32,
            frames: burst_frames,
            frame_seconds,
            from: end,
            to: end,
        });
    }
    LoadingAnimation { phases }
}

fn tallest(frames: &[LoadingImage]) -> f32 {
    frames.iter().map(|image| image.height as f32).fold(0.0, f32::max)
}

fn tics_seconds(tics: u8) -> f32 {
    f32::from(tics) / 35.0
}

fn looping_animation(
    frames: Vec<LoadingImage>,
    frame_seconds: f32,
    position: LoadingPosition,
) -> LoadingElement {
    let duration = frame_seconds * frames.len().max(1) as f32;
    LoadingElement::Animation(LoadingAnimation {
        phases: vec![AnimationPhase {
            frames,
            frame_seconds,
            duration,
            from: position,
            to: position,
        }],
    })
}

fn find_flat(resources: &ResourceStore, name: &str) -> Option<IndexedImage> {
    let lump = LumpName::parse(name).ok()?;
    let id = resources.find(Namespace::Flats, lump)?;
    match resources.decode_flat(id) {
        Ok(flat) => Some(flat),
        Err(error) => {
            warn!(%error, flat = name, "loading flat could not be decoded");
            None
        }
    }
}

fn find_sprites(
    resources: &ResourceStore,
    names: &[&str],
    palette: &Palette,
) -> Vec<LoadingImage> {
    names
        .iter()
        .filter_map(|name| find_sprite(resources, name, palette))
        .collect()
}

fn find_sprite(
    resources: &ResourceStore,
    name: &str,
    palette: &Palette,
) -> Option<LoadingImage> {
    find_picture_in_namespace(resources, Namespace::Sprites, name, palette)
}

fn find_picture(
    resources: &ResourceStore,
    name: &str,
    palette: &Palette,
) -> Option<LoadingImage> {
    find_picture_in_namespace(resources, Namespace::Global, name, palette)
}

fn find_picture_in_namespace(
    resources: &ResourceStore,
    namespace: Namespace,
    name: &str,
    palette: &Palette,
) -> Option<LoadingImage> {
    let name = LumpName::parse(name).ok()?;
    let id = resources.find(namespace, name)?;
    match resources.decode_picture_with_palette(id, palette) {
        Ok(image) => Some(loading_image(&image)),
        Err(error) => {
            warn!(%error, picture = name.as_str(), "loading decoration could not be decoded");
            None
        }
    }
}

fn find_map_glyphs(
    resources: &ResourceStore,
    palette: &Palette,
    map_name: &str,
) -> Vec<LoadingGlyph> {
    let mut glyphs = Vec::new();
    for character in map_name
        .chars()
        .map(|character| character.to_ascii_uppercase())
        .chain(('A'..='Z').filter(|_| !cfg!(target_arch = "wasm32")))
    {
        if glyphs
            .iter()
            .any(|glyph: &LoadingGlyph| glyph.character == character)
        {
            continue;
        }
        let Ok(name) =
            LumpName::parse(&format!("STCFN{:03}", character as u32))
        else {
            continue;
        };
        let Some(id) = resources.find(Namespace::Global, name) else {
            continue;
        };
        match resources.decode_picture_with_palette(id, palette) {
            Ok(image) => {
                glyphs.push(LoadingGlyph {
                    character,
                    image: loading_image(&image),
                });
            }
            Err(error) => {
                warn!(%error, glyph = %character, "map-name glyph could not be decoded")
            }
        }
    }
    glyphs
}

fn loading_image(image: &IndexedImage) -> LoadingImage {
    LoadingImage {
        width: u32::from(image.width),
        height: u32::from(image.height),
        texels: image
            .pixels
            .iter()
            .zip(&image.coverage)
            .flat_map(|(index, coverage)| [*index, *coverage])
            .collect(),
        colors: image.colors.clone(),
        offset: [image.left_offset, image.top_offset],
    }
}

fn map_label(resources: &ResourceStore, marker: &str) -> String {
    resources.map_title(marker).unwrap_or_else(|| marker.to_owned())
}

fn rgba_palette(palette: &Palette) -> Vec<u8> {
    (0..=u8::MAX)
        .flat_map(|index| {
            let [red, green, blue] = palette.color(index);
            [red, green, blue, 255]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use redlink_definitions::GameMission;

    use super::{
        DoomAssets, DoomLayout, LoadingBackground, LoadingElement,
        LoadingGlyph, LoadingImage, mission_art,
    };

    const VIEWPORT_WIDTH: f32 = 320.0;

    fn image(width: u32, height: u32) -> LoadingImage {
        LoadingImage {
            width,
            height,
            texels: vec![0; (width * height * 2) as usize],
            colors: None,
            offset: [0, 0],
        }
    }

    /// Doom's art at the sizes of the IWAD lumps, with `logo` and `flyer`
    /// sizes varying by IWAD.
    fn assets(
        mission: GameMission,
        logo: [u32; 2],
        flyer: [u32; 2],
    ) -> DoomAssets {
        DoomAssets {
            palette: Vec::new(),
            background: LoadingBackground::Solid(0),
            logo: Some(image(logo[0], logo[1])),
            skulls: [Some(image(20, 19)), Some(image(20, 19))],
            face_frames: vec![image(24, 29), image(26, 30)],
            flyer_frames: vec![image(flyer[0], flyer[1])],
            burst_frames: vec![image(39, 57)],
            art: mission_art(mission),
            map_font: vec![LoadingGlyph { character: 'E', image: image(7, 7) }],
        }
    }

    fn widest(frames: &[LoadingImage]) -> f32 {
        frames.iter().map(|image| image.width as f32).fold(0.0, f32::max)
    }

    /// Every rectangle an element covers at any time, as
    /// `[left, top, right, bottom]`, with text as wide as the viewport.
    fn rectangles(element: &LoadingElement) -> Vec<[f32; 4]> {
        match element {
            LoadingElement::Picture { image, position } => {
                let [x, y] =
                    position.resolve(VIEWPORT_WIDTH, image.width as f32);
                vec![[x, y, x + image.width as f32, y + image.height as f32]]
            }
            LoadingElement::Text(text) => {
                let [_, y] = text.center.resolve(VIEWPORT_WIDTH, 0.0);
                vec![[0.0, y, VIEWPORT_WIDTH, y + 8.0]]
            }
            LoadingElement::Animation(animation) => animation
                .phases
                .iter()
                .map(|phase| {
                    let width = widest(&phase.frames);
                    let height = super::tallest(&phase.frames);
                    let [from_x, from_y] =
                        phase.from.resolve(VIEWPORT_WIDTH, width);
                    let [to_x, to_y] = phase.to.resolve(VIEWPORT_WIDTH, width);
                    [
                        from_x.min(to_x),
                        from_y.min(to_y),
                        from_x.max(to_x) + width,
                        from_y.max(to_y) + height,
                    ]
                })
                .collect(),
        }
    }

    #[test]
    fn loading_items_never_cover_each_other() {
        for (mission, logo, flyer) in [
            (GameMission::Doom, [123, 60], [16, 16]),
            (GameMission::DoomII, [123, 60], [33, 33]),
            (GameMission::DoomII, [159, 37], [49, 58]),
            (GameMission::Doom, [163, 168], [17, 17]),
        ] {
            for label in [None, Some("E1M1: Hangar".to_owned())] {
                // The logo, the face and both skulls always show; the
                // flyer only when a tall logo leaves it room. A face with
                // no room below the logo is drawn over it.
                let face = 1 + usize::from(label.is_some());
                let expected = 4
                    + usize::from(label.is_some())
                    + usize::from(logo[1] < 100);
                let composition =
                    DoomLayout::compose(assets(mission, logo, flyer), label);
                assert_eq!(composition.elements.len(), expected);
                let mut items: Vec<_> =
                    composition.elements.iter().map(rectangles).collect();
                if !cfg!(target_arch = "wasm32") {
                    let y = composition.status_y.unwrap();
                    assert!(y >= 0.0);
                    items.push(vec![[0.0, y, VIEWPORT_WIDTH, y + 8.0]]);
                }
                let face_on_logo = logo[1] >= 100;
                for (index, first) in items.iter().enumerate() {
                    for (other, second) in
                        items.iter().enumerate().skip(index + 1)
                    {
                        if face_on_logo && (index, other) == (0, face) {
                            continue;
                        }
                        for a in first {
                            for b in second {
                                let apart = a[2] <= b[0]
                                    || b[2] <= a[0]
                                    || a[3] <= b[1]
                                    || b[3] <= a[1];
                                assert!(apart, "{a:?} covers {b:?}");
                            }
                        }
                        assert!(
                            first.iter().chain(second).all(|r| r[3] <= 200.0)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn doom_draws_none_of_doom_iis_loading_art() {
        let doom = mission_art(GameMission::Doom);
        let doom_ii = mission_art(GameMission::DoomII);
        for lump in doom.flyer.iter().chain(doom.burst) {
            assert!(!doom_ii.flyer.contains(lump), "{lump}");
            assert!(!doom_ii.burst.contains(lump), "{lump}");
        }
        assert_ne!(doom.flat, doom_ii.flat);
        for mission in [GameMission::Tnt, GameMission::Plutonia] {
            assert!(std::ptr::eq(mission_art(mission), doom_ii));
        }
    }
}
