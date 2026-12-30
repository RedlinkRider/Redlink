//! Decoding the sprites of a level's things and actors when it loads.

use std::collections::{HashMap, HashSet};

use redlink_definitions::actors::ActorClass;
use redlink_definitions::{ActorDefinition, GameDefinitions, State};
use redlink_engine::{MapPoint, RuntimeLevel, RuntimeThing};
use redlink_render::{MaterialTexels, WorldSprite};
use redlink_resources::{
    IndexedImage, LumpName, MapFormat, Namespace, Palette, PaletteTranslation,
    ResourceStore, Translucency,
};
use tracing::warn;

use super::{
    ActorFrameImages, ActorImagesKey, SpriteFrame, SpriteImage,
    THING_CELL_SIZE, ThingCell, ThingPlacement, WorldThingSprites,
    world_position,
};
use redlink_definitions::actors::WEAPONS;

impl WorldThingSprites {
    /// Resolves Doom spawn-state pictures without removing any map
    /// records from `RuntimeLevel` or its retained source snapshot, and the
    /// pictures of the level's actors and the missiles they fire.
    ///
    /// Unsupported map formats produce an empty sprite set. Missing or
    /// malformed images can leave the result incomplete, with warnings emitted
    /// through tracing. Placements outside renderer range are omitted.
    /// See the [example](Self).
    pub fn decode(
        resources: &ResourceStore,
        level: &RuntimeLevel,
        palette: &Palette,
    ) -> Self {
        let mut result = Self {
            images: Vec::new(),
            placements: Vec::new(),
            loose: HashMap::new(),
            actor_images: HashMap::new(),
            uploaded: Vec::new(),
            next: Vec::new(),
            cells: Vec::new(),
            reach: 0.0,
            translucency: resources.default_translucency(palette),
            frame_translucencies: HashMap::new(),
        };
        if level.map_format() != Some(MapFormat::Doom) {
            // TODO: Add format-specific thing appearance tables before
            // interpreting Hexen, UDMF, Doom 64, or unknown map type IDs.
            return result;
        }
        let mut decoder =
            SpriteDecoder::new(level.definitions(), resources, palette);
        let usual = result.translucency;
        let tables: HashSet<_> = level
            .definitions()
            .states()
            .filter_map(|state| state.translucency)
            .collect();
        result.frame_translucencies = tables
            .into_iter()
            .map(|name| {
                let own = resources.translucency(name, palette);
                (name, own.unwrap_or(usual))
            })
            .collect();
        let tables = &result.frame_translucencies;
        let placements: Vec<_> = level
            .things()
            .filter_map(|thing| decoder.placement(level, thing, usual, tables))
            .collect();
        for placement in placements {
            if level.thing_is_loose(placement.id) {
                result.loose.insert(placement.id, placement);
            } else {
                result.placements.push(placement);
            }
        }
        result.group_placements();
        for key in actor_keys(level) {
            result
                .actor_images
                .entry(key)
                .or_insert_with(|| decoder.actor_images(key));
        }
        result.images = decoder.images;
        result
    }

    /// Assigns every placement its cell.
    fn group_placements(&mut self) {
        let mut indices = HashMap::new();
        for placement in &mut self.placements {
            let point = placement.point();
            let [x, y] = [point.x, point.y]
                .map(|value| (value / THING_CELL_SIZE).floor());
            placement.cell =
                *indices.entry([x as i32, y as i32]).or_insert_with(|| {
                    self.cells.push(ThingCell {
                        center: MapPoint {
                            x: (x + 0.5) * THING_CELL_SIZE,
                            y: (y + 0.5) * THING_CELL_SIZE,
                        },
                        in_view: true,
                    });
                    self.cells.len() - 1
                });
        }
    }
}

impl SpriteImage {
    fn from_image(
        image: &IndexedImage,
        detailed: Option<&IndexedImage>,
    ) -> Self {
        Self {
            texels: MaterialTexels::from_image(image),
            detailed: detailed.map(MaterialTexels::from_image),
            offset: [i32::from(image.left_offset), i32::from(image.top_offset)],
        }
    }
}

