//! Doom and Doom II lump adapter plus the classic loading-screen layout.

use redlink_resources::{
    IndexedImage, LumpName, Namespace, Palette, ResourceStore,
};
use tracing::warn;

use super::{
    AnimationPhase, HEIGHT, LoadingAnimation, LoadingBackground,
    LoadingComposition, LoadingElement, LoadingGlyph, LoadingImage,
    LoadingText, WIDTH,
};

const BUILT_IN_MAP_TITLES: &str = include_str!("../../data/map_titles.txt");

const MAP_FONT_BASELINE: f32 = 99.0;
const LOGO_Y: f32 = 20.0;
const LEFT_SKULL: [f32; 2] = [4.0, 88.0];
const RIGHT_SKULL_Y: f32 = 88.0;
const SPAWNER_START: [f32; 2] = [32.0, 132.0];
const SPAWNER_PATH_WIDTH: f32 = 256.0;
const SPAWNER_FLIGHT_SECONDS: f32 = 2.5;
const SPAWNER_FRAME_SECONDS: f32 = 3.0 / 35.0;
const SPAWN_FIRE_FRAME_SECONDS: f32 = 4.0 / 35.0;
const SKULL_FRAME_SECONDS: f32 = 8.0 / 35.0;

const SPAWNER_LUMPS: [&str; 4] = ["BOSFA0", "BOSFB0", "BOSFC0", "BOSFD0"];
const SPAWN_FIRE_LUMPS: [&str; 8] = [
    "FIREA0", "FIREB0", "FIREC0", "FIRED0", "FIREE0", "FIREF0", "FIREG0",
    "FIREH0",
];

pub(crate) fn load(
    resources: &ResourceStore,
    map_name: LumpName,
) -> Option<LoadingComposition> {
    let map_label = map_label(resources, map_name.as_str());
    let assets = DoomAssets::load(resources, &map_label)?;
    Some(DoomLayout::compose(assets, map_label))
}

struct DoomAssets {
    palette: Vec<u8>,
    background: LoadingBackground,
    logo: Option<LoadingImage>,
    skulls: [Option<LoadingImage>; 2],
    spawner_frames: Vec<LoadingImage>,
    spawn_fire_frames: Vec<LoadingImage>,
    map_font: Vec<LoadingGlyph>,
}

impl DoomAssets {
    fn load(resources: &ResourceStore, map_label: &str) -> Option<Self> {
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
        let background = find_flat(resources)
            .map(|flat| LoadingBackground::Tiled(loading_image(&flat)))
            .unwrap_or(LoadingBackground::Solid(0));
        Some(Self {
            palette: rgba_palette(palette),
            background,
            logo: find_picture(resources, "M_DOOM", palette),
            skulls: [
                find_picture(resources, "M_SKULL1", palette),
                find_picture(resources, "M_SKULL2", palette),
            ],
            spawner_frames: find_sprites(resources, &SPAWNER_LUMPS, palette),
            spawn_fire_frames: find_sprites(
                resources,
                &SPAWN_FIRE_LUMPS,
                palette,
            ),
            map_font: find_map_glyphs(resources, palette, map_label),
        })
    }
}

struct DoomLayout;

impl DoomLayout {
    fn compose(assets: DoomAssets, map_label: String) -> LoadingComposition {
        let mut elements = Vec::new();
        if let Some(animation) =
            spawner_animation(assets.spawner_frames, assets.spawn_fire_frames)
        {
            elements.push(LoadingElement::Animation(animation));
        }
        if let Some(image) = assets.logo {
            let position = [(WIDTH as f32 - image.width as f32) * 0.5, LOGO_Y];
            elements.push(LoadingElement::Picture { image, position });
        }
        elements.push(LoadingElement::Text(LoadingText {
            value: map_label,
            center: [WIDTH as f32 * 0.5, MAP_FONT_BASELINE],
        }));
        add_skull_animations(&mut elements, assets.skulls);
        LoadingComposition {
            palette: assets.palette,
            background: assets.background,
            font: assets.map_font,
            elements,
        }
    }
}

