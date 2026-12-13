#import common

// 64 px square (noise.rs): turns the shadows' sample discs from pixel to pixel.
@group(0) @binding(32) var blue_noise: texture_2d<f32>;

// Light fades out over this much of the geometric cosine instead of cutting off.
const TERMINATOR_SOFT: f32 = 0.08;

// By the geometric normal, whatever the normal map says.
fn terminator(geo_nl: f32) -> f32 {
    return smoothstep(0.0, TERMINATOR_SOFT, geo_nl);
}

fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}
fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = nl * sqrt(nv * nv * (1.0 - a2) + a2);
    let gl = nv * sqrt(nl * nl * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}
// Base saturated: `vh` rounds past 1 and DXC's `pow` of a negative base is NaN (ADR 0053).
fn f_schlick(f0: vec3<f32>, vh: f32) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(saturate(1.0 - vh), 5.0);
}
