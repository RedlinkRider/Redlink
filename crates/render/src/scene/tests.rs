use super::shading::SKY_TOP_SLOPE;
use super::vertex::{
    LIMIT_AT_LEAST, LIMIT_AT_MOST, LIMIT_NONE, MODE_MASKED, NO_PLANE,
    SURFACE_BRIGHT_WALL, height_planes,
};
use super::*;
use crate::mesh::TextureScroll;
use crate::{MaskedEdge, SurfaceKind, TextureAnchor};

#[test]
fn gpu_vertex_layout_matches_pipeline_attributes() {
    // position (12) + uv (8) + planes (16) + anchor (8) + shade (8)
    // + surface ID (4) + scroll (8)
    assert_eq!(std::mem::size_of::<GpuVertex>(), 64);
    assert_eq!(std::mem::offset_of!(GpuVertex, scroll), 56);
    assert_eq!(std::mem::offset_of!(GpuVertex, surface_id), 52);
    assert_eq!(std::mem::offset_of!(GpuVertex, uv), 12);
    assert_eq!(std::mem::offset_of!(GpuVertex, planes), 20);
    assert_eq!(std::mem::offset_of!(GpuVertex, anchor), 36);
    assert_eq!(std::mem::offset_of!(GpuVertex, shade), 44);
    assert_eq!(std::mem::size_of::<CameraUniform>(), 112);
}

#[test]
fn scene_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let shader = super::native_scene_shader();
    let module = wgsl::parse_str(&shader).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn material_batches_must_reference_valid_ranges_and_materials() {
    let valid = [SceneBatch { material: 0, first_index: 0, index_count: 6 }];
    assert!(validate_batches(6, 1, &valid).is_ok());
    assert!(
        validate_batches(
            6,
            1,
            &[SceneBatch { material: 1, first_index: 0, index_count: 6 }]
        )
        .is_err()
    );
    assert!(
        validate_batches(
            6,
            1,
            &[SceneBatch { material: 0, first_index: 3, index_count: 6 }]
        )
        .is_err()
    );
}

fn vertex() -> SceneVertex {
    SceneVertex {
        position: [1.0, 2.0, 3.0],
        uv: [0.5, 0.25],
        height_plane: 1,
        height_limit: HeightLimit::AtMost(3),
        texture_anchor: Some(TextureAnchor {
            plane: 2,
            offset: 8.0,
            texture_height: 64.0,
        }),
        masked: None,
        light_sector: 1,
        colormap: None,
        surface: SurfaceKind::BrightWall,
        surface_id: Some(9),
        scroll: Default::default(),
    }
}

#[test]
fn vertices_pack_plane_references_and_anchor() {
    let packed = gpu_vertex(&vertex(), 4, 2, 3).unwrap();
    assert_eq!(packed.planes, [1, 3, LIMIT_AT_MOST, 2]);
    assert_eq!(packed.anchor, [8.0, 1.0 / 64.0]);
    assert_eq!(packed.shade, [1, SURFACE_BRIGHT_WALL]);
    assert_eq!(packed.surface_id, 9);
    let flat = SceneVertex {
        height_limit: HeightLimit::None,
        texture_anchor: None,
        surface_id: None,
        ..vertex()
    };
    let packed = gpu_vertex(&flat, 4, 2, 3).unwrap();
    assert_eq!(packed.planes, [1, 1, LIMIT_NONE, NO_PLANE]);
    assert_eq!(packed.surface_id, NO_SURFACE);
}

#[test]
fn scroll_reaches_opaque_and_masked_vertices() {
    let scroll = TextureScroll { entry: Some(1), texture_width: 64 };
    let walls = [
        SceneVertex { scroll, ..vertex() },
        SceneVertex {
            scroll,
            ..masked(MaskedEdge {
                floors: [0, 2],
                on_floor: false,
                top_offset: 0.0,
                texture_height: 64.0,
                bottom: false,
                same_floor: false,
                same_ceiling: false,
                lower_texture: true,
                upper_texture: true,
                sky_ceiling: false,
            })
        },
    ];
    for wall in walls {
        assert_eq!(gpu_vertex(&wall, 4, 2, 3).unwrap().scroll, [2, 64]);
    }
    assert_eq!(std::mem::size_of::<CameraUniform>(), 112);
}