/// The thing whose pictures are decoded.
#[derive(Clone, Copy, Default)]
pub(super) struct Shown {
    /// Its editor number, for warnings.
    thing_type: Option<u16>,
    /// The palette translation that gives it its colors.
    translation: Option<LumpName>,
}

/// One look of a sprite lump.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct ImageKey {
    lump: LumpName,
    mirrored: bool,
    translation: Option<LumpName>,
}

/// Decodes each sprite lump once for each of its looks, however many frames
/// show it.
pub(super) struct SpriteDecoder<'a> {
    game: &'static GameDefinitions,
    resources: &'a ResourceStore,
    palette: &'a Palette,
    pub(super) images: Vec<SpriteImage>,
    /// Index into `images` of each lump, for each of its looks.
    indices: HashMap<ImageKey, u32>,
    /// The tables that things named so far, `None` for unusable ones.
    translations: HashMap<LumpName, Option<PaletteTranslation>>,
    /// Lumps already reported missing or malformed.
    missing: HashSet<LumpName>,
}

impl<'a> SpriteDecoder<'a> {
    pub(super) fn new(
        game: &'static GameDefinitions,
        resources: &'a ResourceStore,
        palette: &'a Palette,
    ) -> Self {
        Self {
            game,
            resources,
            palette,
            images: Vec::new(),
            indices: HashMap::new(),
            translations: HashMap::new(),
            missing: HashSet::new(),
        }
    }

    /// The colors that a thing names or, as in the original, those of the
    /// player its flags give.
    fn shown(
        &self,
        thing_type: Option<u16>,
        definition: &ActorDefinition,
    ) -> Shown {
        let of_player = || match definition.flags.player_colors {
            0 => None,
            player => self.resources.player_translation(player.into()),
        };
        let translation = definition.translation.or_else(of_player);
        Shown { thing_type, translation }
    }

    /// Where a map thing stands and what it shows; none for things that the
    /// game gives no picture.
    fn placement(
        &mut self,
        level: &RuntimeLevel,
        thing: &RuntimeThing,
        usual: Translucency,
        tables: &HashMap<LumpName, Translucency>,
    ) -> Option<ThingPlacement> {
        let thing_type = thing.type_id;
        let game = self.game;
        let definition = game.static_thing(thing_type)?;
        let spawn = definition.states.spawn;
        let first = game.state(spawn)?;
        let shown = self.shown(Some(thing_type), definition);
        let images = self.state_images(first, shown)?;
        let translucency = |state: &State| {
            let own = state.translucency.and_then(|name| tables.get(&name));
            let usual = definition.flags.translucent.then_some(usual);
            own.copied().or(usual)
        };
        let cycle: Vec<_> = game
            .following_states([spawn])
            .into_iter()
            .filter_map(|id| game.state(id))
            .collect();
        let repeats = cycle.last().is_some_and(|last| last.next == spawn);
        let frames = cycle
            .into_iter()
            .filter(|_| repeats)
            .map(|state| SpriteFrame {
                images: self.state_images(state, shown).unwrap_or(images),
                duration_tics: u32::try_from(state.tics).unwrap_or(0),
                bright: state.bright,
                translucency: translucency(state),
            })
            .collect();
        let Some(sector) = level.sector(thing.sector) else {
            warn!(thing_type, "map thing has no runtime sector");
            return None;
        };
        let base_height = definition.feet_z(
            sector.floor_height,
            sector.ceiling_height,
            thing.height,
        );
        let Some(position) =
            world_position(thing.position.x, thing.position.y, base_height)
        else {
            warn!(
                thing_type,
                "map-thing sprite position is outside renderer range"
            );
            return None;
        };
        Some(ThingPlacement {
            id: thing.id,
            sector: thing.sector,
            definition,
            thing_height: thing.height,
            angle_degrees: thing.spawn_angle_degrees(),
            sprite: WorldSprite {
                image: images[0],
                position,
                floor_height: sector.floor_height as f32,
                light_level: sector.light_level,
                colormap: 0,
                fuzz: false,
                translucency: translucency(first),
            },
            images,
            bright: first.bright,
            frames,
            cell: 0,
        })
    }

