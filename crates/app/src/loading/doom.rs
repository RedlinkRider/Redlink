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

const MAP_FONT_BASELINE: f32 = 99.0;
const LOGO_Y: f32 = 20.0;
const FACE_Y: f32 = 104.0;
const LEFT_SKULL: LoadingPosition = LoadingPosition::left(4.0, 88.0);
const RIGHT_SKULL: LoadingPosition = LoadingPosition::right(4.0, 88.0);
const FLYER_INSET: f32 = 32.0;
const FLYER_BOTTOM: f32 = 192.0;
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
            map_font: map_label.map_or_else(Vec::new, |label| {
                find_map_glyphs(resources, palette, label)
            }),
        })
    }
}

struct DoomLayout;

impl DoomLayout {
    fn compose(
        assets: DoomAssets,
        map_label: Option<String>,
    ) -> LoadingComposition {
        let mut elements = Vec::new();
        if let Some(animation) = flyer_animation(
            assets.art,
            assets.flyer_frames,
            assets.burst_frames,
        ) {
            elements.push(LoadingElement::Animation(animation));
        }
        if let Some(image) = assets.logo {
            let position = LoadingPosition::center(LOGO_Y);
            elements.push(LoadingElement::Picture { image, position });
        }
        if let Some(value) = map_label {
            elements.push(LoadingElement::Text(LoadingText {
                value,
                center: LoadingPosition::center(MAP_FONT_BASELINE),
            }));
        }
        if !assets.face_frames.is_empty() {
            elements.push(looping_animation(
                assets.face_frames,
                FACE_FRAME_SECONDS,
                LoadingPosition::center(FACE_Y),
            ));
        }
        add_skull_animations(&mut elements, assets.skulls);
        LoadingComposition {
            palette: assets.palette,
            background: assets.background,
            font: assets.map_font,
            elements,
        }
    }
}

/// The flyer crossing the bottom left to right, standing on its line, then
/// its burst at the right end.
fn flyer_animation(
    art: &MissionArt,
    flyer_frames: Vec<LoadingImage>,
    burst_frames: Vec<LoadingImage>,
) -> Option<LoadingAnimation> {
    if flyer_frames.is_empty() {
        return None;
    }
    let y = FLYER_BOTTOM - tallest(&flyer_frames);
    let mut phases = vec![AnimationPhase {
        frames: flyer_frames,
        frame_seconds: tics_seconds(art.flyer_tics),
        duration: FLYER_FLIGHT_SECONDS,
        from: LoadingPosition::left(FLYER_INSET, y),
        to: LoadingPosition::right(FLYER_INSET, y),
    }];
    if !burst_frames.is_empty() {
        let y = FLYER_BOTTOM - tallest(&burst_frames);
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
    Some(LoadingAnimation { phases })
}

fn tallest(frames: &[LoadingImage]) -> f32 {
    frames.iter().map(|image| image.height as f32).fold(0.0, f32::max)
}

fn tics_seconds(tics: u8) -> f32 {
    f32::from(tics) / 35.0
}

fn add_skull_animations(
    elements: &mut Vec<LoadingElement>,
    skulls: [Option<LoadingImage>; 2],
) {
    let first = skulls[0].clone().or_else(|| skulls[1].clone());
    let second = skulls[1].clone().or_else(|| skulls[0].clone());
    if let Some(frame) = first.clone() {
        let frames = second.clone().map_or_else(
            || vec![frame.clone()],
            |other| vec![frame.clone(), other],
        );
        elements.push(looping_animation(
            frames,
            SKULL_FRAME_SECONDS,
            LEFT_SKULL,
        ));
    }
    if let Some(frame) = second.clone() {
        let frames = first.map_or_else(
            || vec![frame.clone()],
            |other| vec![frame.clone(), other],
        );
        elements.push(looping_animation(
            frames,
            SKULL_FRAME_SECONDS,
            RIGHT_SKULL,
        ));
    }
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
    for character in
        map_name.chars().map(|character| character.to_ascii_uppercase())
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

    use super::mission_art;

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
