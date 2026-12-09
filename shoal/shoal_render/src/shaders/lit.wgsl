// What lighting a face shares wherever its light comes from: the GGX pieces, the soft
// terminator, and the blue noise that turns the shadows' sample discs.

#import common

// A tile of blue noise (noise.rs), 64 px square, a rank in [0, 1) per pixel: what turns the
// shadows' sample discs from pixel to pixel.
@group(0) @binding(32) var blue_noise: texture_2d<f32>;

// A face turned from a light this far (the cosine of its own normal to the light) gets none of
// it: the light fades out over the last of it instead of cutting off.
const TERMINATOR_SOFT: f32 = 0.08;

// How much of a light a face gets for its own normal's cosine to the light, whatever its
// normal map says.
fn terminator(geo_nl: f32) -> f32 {
    return smoothstep(0.0, TERMINATOR_SOFT, geo_nl);
}

// GGX pieces.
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
// Its base held in [0, 1]: `vh` rounds past 1 for a light at the eye, and DXC's `pow` of a
// negative base is NaN (ADR 0053), which spread as rings round the eye fill.
fn f_schlick(f0: vec3<f32>, vh: f32) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(saturate(1.0 - vh), 5.0);
}