    /// The rotations of every sprite frame an actor shows.
    fn actor_images(&mut self, key: ActorImagesKey) -> Vec<ActorFrameImages> {
        let game = self.game;
        let (sprite_frames, shown) = match key {
            ActorImagesKey::Class(class) => {
                let definition = game.actor(class);
                (
                    actor_sprite_frames(game, class),
                    self.shown(definition.editor_number, definition),
                )
            }
            ActorImagesKey::EditorNumber(editor_number) => {
                let number = Some(editor_number);
                (
                    thing_sprite_frame(game, editor_number)
                        .into_iter()
                        .collect(),
                    game.map_thing(editor_number)
                        .map(|definition| self.shown(number, definition))
                        .unwrap_or_default(),
                )
            }
        };
        sprite_frames
            .into_iter()
            .filter_map(|(sprite, frame)| {
                let images = self.rotations(sprite, frame, shown)?;
                Some(ActorFrameImages { sprite, frame, images })
            })
            .collect()
    }

    pub(super) fn rotations(
        &mut self,
        sprite: &str,
        frame: char,
        shown: Shown,
    ) -> Option<[u32; 8]> {
        let mut directions = Vec::with_capacity(8);
        for direction in 1_u8..=8 {
            // A frame that lacks a rotation shows another of its own.
            let found =
                std::iter::once(direction).chain(1..=8).find_map(|from| {
                    self.resources.sprite_rotation(sprite, frame, from)
                });
            let (name, flipped) = match found {
                Some(found) => (found.lump, found.flipped),
                // Reported missing by name below.
                None => {
                    (LumpName::parse(&format!("{sprite}{frame}1")).ok()?, false)
                }
            };
            let image = self.image(name, shown)?;
            directions.push(if flipped {
                self.mirrored_image(name, shown, image)?
            } else {
                image
            });
        }
        directions.try_into().ok()
    }

    /// The pictures of a map thing's state.
    fn state_images(
        &mut self,
        state: &State,
        shown: Shown,
    ) -> Option<[u32; 8]> {
        let sprite = self.game.sprite(state.sprite)?;
        self.rotations(sprite, state.frame_letter()?, shown)
    }

    fn image(&mut self, name: LumpName, shown: Shown) -> Option<u32> {
        let Shown { thing_type, translation } = shown;
        let key = ImageKey { lump: name, mirrored: false, translation };
        if let Some(&image) = self.indices.get(&key) {
            return Some(image);
        }
        if self.missing.contains(&name) {
            return None;
        }
        let Some(id) = self.resources.find(Namespace::Sprites, name) else {
            // Boom brings an empty picture for it, which no IWAD has.
            if !name.as_str().starts_with(INVISIBLE_SPRITE) {
                warn!(
                    ?thing_type,
                    sprite = name.as_str(),
                    "map-thing spawn sprite is missing"
                );
            }
            self.missing.insert(name);
            return None;
        };
        match self.resources.decode_picture_with_palette(id, self.palette) {
            Ok(image) => {
                let resources = self.resources;
                let detailed = resources.decode_high_resolution(
                    name,
                    id.mount(),
                    self.palette,
                );
                let table = translation.and_then(|name| {
                    self.translations
                        .entry(name)
                        .or_insert_with(|| resources.palette_translation(name))
                        .as_ref()
                });
                let [image, detailed] =
                    [Some(image), detailed].map(|image| match table {
                        Some(table) => image.map(|image| table.apply(image)),
                        None => image,
                    });
                let image = SpriteImage::from_image(&image?, detailed.as_ref());
                self.add_image(key, image)
            }
            Err(error) => {
                warn!(?thing_type, %error, "map-thing spawn sprite could not be decoded");
                self.missing.insert(name);
                None
            }
        }
    }

    fn mirrored_image(
        &mut self,
        lump: LumpName,
        Shown { translation, .. }: Shown,
        source: u32,
    ) -> Option<u32> {
        let key = ImageKey { lump, mirrored: true, translation };
        if let Some(&image) = self.indices.get(&key) {
            return Some(image);
        }
        let source = self.images.get(usize::try_from(source).ok()?)?;
        let mirrored = mirror_sprite_image(source)?;
        self.add_image(key, mirrored)
    }

