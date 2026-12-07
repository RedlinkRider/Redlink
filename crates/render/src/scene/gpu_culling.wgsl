// Writes indexed indirect draws for the scene clusters whose bounds may be
// in view. Compacting packs each batch's visible draws from the start of its
// region and counts them; otherwise every cluster keeps its own draw, empty
// when out of view.
//
// With occlusion, `cull_first` draws the clusters visible last frame. After
// their depth is reduced to hierarchical depth, `cull_second` tests every cluster in
// view against it, records which are visible, and draws those the first
// phase did not.

struct Cluster {
    min: vec3<f32>,
    first_index: u32,
    max: vec3<f32>,
    index_count: u32,
    batch: u32,
    // First cluster of the batch, where its draws start.
    batch_start: u32,
};

// Must match `CullingView` in gpu_culling.rs.
struct View {
    // Side, top, bottom and near planes, facing inwards.
    planes: array<vec4<f32>, 5>,
    cluster_count: u32,
    compact: u32,
    // Number of hierarchical depth levels.
    levels: u32,
    view_projection: mat4x4<f32>,
    // Scene viewport in depth pixels: x, y, width, height.
    viewport: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> view: View;

@group(0) @binding(1)
var<storage, read> clusters: array<Cluster>;

// Five words per cluster, as `DrawIndexedIndirectArgs`.
@group(0) @binding(2)
var<storage, read_write> draws: array<u32>;

// Visible draws per batch when compacting, cleared every frame.
@group(0) @binding(3)
var<storage, read_write> counts: array<atomic<u32>>;

// Whether each cluster was visible when last tested for occlusion.
@group(1) @binding(0)
var<storage, read_write> visible: array<u32>;

// Farthest depth per texel; level 0 covers 2 by 2 depth pixels.
@group(1) @binding(1)
var hierarchy: texture_2d<f32>;

fn may_see(cluster: Cluster) -> bool {
    for (var plane = 0u; plane < 5u; plane += 1u) {
        let normal = view.planes[plane].xyz;
        let corner = select(cluster.min, cluster.max, normal >= vec3(0.0));
        if dot(normal, corner) + view.planes[plane].w < 0.0 {
            return false;
        }
    }
    return true;
}

fn write_draw(slot: u32, cluster: Cluster, index_count: u32) {
    let base = slot * 5u;
    draws[base] = index_count;
    draws[base + 1u] = 1u;
    draws[base + 2u] = cluster.first_index;
    draws[base + 3u] = 0u;
    draws[base + 4u] = 0u;
}

fn append_draw(cluster: Cluster) {
    let slot = cluster.batch_start + atomicAdd(&counts[cluster.batch], 1u);
    write_draw(slot, cluster, cluster.index_count);
}

// Whether depth already drawn hides the whole of `cluster`'s box.
fn occluded(cluster: Cluster) -> bool {
    var low = vec2(1.0);
    var high = vec2(-1.0);
    var nearest = 1.0;
    for (var corner = 0u; corner < 8u; corner += 1u) {
        let point = select(
            cluster.min,
            cluster.max,
            vec3((corner & 1u) != 0u, (corner & 2u) != 0u, (corner & 4u) != 0u),
        );
        let clip = view.view_projection * vec4(point, 1.0);
        // A corner at or behind the near plane: treat as visible.
        if clip.w <= 1.0 {
            return false;
        }
        let ndc = clip.xyz / clip.w;
        low = min(low, ndc.xy);
        high = max(high, ndc.xy);
        nearest = min(nearest, ndc.z);
    }
    low = clamp(low, vec2(-1.0), vec2(1.0));
    high = clamp(high, vec2(-1.0), vec2(1.0));
    // Pixel rows grow downwards, so the top edge comes from `high.y`.
    let origin = view.viewport.xy;
    let extent = view.viewport.zw;
    let first = (origin + vec2(low.x * 0.5 + 0.5, 0.5 - high.y * 0.5) * extent) * 0.5;
    let last = (origin + vec2(high.x * 0.5 + 0.5, 0.5 - low.y * 0.5) * extent) * 0.5;
    let span = max(last.x - first.x, last.y - first.y);
    // The level where the box spans at most two texels each way.
    let level = min(u32(ceil(log2(max(span, 1.0)))), view.levels - 1u);
    let size = vec2<i32>(textureDimensions(hierarchy, level)) - 1;
    let scale = exp2(-f32(level));
    let start = clamp(vec2<i32>(floor(first * scale)), vec2(0), size);
    let end = clamp(vec2<i32>(floor(last * scale)), vec2(0), size);
    let farthest = max(
        max(
            textureLoad(hierarchy, start, level).x,
            textureLoad(hierarchy, vec2(end.x, start.y), level).x,
        ),
        max(
            textureLoad(hierarchy, vec2(start.x, end.y), level).x,
            textureLoad(hierarchy, end, level).x,
        ),
    );
    return nearest > farthest;
}

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= view.cluster_count {
        return;
    }
    let cluster = clusters[index];
    let in_view = may_see(cluster);
    if view.compact != 0u {
        if in_view {
            append_draw(cluster);
        }
        return;
    }
    write_draw(index, cluster, select(0u, cluster.index_count, in_view));
}

@compute @workgroup_size(64)
fn cull_first(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= view.cluster_count {
        return;
    }
    let cluster = clusters[index];
    if visible[index] != 0u && may_see(cluster) {
        append_draw(cluster);
    }
}

@compute @workgroup_size(64)
fn cull_second(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= view.cluster_count {
        return;
    }
    let cluster = clusters[index];
    let in_view = may_see(cluster);
    let drawn = visible[index] != 0u && in_view;
    let now_visible = in_view && !occluded(cluster);
    visible[index] = u32(now_visible);
    if now_visible && !drawn {
        append_draw(cluster);
    }
}
