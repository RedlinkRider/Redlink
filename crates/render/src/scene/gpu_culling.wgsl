// Switches on the indexed indirect draw of every scene cluster that may be in
// view, and off all others.

struct Cluster {
    min: vec3<f32>,
    max: vec3<f32>,
};

// Side, top, bottom and near planes, facing inwards.
@group(0) @binding(0)
var<uniform> planes: array<vec4<f32>, 5>;

@group(0) @binding(1)
var<storage, read> clusters: array<Cluster>;

// Five words per cluster, as `DrawIndexedIndirectArgs`.
@group(0) @binding(2)
var<storage, read_write> draws: array<u32>;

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
    // The second word is the instance count.
    draws[id.x * 5u + 1u] = u32(may_see(clusters[id.x]));
}
