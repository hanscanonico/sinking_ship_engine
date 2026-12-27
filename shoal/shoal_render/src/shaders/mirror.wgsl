// Flat mirrors' pictures (ADR 0189, mirror.rs).

#import probe

struct MirrorU {
    // The eye its picture was drawn by.
    view_proj: mat4x4<f32>,
    // Its normal, and minus its normal's dot with a point of it.
    plane: vec4<f32>,
    // x: 1 with a picture drawn; yz: the share of the texture it fills; w: 1 for a window's.
    on: vec4<f32>,
};
struct MirrorsU {
    slot: array<MirrorU, 4>,
    // x: in a mirror's picture, one more than its slot, 0 in the frame; y: 1 where none is ever drawn.
    now: vec4<f32>,
};
@group(0) @binding(38) var mirror_tex: texture_2d_array<f32>;
@group(0) @binding(39) var<uniform> mirrors: MirrorsU;

// Metres off its plane a face still is its glass.
const MIRROR_ON: f32 = 0.03;
const MIRROR_TURNED: f32 = 0.995;
const MIRROR_SMOOTH: f32 = 0.12;
// Metres along its mirrored ray a glass with no picture is taken to show; half if that is unseen.
const MIRROR_TAP: f32 = 5.0;

// Metres off its picture's plane a pane still is one of it, set in a hull that curves.
const PANE_ON: f32 = 0.3;
const PANE_TURNED: f32 = 0.97;
// Metres past a pane its picture is taken to show, for the glass's waves and an eye that moved on.
const PANE_PAST: f32 = 8.0;

// What lies past a window's pane along `d` (rgb absolute, a 1), where a picture of it is drawn.
fn open_air_seen(world: vec3<f32>, n: vec3<f32>, d: vec3<f32>) -> vec4<f32> {
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (mirrors.slot[k].on.x < 0.5 || mirrors.slot[k].on.w < 0.5) {
            continue;
        }
        let plane = mirrors.slot[k].plane;
        if (abs(dot(plane.xyz, world) + plane.w) > PANE_ON || dot(n, plane.xyz) < PANE_TURNED) {
            continue;
        }
        let c = mirrors.slot[k].view_proj * vec4<f32>(world + d * PANE_PAST, 1.0);
        let uv = c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5;
        if (c.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
            continue;
        }
        let shown = textureSampleLevel(mirror_tex, probe_sampler, uv * mirrors.slot[k].on.yz, k, 0.0).rgb;
        // Black: outside the panes its picture was drawn through.
        if (any(shown > vec3<f32>(0.0))) {
            return vec4<f32>(shown, 1.0);
        }
    }
    return vec4<f32>(0.0);
}

// A smooth face on a mirror's plane (rgb absolute, a 1); in another's picture, its own.
fn mirror_seen(world: vec3<f32>, n: vec3<f32>, r: vec3<f32>, rough: f32) -> vec4<f32> {
    if (rough > MIRROR_SMOOTH) {
        return vec4<f32>(0.0);
    }
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (mirrors.slot[k].on.x < 0.5 || mirrors.slot[k].on.w > 0.5) {
            continue;
        }
        let plane = mirrors.slot[k].plane;
        let off = dot(plane.xyz, world) + plane.w;
        if (abs(off) > MIRROR_ON || dot(n, plane.xyz) < MIRROR_TURNED) {
            continue;
        }
        let c = mirrors.slot[k].view_proj * vec4<f32>(world, 1.0);
        let uv = c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5;
        // Glass its picture was not cut to keeps the screen's echo.
        if (c.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
            continue;
        }
        let at = uv * mirrors.slot[k].on.yz;
        return vec4<f32>(textureSampleLevel(mirror_tex, probe_sampler, at, k, 0.0).rgb, 1.0);
    }
    // A glass seen in a mirror, with no picture of its own: the room as that mirror last showed it.
    let k = u32(max(mirrors.now.x, 1.0)) - 1u;
    if (mirrors.now.x < 0.5 || mirrors.slot[k].on.x < 0.5 || mirrors.slot[k].on.w > 0.5) {
        return vec4<f32>(0.0);
    }
    for (var t = 0u; t < 2u; t = t + 1u) {
        let c = mirrors.slot[k].view_proj * vec4<f32>(world + r * (MIRROR_TAP / f32(t + 1u)), 1.0);
        let uv = c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5;
        if (c.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
            continue;
        }
        let shown = textureSampleLevel(mirror_tex, probe_sampler, uv * mirrors.slot[k].on.yz, k, 0.0).rgb;
        // Black: outside the glass its picture was drawn through.
        if (any(shown > vec3<f32>(0.0))) {
            return vec4<f32>(shown, 1.0);
        }
    }
    return vec4<f32>(0.0);
}