fn spawner_animation(
    spawner_frames: Vec<LoadingImage>,
    spawn_fire_frames: Vec<LoadingImage>,
) -> Option<LoadingAnimation> {
    if spawner_frames.is_empty() {
        return None;
    }
    let max_width =
        spawner_frames.iter().map(|image| image.width).max().unwrap_or(0);
    let to = [
        SPAWNER_START[0]
            + (SPAWNER_PATH_WIDTH
                - max_width.min(SPAWNER_PATH_WIDTH as u32) as f32),
        SPAWNER_START[1],
    ];
    let mut phases = vec![AnimationPhase {
        frames: spawner_frames,
        frame_seconds: SPAWNER_FRAME_SECONDS,
        duration: SPAWNER_FLIGHT_SECONDS,
        from: SPAWNER_START,
        to,
    }];
    if !spawn_fire_frames.is_empty() {
        let duration =
            SPAWN_FIRE_FRAME_SECONDS * spawn_fire_frames.len() as f32;
        phases.push(AnimationPhase {
            frames: spawn_fire_frames,
            frame_seconds: SPAWN_FIRE_FRAME_SECONDS,
            duration,
            from: to,
            to,
        });
    }
    Some(LoadingAnimation { phases })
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
        elements.push(skull_animation(frames, LEFT_SKULL));
    }
    if let Some(frame) = second.clone() {
        let position = [WIDTH as f32 - 4.0 - frame.width as f32, RIGHT_SKULL_Y];
        let frames = first.map_or_else(
            || vec![frame.clone()],
            |other| vec![frame.clone(), other],
        );
        elements.push(skull_animation(frames, position));
    }
}

fn skull_animation(
    frames: Vec<LoadingImage>,
    position: [f32; 2],
) -> LoadingElement {
    let duration = SKULL_FRAME_SECONDS * frames.len().max(1) as f32;
    LoadingElement::Animation(LoadingAnimation {
        phases: vec![AnimationPhase {
            frames,
            frame_seconds: SKULL_FRAME_SECONDS,
            duration,
            from: position,
            to: position,
        }],
    })
}

fn find_flat(resources: &ResourceStore) -> Option<IndexedImage> {
    for candidate in ["FLOOR0_1", "FLOOR4_8", "FLOOR1_1", "FLAT1"] {
        let name = LumpName::parse(candidate).ok()?;
        let Some(id) = resources.find(Namespace::Flats, name) else {
            continue;
        };
        match resources.decode_flat(id) {
            Ok(flat) => return Some(flat),
            Err(error) => {
                warn!(%error, flat = candidate, "loading flat could not be decoded");
            }
        }
    }
    None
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
        Ok(image)
            if image.width <= WIDTH as u16 && image.height <= HEIGHT as u16 =>
        {
            Some(loading_image(&image))
        }
        Ok(_) => {
            warn!(picture = name.as_str(), "loading decoration is too large");
            None
        }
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
            Ok(image)
                if image.width <= WIDTH as u16
                    && image.height <= HEIGHT as u16 =>
            {
                glyphs.push(LoadingGlyph {
                    character,
                    image: loading_image(&image),
                });
            }
            Ok(_) => warn!(glyph = %character, "map-name glyph is too large"),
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
    map_title(resources, marker)
        .map_or_else(|| marker.to_owned(), |title| format!("{marker}: {title}"))
}

fn map_title(resources: &ResourceStore, marker: &str) -> Option<String> {
    let (direct_title, lookup_key) = lump_text(resources, "MAPINFO")
        .and_then(|mapinfo| mapinfo_title_source(&mapinfo, marker))
        .unwrap_or_default();
    if let Some(title) = direct_title {
        return Some(title);
    }
    let default_key = default_map_title_key(marker);
    let key = lookup_key.or(default_key.clone())?;
    let language = lump_text(resources, "LANGUAGE");
    language
        .as_deref()
        .and_then(|source| language_value(source, &key))
        .or_else(|| lump_text(resources, &key))
        .or_else(|| default_key.as_deref().and_then(built_in_map_title))
}

