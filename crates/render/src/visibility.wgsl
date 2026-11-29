// Reduces a surface-ID target to a bitset of visible surface IDs.

// Must match `NO_SURFACE` in visibility.rs.
const NO_SURFACE: u32 = 0xffffffffu;

@group(0) @binding(0)
var surface_ids: texture_2d<u32>;

@group(0) @binding(1)
var<storage, read_write> visible: array<atomic<u32>>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(surface_ids);
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let surface = textureLoad(surface_ids, id.xy, 0).r;
    let word = surface / 32u;
    if surface == NO_SURFACE || word >= arrayLength(&visible) {
        return;
    }
    let bit = 1u << (surface % 32u);
    // Most pixels repeat a surface already recorded; reading first avoids
    // contended atomic writes.
    if (atomicLoad(&visible[word]) & bit) == 0u {
        atomicOr(&visible[word], bit);
    }
}
