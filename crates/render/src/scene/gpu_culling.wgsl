// Writes an indexed indirect draw for every scene cluster that may be in
// view, packed from the start of its batch's region, and counts them.

struct Cluster {
    min: vec3<f32>,
    first_index: u32,
    max: vec3<f32>,
    index_count: u32,
    batch: u32,
    // First cluster of the batch, where its draws start.
    batch_start: u32,
};

// Side, top, bottom and near planes, facing inwards.
@group(0) @binding(0)
var<uniform> planes: array<vec4<f32>, 5>;

@group(0) @binding(1)
var<storage, read> clusters: array<Cluster>;

// Five words per draw, as `DrawIndexedIndirectArgs`.
@group(0) @binding(2)
var<storage, read_write> draws: array<u32>;

// Draws per batch, cleared every frame.
@group(0) @binding(3)
var<storage, read_write> counts: array<atomic<u32>>;

fn may_see(cluster: Cluster) -> bool {
    for (var index = 0u; index < 5u; index += 1u) {
        let plane = planes[index];
        let corner = select(cluster.min, cluster.max, plane.xyz >= vec3(0.0));
        if dot(plane.xyz, corner) + plane.w < 0.0 {
            return false;
        }
    }
    return true;
}

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&clusters) {
        return;
    }
    let cluster = clusters[id.x];
    if !may_see(cluster) {
        return;
    }
    let draw = cluster.batch_start + atomicAdd(&counts[cluster.batch], 1u);
    draws[draw * 5u] = cluster.index_count;
    draws[draw * 5u + 1u] = 1u;
    draws[draw * 5u + 2u] = cluster.first_index;
    draws[draw * 5u + 3u] = 0u;
    draws[draw * 5u + 4u] = 0u;
}
