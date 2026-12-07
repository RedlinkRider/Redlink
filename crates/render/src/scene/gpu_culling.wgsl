// Writes one indexed indirect draw per scene cluster: the whole cluster
// when its bounds may be in view, nothing otherwise.

struct Cluster {
    min: vec3<f32>,
    first_index: u32,
    max: vec3<f32>,
    index_count: u32,
};

// Must match `CullingView` in gpu_culling.rs.
struct View {
    // Side, top, bottom and near planes, facing inwards.
    planes: array<vec4<f32>, 5>,
    cluster_count: u32,
};

@group(0) @binding(0)
var<uniform> view: View;

@group(0) @binding(1)
var<storage, read> clusters: array<Cluster>;

// Five words per cluster, as `DrawIndexedIndirectArgs`.
@group(0) @binding(2)
var<storage, read_write> draws: array<u32>;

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

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= view.cluster_count {
        return;
    }
    let cluster = clusters[index];
    let base = index * 5u;
    draws[base] = select(0u, cluster.index_count, may_see(cluster));
    draws[base + 1u] = 1u;
    draws[base + 2u] = cluster.first_index;
    draws[base + 3u] = 0u;
    draws[base + 4u] = 0u;
}