#[test]
fn vertices_must_reference_existing_planes() {
    for broken in [
        SceneVertex { height_plane: 4, ..vertex() },
        SceneVertex { height_limit: HeightLimit::AtLeast(9), ..vertex() },
        SceneVertex {
            texture_anchor: Some(TextureAnchor {
                plane: NO_PLANE,
                offset: 0.0,
                texture_height: 64.0,
            }),
            ..vertex()
        },
    ] {
        assert!(matches!(
            gpu_vertex(&broken, 4, 2, 3),
            Err(RenderError::InvalidPlaneReference { planes: 4, .. })
        ));
    }
    let zero_height = SceneVertex {
        texture_anchor: Some(TextureAnchor {
            plane: 0,
            offset: 0.0,
            texture_height: 0.0,
        }),
        ..vertex()
    };
    assert!(matches!(
        gpu_vertex(&zero_height, 4, 2, 3),
        Err(RenderError::InvalidPlaneHeight)
    ));
}

#[test]
fn plane_height_updates_must_match_the_uploaded_table() {
    assert!(validate_plane_heights(&[0.0, 128.0], 2).is_ok());
    assert!(matches!(
        validate_plane_heights(&[0.0], 2),
        Err(RenderError::PlaneHeightCount { expected: 2, actual: 1 })
    ));
    assert!(validate_plane_heights(&[], 0).is_err());
    assert!(matches!(
        validate_plane_heights(&[0.0, f32::NAN], 2),
        Err(RenderError::InvalidPlaneHeight)
    ));
}

#[test]
fn vertices_must_reference_an_existing_light_sector() {
    let stray = SceneVertex { light_sector: 2, ..vertex() };
    assert!(matches!(
        gpu_vertex(&stray, 4, 2, 3),
        Err(RenderError::InvalidLightReference { sector: 2, sectors: 2 })
    ));
}

#[test]
fn vertices_must_reference_an_existing_texture_scroll() {
    let scroll = TextureScroll { entry: Some(3), texture_width: 64 };
    let stray = SceneVertex { scroll, ..vertex() };
    assert!(matches!(
        gpu_vertex(&stray, 4, 2, 3),
        Err(RenderError::InvalidScrollReference { entry: 3, entries: 3 })
    ));
}

/// Classic `scalelight` (walls, by projection scale index) and `zlight`
/// (planes, by depth band) tables for an unscaled 320-pixel-wide view,
/// built with the original fixed-point steps.
fn classic_light_tables() -> (Vec<[i64; 48]>, Vec<[i64; 128]>) {
    let start = |light: i64| ((16 - 1 - light) * 2) * 32 / 16;
    let walls = (0..16)
        .map(|light| {
            std::array::from_fn(|scale| {
                (start(light) - scale as i64 * 320 / 320 / 2).clamp(0, 31)
            })
        })
        .collect();
    let planes = (0..16)
        .map(|light| {
            std::array::from_fn(|band| {
                let divisor = (band as i64 + 1) << 20;
                // FixedDiv(160 * FRACUNIT, divisor), then >> LIGHTSCALESHIFT.
                let scale = (((160_i64 << 16) << 16) / divisor) >> 12;
                (start(light) - scale / 2).clamp(0, 31)
            })
        })
        .collect();
    (walls, planes)
}

#[test]
fn colormap_rows_reproduce_the_classic_light_tables() {
    let (walls, planes) = classic_light_tables();
    for light_level in (-40..300).step_by(7) {
        let step = |contrast: i32| ((light_level >> 4) + contrast).clamp(0, 15);
        for depth in [1.0_f32, 7.5, 16.0, 53.4, 54.5, 200.0, 2047.9, 9000.0] {
            // rw_scale >> LIGHTSCALESHIFT for a projection of 160 / depth.
            let scale = ((160.0 * 65536.0 / f64::from(depth)) as i64 >> 12)
                .min(47) as usize;
            // distance >> LIGHTZSHIFT.
            let band =
                (((f64::from(depth) * 65536.0) as i64) >> 20).min(127) as usize;
            for (surface, contrast) in [
                (SurfaceKind::Wall, 0),
                (SurfaceKind::DarkWall, -1),
                (SurfaceKind::BrightWall, 1),
            ] {
                assert_eq!(
                    i64::from(classic_colormap_row(
                        light_level,
                        0,
                        surface,
                        depth
                    )),
                    walls[step(contrast) as usize][scale],
                    "{surface:?} light {light_level} depth {depth}"
                );
            }
            assert_eq!(
                i64::from(classic_colormap_row(
                    light_level,
                    0,
                    SurfaceKind::Plane,
                    depth
                )),
                planes[step(0) as usize][band],
                "plane light {light_level} depth {depth}"
            );
        }
    }
    // Full light is the brightest row everywhere; darkness never reaches
    // past the last light row.
    assert_eq!(classic_colormap_row(255, 0, SurfaceKind::Wall, 4000.0), 0);
    assert_eq!(
        classic_colormap_row(128, 1, SurfaceKind::Plane, 300.0),
        classic_colormap_row(144, 0, SurfaceKind::Plane, 300.0)
    );
    assert_eq!(classic_colormap_row(0, 0, SurfaceKind::Plane, 4000.0), 31);
}

