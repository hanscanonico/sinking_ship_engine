// The nearest-depth pyramid (ADR 0036): mip 0 the prepass's depth as it is, each mip after it
// the nearest (reverse Z: the largest) depth of the 2x2 cells under it, an odd row or column
// left over at the edge folded into the last cell. Self-contained.

@group(0) @binding(33) var depth_src: texture_depth_2d;
@group(0) @binding(32) var mip_src: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_first(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(depth_src, vec2<i32>(fc.xy), 0), 0.0, 0.0, 0.0);
}

@fragment
fn fs_down(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let src = vec2<i32>(textureDimensions(mip_src));
    let dst = max(src / 2, vec2<i32>(1));
    let q = vec2<i32>(fc.xy);
    let p = q * 2;
    let last = src - 1;
    // The cells this one covers: two each way, three on the last row or column of an odd mip.
    let wide = select(1, 2, (src.x & 1) == 1 && q.x == dst.x - 1);
    let tall = select(1, 2, (src.y & 1) == 1 && q.y == dst.y - 1);
    var m = 0.0;
    for (var y = 0; y <= tall; y = y + 1) {
        for (var x = 0; x <= wide; x = x + 1) {
            m = max(m, textureLoad(mip_src, min(p + vec2<i32>(x, y), last), 0).r);
        }
    }
    return vec4<f32>(m, 0.0, 0.0, 0.0);
}