    fn add_image(&mut self, key: ImageKey, image: SpriteImage) -> Option<u32> {
        let Ok(index) = u32::try_from(self.images.len()) else {
            warn!("too many map-thing spawn sprites");
            return None;
        };
        self.images.push(image);
        self.indices.insert(key, index);
        Some(index)
    }
}

/// The sprite of states that show nothing. Source: `SPR_TNT1` of Boom.
const INVISIBLE_SPRITE: &str = "TNT1";

/// The actors whose sprites the level can show: those on it, what they fire,
/// spawn and drop, and what the player's weapons spawn.
fn actor_keys(level: &RuntimeLevel) -> impl Iterator<Item = ActorImagesKey> {
    let game = level.definitions();
    let weapon_effects = game
        .weapon_types()
        .flat_map(|weapon| game.spawned_classes(weapon.class()))
        .chain([ActorClass::TeleportFog])
        .map(ActorImagesKey::Class);
    let actors = level.actors().flat_map(|actor| -> Vec<_> {
        let Some(state) = actor.state() else {
            let editor_number = actor.type_id();
            return editor_number
                .map(ActorImagesKey::EditorNumber)
                .into_iter()
                .collect();
        };
        let definition = state.definition();
        let with_drop = |class| {
            let item = game.actor(class).drop_item;
            let dropped = item.and_then(|it| game.thing(it));
            std::iter::once(class).chain(dropped.map(|thing| thing.class))
        };
        with_drop(definition.class)
            .flat_map(|class| {
                std::iter::once(class).chain(game.spawned_classes(class))
            })
            .flat_map(with_drop)
            .map(ActorImagesKey::Class)
            .collect()
    });
    weapon_effects.chain(actors)
}

/// The sprite and frame of a map thing's first picture.
pub(super) fn thing_sprite_frame(
    game: &'static GameDefinitions,
    editor_number: u16,
) -> Option<(&'static str, char)> {
    let state = game.state(game.map_thing(editor_number)?.states.spawn)?;
    game.sprite(state.sprite).zip(state.frame_letter())
}

/// Sprite frames an actor's states show, in state order without repeats. A
/// weapon only lies on the map; the player's screen shows its other states.
pub(super) fn actor_sprite_frames(
    game: &'static GameDefinitions,
    class: ActorClass,
) -> Vec<(&'static str, char)> {
    let states = if WEAPONS.contains(&class) {
        game.following_states([game.first_states(class).spawn])
    } else {
        game.class_states(class)
    };
    let mut frames = Vec::new();
    for state in states.into_iter().filter_map(|id| game.state(id)) {
        if let Some(frame) = game.sprite(state.sprite).zip(state.frame_letter())
            && !frames.contains(&frame)
        {
            frames.push(frame);
        }
    }
    frames
}

pub(super) fn mirror_sprite_image(image: &SpriteImage) -> Option<SpriteImage> {
    Some(SpriteImage {
        texels: mirrored(&image.texels)?,
        detailed: image.detailed.as_ref().and_then(mirrored),
        offset: [
            i32::from(image.texels.width) - image.offset[0],
            image.offset[1],
        ],
    })
}

fn mirrored(image: &MaterialTexels) -> Option<MaterialTexels> {
    let width = usize::from(image.width);
    let row_bytes = width.checked_mul(2).filter(|bytes| *bytes != 0)?;
    let source = &image.texels;
    if !source.len().is_multiple_of(row_bytes) {
        return None;
    }
    let mut texels = Vec::with_capacity(source.len());
    for row in source.chunks_exact(row_bytes) {
        for pixel in row.as_chunks::<2>().0.iter().rev() {
            texels.extend_from_slice(pixel);
        }
    }
    let colors = image.colors.as_ref().map(|colors| {
        let rows = colors.chunks_exact(width);
        rows.flat_map(|row| row.iter().rev()).copied().collect()
    });
    Some(MaterialTexels {
        width: image.width,
        height: image.height,
        texels,
        colors,
    })
}