#[test]
fn sky_texels_follow_view_angle_and_slope() {
    let close = |actual: [f32; 2], expected: [f32; 2]| {
        assert!(
            (actual[0] - expected[0]).abs() < 1e-3
                && (actual[1] - expected[1]).abs() < 1e-3,
            "{actual:?} != {expected:?}"
        );
    };
    let east = [1.0, 0.0];
    // East on the horizon is column 0 of row 100; distance is irrelevant.
    close(classic_sky_texel([1.0, 0.0, 0.0], east), [0.0, 100.0]);
    close(classic_sky_texel([900.0, 0.0, 0.0], east), [0.0, 100.0]);
    // Map north (world -Z) is a quarter turn counterclockwise: 256 columns.
    close(classic_sky_texel([0.0, 0.0, -1.0], [0.0, -1.0]), [256.0, 100.0]);
    close(classic_sky_texel([0.0, 0.0, 1.0], [0.0, 1.0]), [-256.0, 100.0]);
    // The top edge of a level view shows the top row, and half its slope
    // the row halfway to the horizon.
    let edge = SKY_TOP_SLOPE;
    close(classic_sky_texel([1.0, edge, 0.0], east), [0.0, 0.0]);
    close(classic_sky_texel([2.0, edge, 0.0], east), [0.0, 50.0]);
    // A row is straight across the screen: 45 degrees to the side at the
    // same depth is another column of the same row.
    close(classic_sky_texel([1.0, edge, 1.0], east), [-128.0, 0.0]);
    close(classic_sky_texel([2.0, edge, -2.0], east), [128.0, 50.0]);
    // Rows run on past row 0 above and below the horizon; the texture row
    // shown there is held at the edge (see `sky_texture_row`).
    close(classic_sky_texel([1.0, 1.5 * edge, 0.0], east), [0.0, -50.0]);
    close(classic_sky_texel([1.0, -edge, 0.0], east), [0.0, 200.0]);
    assert_eq!(classic_colormap_row(0, 0, SurfaceKind::Sky, 500.0), 0);
}

#[test]
fn a_dynamic_sky_places_the_bottom_rows_of_a_tall_texture_as_a_classic_sky() {
    let row = |slope: f32, height| {
        classic_sky_texel([1.0, slope, 0.0], [1.0, 0.0])[1]
            + dynamic_sky_offset(height)
    };
    for (height, horizon) in
        [(64, 100.0), (128, 100.0), (240, 212.0), (256, 228.0)]
    {
        assert!((row(0.0, height) - horizon).abs() < 1e-3, "{height}");
        // The top edge of a level view shows the row 128 above the bottom.
        let top = row(SKY_TOP_SLOPE, height);
        assert!((top - (horizon - 100.0)).abs() < 1e-3, "{height}");
    }
    let shader = include_str!("scene.wgsl");
    for (name, mode) in
        [("STRETCHED", SkyMode::Stretched), ("DYNAMIC", SkyMode::Dynamic)]
    {
        let constant = format!("const SKY_{name}: i32 = {};", mode as i32);
        assert!(shader.contains(&constant), "{constant}");
    }
}

