struct PlaneHeightTable {
    values: array<vec4<f32>, 1024>,
};

@group(0) @binding(1)
var<uniform> plane_height_table: PlaneHeightTable;

fn plane_height(index: u32) -> f32 {
    return plane_height_table.values[index / 4u][index % 4u];
}

struct SectorLightTable {
    values: array<vec4<i32>, 1024>,
};

@group(0) @binding(2)
var<uniform> sector_light_table: SectorLightTable;

fn sector_light(index: u32) -> i32 {
    return sector_light_table.values[index / 4u][index % 4u];
}

struct TextureScrollTable {
    values: array<vec4<i32>, 1024>,
};

@group(0) @binding(4)
var<uniform> texture_scroll_table: TextureScrollTable;

fn texture_scroll(entry: u32) -> vec2<i32> {
    let pair = texture_scroll_table.values[entry / 2u];
    return select(pair.xy, pair.zw, entry % 2u == 1u);
}
