use redlink_render::MaterialSky;
use redlink_resources::{SkyDefinition, SkyLayer};

use super::*;

const SIZE: [usize; 2] = [64, 96];

fn fire(update_seconds: f32) -> SkyFire {
    SkyFire { palette: (100..=136).collect(), update_seconds }
}

/// The average heat of some rows.
fn heat(fire: &Fire, rows: std::ops::Range<usize>) -> f64 {
    let rows = &fire.heat[rows.start * SIZE[0]..rows.end * SIZE[0]];
    rows.iter().sum::<usize>() as f64 / rows.len() as f64
}

#[test]
fn a_fire_is_hot_below_cold_above_and_never_goes_out() {
    let mut fire = Fire::new(SIZE, &fire(0.05));
    for tics in [0, 1, 1000] {
        fire.burn(tics);
        assert_eq!(heat(&fire, 95..96), 36.0);
        let heights = [0..8, 30..38, 60..68, 87..95].map(|it| heat(&fire, it));
        assert!(heights.is_sorted_by(|a, b| a < b), "{heights:?}");
    }
    let texels = fire.texels();
    assert_eq!(texels.len(), 64 * 96 * 2);
    let (texels, _) = texels.as_chunks::<2>();
    assert!(texels.iter().all(|[index, _]| (100..=136).contains(index)));
    assert!(texels.iter().all(|[_, coverage]| *coverage == 255));
}

#[test]
fn a_fire_steps_at_its_interval_but_at_most_once_a_tic() {
    // The tics after which a fire looks different.
    let steps = |seconds| {
        let mut fire = Fire::new(SIZE, &fire(seconds));
        (1..=8).filter(|_| fire.burn(1)).count()
    };
    assert_eq!(steps(0.001), 8);
    assert_eq!(steps(0.057), 4);
    assert_eq!(steps(0.05), 4);
    assert_eq!(steps(1.0), 0);
    // The time between frames does not matter.
    let mut fires =
        [Fire::new(SIZE, &fire(0.05)), Fire::new(SIZE, &fire(0.05))];
    for _ in 0..20 {
        fires[0].burn(1);
    }
    fires[1].burn(20);
    assert_eq!(fires[0].heat, fires[1].heat);
}

#[test]
fn every_size_and_palette_burns() {
    for size in [[1, 1], [1, 8], [2, 3], [256, 1]] {
        for palette in [vec![7], vec![0, 9]] {
            let hottest = palette.last().copied();
            let sky = SkyFire { palette, update_seconds: 0.05 };
            let texels = Fire::new(size, &sky).texels();
            assert_eq!(texels.len(), size[0] * size[1] * 2);
            assert_eq!(texels.get(texels.len() - 2).copied(), hottest);
        }
    }
}

#[test]
fn fire_replaces_its_texture_on_walls_and_in_front_of_skies() {
    let name = |name| LumpName::parse(name).unwrap();
    let layer = |texture| SkyLayer {
        texture: name(texture),
        mid: 100.0,
        scroll: [0.0; 2],
        scale: [1.0; 2],
    };
    let skies = SkyDefinitions {
        skies: vec![SkyDefinition {
            back: layer("FIRE"),
            kind: SkyKind::Fire(fire(0.05)),
        }],
        flats: BTreeMap::new(),
    };
    let material = |texture, kind| SceneMaterial { name: name(texture), kind };
    let materials = [
        material("CLOUDS", SceneMaterialKind::Sky),
        material("FIRE", SceneMaterialKind::Wall),
        material("FIRE", SceneMaterialKind::Flat),
    ];
    let still = MaterialTexels {
        width: 8,
        height: 8,
        texels: vec![1; 128],
        colors: Some(vec![[1; 4]; 64]),
    };
    let sky = MaterialSky {
        layer: layer("CLOUDS"),
        front: Some((layer("FIRE"), still.clone())),
    };
    let mut assets = SceneAssets {
        materials: vec![still.clone(); 3],
        high_resolution: vec![Some(still.clone()); 3],
        translucency: vec![None; 3],
        skies: vec![Some(sky), None, None],
        colormap: Vec::new(),
        colormap_rows: 0,
        view_palettes: Vec::new(),
    };
    let fires = SkyFires::light(&skies, &materials, &mut assets);
    let fire = &fires.fires[&name("FIRE")];
    assert_eq!(
        fire.places,
        [(1, MaterialLayer::Texture), (0, MaterialLayer::SkyFront)]
    );
    assert_eq!(assets.materials[1].texels, fire.texels());
    let front = assets.skies[0].as_ref().unwrap().front.as_ref().unwrap();
    assert_eq!(front.1.texels, fire.texels());
    // Its high-resolution picture would not burn.
    assert_eq!(
        assets.high_resolution,
        [Some(still.clone()), None, Some(still.clone())]
    );
    // A flat of that name is another picture.
    assert_eq!([&assets.materials[0], &assets.materials[2]], [&still; 2]);
}