#[test]
fn a_stretched_sky_spans_a_level_view_and_fades_only_when_pitched() {
    let forward = [0.6, -0.8];
    for (edges, half_height) in [([0.0, 128.0], 0.5), ([8.0, 120.0], 1.3)] {
        let row = |slope: f32| {
            let direction = [forward[0] * 5.0, slope * 5.0, forward[1] * 5.0];
            stretched_sky_row(direction, forward, edges, half_height)
        };
        for (slope, expected) in
            [(half_height, edges[0]), (0.0, 64.0), (-half_height, edges[1])]
        {
            assert!((row(slope) - expected).abs() < 1e-3, "{slope}");
        }

        let fade = |pitch| stretched_sky_fade_rows(pitch, edges, half_height);
        assert_eq!(fade(0.0), 0.0);
        for row in [edges[0] + 0.5, 64.0, edges[1] - 0.5] {
            assert_eq!(sky_cap_weight(row, edges, fade(0.0)), 0.0);
        }
        assert_eq!(fade(0.1), fade(-0.1));
        assert!(fade(0.1) > 0.0 && fade(0.1) < SKY_CAP_FADE_ROWS);
        assert_eq!(fade(50.0), SKY_CAP_FADE_ROWS);
        // Beyond an edge only the cap shows, however small the fade.
        for pitch in [0.0, 0.1, 50.0] {
            assert_eq!(sky_cap_weight(edges[0], edges, fade(pitch)), 1.0);
            assert_eq!(sky_cap_weight(edges[1], edges, fade(pitch)), 1.0);
        }
    }
}

#[test]
fn the_sky_holds_its_edge_rows_beyond_both_edges() {
    // A sky covering texture rows 8 to 119, as a short patch leaves it.
    let edges = [8.0, 120.0];
    for row in [8.0, 64.0, 119.5] {
        assert_eq!(sky_texture_row(row, edges), row);
    }
    // Nothing repeats or mirrors beyond the edges.
    for row in [7.5, -12.0, -1e6] {
        assert_eq!(sky_texture_row(row, edges), 8.0);
    }
    for row in [120.5, 150.0, 1e6] {
        assert_eq!(sky_texture_row(row, edges), 119.5);
    }
}

#[test]
fn the_sky_fades_into_its_caps_inside_both_edges() {
    let edges = [8.0, 120.0];
    // Away from both edges, the horizon included, the texture shows.
    for row in [8.0 + SKY_CAP_FADE_ROWS, 64.0, 120.0 - SKY_CAP_FADE_ROWS] {
        assert_eq!(sky_cap_weight(row, edges, SKY_CAP_FADE_ROWS), 0.0);
    }
    // Each fade is linear and ends at its edge.
    let half = SKY_CAP_FADE_ROWS / 2.0;
    for row in [8.0 + half, 120.0 - half] {
        let weight = sky_cap_weight(row, edges, SKY_CAP_FADE_ROWS);
        assert!((weight - 0.5).abs() < 1e-3, "{weight}");
    }
    for row in [8.0, 120.0, -1e6, 1e6] {
        assert_eq!(sky_cap_weight(row, edges, SKY_CAP_FADE_ROWS), 1.0);
    }
    // The shader fades over the same rows.
    let constant =
        format!("const SKY_CAP_FADE_ROWS: f32 = {SKY_CAP_FADE_ROWS:?};");
    assert!(include_str!("scene.wgsl").contains(&constant), "{constant}");
}

fn masked(edge: MaskedEdge) -> SceneVertex {
    SceneVertex { masked: Some(edge), ..vertex() }
}

#[test]
fn masked_edges_pack_floor_indices_mode_and_texture_placement() {
    let edge = MaskedEdge {
        floors: [0, 2],
        on_floor: false,
        top_offset: -8.0,
        texture_height: 128.0,
        bottom: false,
        same_floor: false,
        same_ceiling: false,
        lower_texture: true,
        upper_texture: true,
        sky_ceiling: false,
    };
    let packed = gpu_vertex(&masked(edge), 4, 2, 3).unwrap();
    assert_eq!(packed.planes, [0, 2, MODE_MASKED, NO_PLANE]);
    assert_eq!(packed.anchor, [-8.0, 1.0 / 128.0]);
    assert_eq!(packed.shade, [1, SURFACE_BRIGHT_WALL]);
    let mode = |on_floor, bottom| {
        let edge = MaskedEdge { on_floor, bottom, ..edge };
        gpu_vertex(&masked(edge), 4, 2, 3).unwrap().planes[2]
    };
    assert_eq!(mode(true, false), MODE_MASKED + 1);
    assert_eq!(mode(false, true), MODE_MASKED + 2);
    assert_eq!(mode(true, true), MODE_MASKED + 3);
    let same = MaskedEdge { same_floor: true, same_ceiling: true, ..edge };
    assert_eq!(
        gpu_vertex(&masked(same), 4, 2, 3).unwrap().planes[2],
        MODE_MASKED + 12
    );
    let bare =
        MaskedEdge { lower_texture: false, upper_texture: false, ..edge };
    assert_eq!(
        gpu_vertex(&masked(bare), 4, 2, 3).unwrap().planes[2],
        MODE_MASKED + 48
    );
}

