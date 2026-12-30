//! Skies on fire, as in the PlayStation version of Doom.

use std::collections::BTreeMap;

use redlink_render::mesh::{SceneMaterial, SceneMaterialKind};
use redlink_render::{
    MaterialLayer, MaterialTexels, RenderError, Renderer, SceneAssets,
};
use redlink_resources::{LumpName, SkyDefinitions, SkyFire, SkyKind};

#[cfg(test)]
mod tests;

/// Steps after which a fire has burned up from nothing. One that is further
/// behind takes no more than these.
const STEPS_TO_BURN_UP: u32 = 128;
const TICS_PER_SECOND: f64 = 35.0;

/// The textures of a level that are on fire. See the [crate example](crate).
#[derive(Clone, Debug, Default)]
pub struct SkyFires {
    fires: BTreeMap<LumpName, Fire>,
    /// The level time up to which they have burned.
    tics: u32,
}

/// One burning texture and where it shows.
#[derive(Clone, Debug)]
struct Fire {
    width: usize,
    /// How hot each texel is, by row: an index into `palette`.
    heat: Vec<usize>,
    /// Palette indices from cold to hot.
    palette: Vec<u8>,
    tics_per_step: f64,
    /// Tics since the last step.
    waited: f64,
    /// Its own, so that it never changes how the game plays.
    random: fastrand::Rng,
    /// Materials of the scene that show it.
    places: Vec<(usize, MaterialLayer)>,
}

impl SkyFires {
    /// Sets on fire what `skies` says of `materials`, those of a scene, and of
    /// the skies in front of them, and draws it into `assets`, which are those
    /// of the same scene. Do so before the upload.
    pub fn light(
        skies: &SkyDefinitions,
        materials: &[SceneMaterial],
        assets: &mut SceneAssets,
    ) -> Self {
        let mut fires = BTreeMap::new();
        let mut light = |name, place, image: &mut MaterialTexels| {
            let Some(SkyKind::Fire(fire)) = skies.sky(name).map(|it| &it.kind)
            else {
                return false;
            };
            let size = [image.width, image.height].map(usize::from);
            let fire =
                fires.entry(name).or_insert_with(|| Fire::new(size, fire));
            image.texels = fire.texels();
            image.colors = None;
            fire.places.push(place);
            true
        };
        let textures = materials
            .iter()
            .zip(&mut assets.materials)
            .zip(&mut assets.high_resolution);
        for (index, ((material, image), detailed)) in textures.enumerate() {
            if !matches!(material.kind, SceneMaterialKind::Flat)
                && light(material.name, (index, MaterialLayer::Texture), image)
            {
                *detailed = None;
            }
        }
        for (index, sky) in assets.skies.iter_mut().enumerate() {
            let front = sky.as_mut().and_then(|sky| sky.front.as_mut());
            if let Some((layer, image)) = front {
                light(layer.texture, (index, MaterialLayer::SkyFront), image);
            }
        }
        Self { fires, tics: 0 }
    }

    /// Lets the fires burn until `level_tics`, and sends those that changed.
    /// The renderer needs to have the scene and the assets they were lit in.
    ///
    /// # Errors
    ///
    /// Fails as [`Renderer::set_material_texels`] does.
    pub fn burn(
        &mut self,
        level_tics: u32,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        let tics = level_tics.saturating_sub(self.tics);
        self.tics = level_tics;
        for fire in self.fires.values_mut() {
            if fire.burn(tics) {
                let texels = fire.texels();
                for &(material, layer) in &fire.places {
                    renderer.set_material_texels(material, layer, &texels)?;
                }
            }
        }
        Ok(())
    }
}

impl Fire {
    fn new([width, height]: [usize; 2], fire: &SkyFire) -> Self {
        let hottest = fire.palette.len().saturating_sub(1);
        let mut heat = vec![0; width * height.saturating_sub(1)];
        heat.resize(width * height, hottest);
        let mut fire = Self {
            width,
            heat,
            palette: fire.palette.clone(),
            tics_per_step: (f64::from(fire.update_seconds) * TICS_PER_SECOND)
                .max(1.0),
            waited: 0.0,
            random: fastrand::Rng::with_seed(0),
            places: Vec::new(),
        };
        for _ in 0..STEPS_TO_BURN_UP {
            fire.step();
        }
        fire
    }

    /// Burns for some tics. Returns whether it looks different now.
    fn burn(&mut self, tics: u32) -> bool {
        self.waited += f64::from(tics);
        let steps = (self.waited / self.tics_per_step).floor();
        self.waited -= steps * self.tics_per_step;
        for _ in 0..(steps as u32).min(STEPS_TO_BURN_UP) {
            self.step();
        }
        steps > 0.0
    }

    /// Lets the heat of every texel rise by a row, with some of it lost and
    /// some blown to the side. The bottom row stays as hot as it is. Source:
    /// the PlayStation version, as Fabien Sanglard describes it at
    /// <https://fabiensanglard.net/doom_fire_psx/>.
    fn step(&mut self) {
        let width = self.width;
        for column in 0..width {
            for below in (column + width..self.heat.len()).step_by(width) {
                let above = below - column - width;
                let heat = self.heat.get(below).copied().unwrap_or(0);
                // Nothing drifts off where it is cold.
                let random =
                    if heat == 0 { 1 } else { self.random.usize(0..4) };
                // One to the right, none, one or two to the left. It goes
                // round, as the sky does.
                let to = (column + 1 + 3 * width - random) % width;
                if let Some(texel) = self.heat.get_mut(above + to) {
                    *texel = heat.saturating_sub(random & 1);
                }
            }
        }
    }

    /// The palette index and coverage of every texel.
    fn texels(&self) -> Vec<u8> {
        let index = |&heat| self.palette.get(heat).copied().unwrap_or(0);
        self.heat.iter().flat_map(|heat| [index(heat), 255]).collect()
    }
}
