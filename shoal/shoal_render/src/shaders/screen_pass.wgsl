// What the screen-space passes (ADR 0036) read beside screen.wgsl: the prepass's normals and
// roughness, the pass's input, the history's exposure and the pass's own numbers; a fullscreen
// triangle, the history read back into this frame, and the edge-aware blur the passes denoise
// with. Appended after common.wgsl and screen.wgsl.

// The prepass's normal target: the shading normal folded (rg), the roughness (b), 1 inside (a).
@group(0) @binding(30) var normal_tex: texture_2d<f32>;
// The pass's input: the history's colour, or the result of the pass before.
@group(0) @binding(31) var input_a: texture_2d<f32>;
@group(0) @binding(34) var linear_samp: sampler;
// [the pre-exposure the history was drawn with, -, -, -].
@group(0) @binding(35) var<storage, read> history_exposure: array<f32, 4>;
struct PassU {
    // A blur's direction (xy) and stride (z).
    a: vec4<f32>,
};
@group(0) @binding(36) var<uniform> pass_u: PassU;

// How far, as a share of its distance, a point may lie from what the history holds at its
// place before the history is taken to show something else there (a cut, an opening).
const HISTORY_TOLERANCE: f32 = 0.12;
// The brightest the history is read at, pre-exposed: a sun disc mirrored in a pane is not
// spread over a floor's reflection.
const HISTORY_MOST: f32 = 64.0;
// How far apart in depth, as a share of the centre's, two taps of a blur may lie and still mix.
const BLUR_DEPTH: f32 = 0.04;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// The shading normal the prepass left at a full-size pixel (world).
fn ss_normal(px: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(ss.size.xy);
    return oct_decode(textureLoad(normal_tex, clamp(px, vec2<i32>(0), size - 1), 0).rg);
}

// What the last frame showed at the point `at` of the world, as this frame's exposure would
// show it (rgb), and how far to believe it (a): 0 off its screen or where it held something
// nearer or further than `at`. `mip` the history's mip (a cone's blur).
fn ss_history(at: vec3<f32>, mip: f32) -> vec4<f32> {
    if (ss.prev_eye.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let prev = ss_prev_uv(at);
    if (prev.z < 0.5) {
        return vec4<f32>(0.0);
    }
    let h = textureSampleLevel(input_a, linear_samp, prev.xy, mip);
    let expect = max(distance(at, ss.prev_eye.xyz), 1e-3);
    let off = abs(h.a - expect) / expect;
    let sure = 1.0 - smoothstep(0.5 * HISTORY_TOLERANCE, HISTORY_TOLERANCE, off);
    let ratio = exposure_state[0] / max(history_exposure[0], 1e-20);
    return vec4<f32>(min(h.rgb * ratio, vec3<f32>(HISTORY_MOST)), sure);
}

// The pass's input (half size) blurred along `dir` over five taps `stride` half pixels apart,
// each weighed by a Gaussian, by how near its depth lies to the centre's and, with `normals`, by
// how little its normal turns from the centre's: noise taken out without bleeding over edges.
fn ss_blur(fc: vec4<f32>, dir: vec2<i32>, stride: i32, normals: bool) -> vec4<f32> {
    let q = vec2<i32>(fc.xy);
    let last = vec2<i32>(ss.size.zw) - 1;
    let dc = ss_depth(q * 2);
    if (dc <= 0.0) {
        return textureLoad(input_a, q, 0);
    }
    let zc = ss_view_depth(dc);
    let nc = ss_normal(q * 2);
    var sum = vec4<f32>(0.0);
    var wsum = 0.0;
    for (var k = -2; k <= 2; k = k + 1) {
        let t = clamp(q + dir * (k * stride), vec2<i32>(0), last);
        let zt = ss_view_depth(ss_depth(t * 2));
        var w = exp(-f32(k * k) / 4.5) * max(0.0, 1.0 - abs(zt - zc) / (BLUR_DEPTH * zc));
        if (normals) {
            let c = max(dot(ss_normal(t * 2), nc), 0.0);
            let c2 = c * c;
            let c4 = c2 * c2;
            w *= c4 * c4;
        }
        sum += textureLoad(input_a, t, 0) * w;
        wsum += w;
    }
    return sum / max(wsum, 1e-5);
}