#[test]
fn masked_edges_need_both_sectors_planes_and_a_positive_height() {
    let edge = MaskedEdge {
        floors: [0, 2],
        on_floor: true,
        top_offset: 0.0,
        texture_height: 64.0,
        bottom: true,
        same_floor: false,
        same_ceiling: false,
        lower_texture: true,
        upper_texture: true,
        sky_ceiling: false,
    };
    // The second sector's ceiling would be entry 3 of a 3-entry table.
    assert!(matches!(
        gpu_vertex(&masked(edge), 3, 2, 3),
        Err(RenderError::InvalidPlaneReference { plane: 2, planes: 3 })
    ));
    for broken in [
        MaskedEdge { texture_height: 0.0, ..edge },
        MaskedEdge { top_offset: f32::NAN, ..edge },
    ] {
        assert!(matches!(
            gpu_vertex(&masked(broken), 4, 2, 3),
            Err(RenderError::InvalidPlaneHeight)
        ));
    }
}

#[test]
fn batch_material_tables_must_match_batches_and_materials() {
    assert!(validate_batch_materials(3, 2, &[2, 0]).is_ok());
    assert!(matches!(
        validate_batch_materials(3, 2, &[2]),
        Err(RenderError::BatchMaterialCount { expected: 2, actual: 1 })
    ));
    assert!(matches!(
        validate_batch_materials(3, 2, &[0, 3]),
        Err(RenderError::InvalidSceneBatch)
    ));
}

#[test]
fn cluster_heights_follow_every_plane_the_shader_reads() {
    // Plane 2, limited by plane 5.
    assert_eq!(height_planes([2, 5, LIMIT_AT_MOST, 9]), [2, 5, 2, 5]);
    // Unlimited vertices repeat their own plane as the limit.
    assert_eq!(height_planes([2, 2, LIMIT_NONE, NO_PLANE]), [2, 2, 2, 2]);
    // A masked edge reads both floors and the ceilings after them.
    assert_eq!(height_planes([4, 6, MODE_MASKED + 3, NO_PLANE]), [4, 6, 5, 7]);
}

#[test]
fn clusters_list_the_planes_of_their_own_vertices() {
    let planes = |planes| GpuVertex { planes, ..GpuVertex::zeroed() };
    let vertices = [
        planes([0, 0, LIMIT_NONE, NO_PLANE]),
        planes([1, 0, LIMIT_AT_LEAST, NO_PLANE]),
        planes([2, 2, LIMIT_NONE, NO_PLANE]),
        planes([4, 6, MODE_MASKED, NO_PLANE]),
    ];
    let cluster = |first_index| SceneCluster {
        batch: 0,
        first_index,
        index_count: 3,
        min: [0.0; 2],
        max: [0.0; 2],
    };

    assert_eq!(
        cluster_height_planes(
            &[cluster(0), cluster(3)],
            &[0, 1, 0, 2, 3, 3],
            &vertices,
        ),
        [vec![0, 1], vec![2, 4, 5, 6, 7]]
    );
}

#[test]
fn a_masked_edge_reaches_as_far_as_its_texture_hangs() {
    let vertex = |mode, anchor| GpuVertex {
        planes: [0, 0, mode, NO_PLANE],
        anchor,
        ..GpuVertex::zeroed()
    };
    let vertices = [
        vertex(LIMIT_NONE, [500.0, 0.5]),
        vertex(MODE_MASKED, [1.0, 1.0 / 128.0]),
        vertex(MODE_MASKED + 3, [24.0, 1.0 / 16.0]),
    ];
    let cluster = |first_index| SceneCluster {
        batch: 0,
        first_index,
        index_count: 3,
        min: [0.0; 2],
        max: [0.0; 2],
    };

    assert_eq!(
        cluster_height_reach(
            &[cluster(0), cluster(3)],
            &[0, 0, 0, 1, 2, 2],
            &vertices,
        ),
        [[0.0, 0.0], [-127.0, 24.0]]
    );

    // A texture that scrolls may hang anywhere.
    let scrolled =
        vertices.map(|vertex| GpuVertex { scroll: [1, 64], ..vertex });
    let reach = cluster_height_reach(&[cluster(0)], &[1, 2, 2], &scrolled);
    assert!(reach[0][0] < -1e6 && reach[0][1] > 1e6);
}
