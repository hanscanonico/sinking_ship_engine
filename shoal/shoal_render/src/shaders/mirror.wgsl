// Flat mirrors' pictures (ADR 0189, mirror.rs).

#import probe

struct MirrorU {
    // The eye its picture was drawn by.
    view_proj: mat4x4<f32>,
    // Its normal, and minus its normal's dot with a point of it.
    plane: vec4<f32>,
    // x: 1 with a picture drawn; yz: the share of the texture it fills.
    on: vec4<f32>,
};
struct MirrorsU {
    slot: array<MirrorU, 4>,
};
@group(0) @binding(38) var mirror_tex: texture_2d_array<f32>;
@group(0) @binding(39) var<uniform> mirrors: MirrorsU;

// Metres off its plane a face still is its glass.
const MIRROR_ON: f32 = 0.03;
const MIRROR_TURNED: f32 = 0.995;
const MIRROR_SMOOTH: f32 = 0.12;

// A smooth face on a mirror's plane (rgb absolute, a 1); in another's picture, its own.
fn mirror_seen(world: vec3<f32>, n: vec3<f32>, rough: f32) -> vec4<f32> {
    if (rough > MIRROR_SMOOTH) {
        return vec4<f32>(0.0);
    }
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (mirrors.slot[k].on.x < 0.5) {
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
    return vec4<f32>(0.0);
}
