// What the screen-space passes (ADR 0036) share beside screen.wgsl: history and edge-aware blur.

#import common
#import oct
#import screen

// The shading normal folded (rg), the roughness (b), 1 inside (a).
@group(0) @binding(30) var normal_tex: texture_2d<f32>;
// The history's colour, or the result of the pass before.
@group(0) @binding(31) var input_a: texture_2d<f32>;
@group(0) @binding(34) var linear_samp: sampler;
// [the pre-exposure the history was drawn with, -, -, -].
@group(0) @binding(35) var<storage, read> history_exposure: array<f32, 4>;
struct PassU {
    // A blur's direction (xy) and stride (z).
    a: vec4<f32>,
};
@group(0) @binding(36) var<uniform> pass_u: PassU;

// Share of its distance a point may lie off the history before it shows something else.
const HISTORY_TOLERANCE: f32 = 0.12;
// Pre-exposed: a sun disc mirrored in a pane is not spread over a floor's reflection.
const HISTORY_MOST: f32 = 64.0;
// Share of the centre's depth two blur taps may lie apart and still mix.
const BLUR_DEPTH: f32 = 0.04;

#import fullscreen

fn ss_normal(px: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(ss.size.xy);
    return oct_decode(textureLoad(normal_tex, clamp(px, vec2<i32>(0), size - 1), 0).rg);
}

// At this frame's exposure (rgb) and trust (a): 0 off screen or at another depth than `at`.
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
    // Scaled, not clipped a channel at a time: a warm lamp's glass stays warm.
    let seen = h.rgb * ratio;
    let bright = max(seen.r, max(seen.g, seen.b));
    return vec4<f32>(seen * min(1.0, HISTORY_MOST / max(bright, 1e-6)), sure);
}

// Five half-size taps weighed by Gaussian, depth and (with `normals`) normal: no edge bleeds.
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
