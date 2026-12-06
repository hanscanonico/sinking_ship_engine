// The sea's cascades' mips (ADR 0033): each level made from the one above it, so the sea
// drawn far off or at a grazing view takes its waves' mean over the pixel instead of aliasing.

@group(0) @binding(0) var disp_src: texture_2d_array<f32>;
@group(0) @binding(1) var deriv_src: texture_2d_array<f32>;
@group(0) @binding(2) var disp_dst: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(3) var deriv_dst: texture_storage_2d_array<rgba16float, write>;

// A mip level, each texel the mean of the four under it in the level above.
@compute @workgroup_size(8, 8, 1)
fn downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(disp_dst);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let c = i32(id.z);
    let p = vec2<i32>(id.xy) * 2;
    var d = vec4<f32>(0.0);
    var s = vec4<f32>(0.0);
    for (var k = 0; k < 4; k = k + 1) {
        let q = p + vec2<i32>(k & 1, k >> 1u);
        d += textureLoad(disp_src, q, c, 0);
        s += textureLoad(deriv_src, q, c, 0);
    }
    textureStore(disp_dst, vec2<i32>(id.xy), c, d * 0.25);
    textureStore(deriv_dst, vec2<i32>(id.xy), c, s * 0.25);
}