fn built_in_map_title(key: &str) -> Option<String> {
    BUILT_IN_MAP_TITLES.lines().find_map(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (candidate, title) = line.split_once('=')?;
        candidate.eq_ignore_ascii_case(key).then(|| title.to_owned())
    })
}

fn lump_text(resources: &ResourceStore, name: &str) -> Option<String> {
    let name = LumpName::parse(name).ok()?;
    let id = resources.find(Namespace::Global, name)?;
    let bytes = resources.bytes(id).ok()?;
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

fn default_map_title_key(marker: &str) -> Option<String> {
    let marker = marker.to_ascii_uppercase();
    if marker.len() == 4
        && marker.as_bytes()[0] == b'E'
        && marker.as_bytes()[2] == b'M'
    {
        Some(format!("HUSTR_{marker}"))
    } else if let Some(number) = marker.strip_prefix("MAP") {
        let number = number.parse::<u32>().ok()?;
        Some(format!("HUSTR_{number}"))
    } else {
        None
    }
}

fn mapinfo_title_source(
    source: &str,
    marker: &str,
) -> Option<(Option<String>, Option<String>)> {
    let tokens = mapinfo_tokens(source);
    let marker_index = tokens
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(index, token)| {
            tokens[index - 1].eq_ignore_ascii_case("map")
                && token.eq_ignore_ascii_case(marker)
        })
        .last()?
        .0;
    let open = tokens
        .iter()
        .enumerate()
        .skip(marker_index + 1)
        .find(|(_, token)| token.as_str() == "{")?
        .0;
    let header = &tokens[marker_index + 1..open];
    let (header_title, mut lookup) = if header
        .first()
        .is_some_and(|token| token.eq_ignore_ascii_case("lookup"))
    {
        (None, header.get(1).cloned())
    } else {
        (header.first().cloned(), None)
    };
    let close = tokens
        .iter()
        .enumerate()
        .skip(open + 1)
        .find(|(_, token)| token.as_str() == "}")?
        .0;
    let block = &tokens[open + 1..close];
    for pair in block.windows(2) {
        if pair[0].eq_ignore_ascii_case("name") {
            return Some((Some(pair[1].clone()), lookup));
        }
        if pair[0].eq_ignore_ascii_case("lookup") {
            lookup.get_or_insert_with(|| pair[1].clone());
        }
    }
    Some((header_title, lookup))
}

fn mapinfo_tokens(source: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(character) = chars.next() {
        if character.is_whitespace() || character == '=' {
            continue;
        }
        if character == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for character in chars.by_ref() {
                if character == '\n' {
                    break;
                }
            }
            continue;
        }
        if character == '{' || character == '}' {
            tokens.push(character.to_string());
            continue;
        }
        if character == '"' {
            let mut value = String::new();
            let mut escaped = false;
            for character in chars.by_ref() {
                if escaped {
                    value.push(character);
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == '"' {
                    break;
                } else {
                    value.push(character);
                }
            }
            tokens.push(value);
            continue;
        }
        let mut token = String::from(character);
        while chars.peek().is_some_and(|next| {
            !next.is_whitespace()
                && *next != '='
                && *next != '{'
                && *next != '}'
        }) {
            token.push(chars.next().expect("peeked character"));
        }
        tokens.push(token);
    }
    tokens
}

fn language_value(source: &str, key: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let line = line.split("//").next()?.trim();
        let (candidate, value) = line.split_once('=')?;
        let candidate = candidate.trim().trim_start_matches('$');
        if !candidate.eq_ignore_ascii_case(key) {
            return None;
        }
        let value = value.trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        Some(value.replace("\\\"", "\"").replace("\\\\", "\\"))
    })
}

fn rgba_palette(palette: &Palette) -> Vec<u8> {
    (0..=u8::MAX)
        .flat_map(|index| {
            let [red, green, blue] = palette.color(index);
            [red, green, blue, 255]
        })
        .collect()
}
