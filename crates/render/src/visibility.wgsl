// Reduces a surface-ID target to a bitset of visible surface IDs.

// Must match `NO_SURFACE` in visibility.rs.
const NO_SURFACE: u32 = 0xffffffffu;
// Must match `SAMPLE_ROWS` in visibility.rs.
const SAMPLE_ROWS: u32 = 240u;

@group(0) @binding(0)
var surface_ids: texture_2d<u32>;

@group(0) @binding(1)
var<storage, read_write> visible: array<atomic<u32>>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    // Sample a grid about as fine as the classic 200-line screen rather
    // than every pixel; see `sample_stride` in visibility.rs.
    let size = textureDimensions(surface_ids);
    let pixel = id.xy * max(size.y / SAMPLE_ROWS, 1u);
    if pixel.x >= size.x || pixel.y >= size.y {
        return;
    }
    let surface = textureLoad(surface_ids, pixel, 0).r;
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
