// Temporal anti-aliasing (taa.rs, ADR 0037): what the resolve (taa.wgsl) and the finishing
// pass (taa_finish.wgsl) share.
//
// The resolve reprojects last frame's picture by each pixel's motion (the depth prepass's, or
// the camera's worked out from the depth where the prepass drew nothing), clips it to the
// spread of the new frame's colours round the pixel in YCoCg, and blends the new frame in.
// Colours are blended compressed (c / (1 + c)), so one bright pixel does not flicker the rest.
// The history keeps the log2 of the exposure it was taken at in its alpha, and is brought to
// this frame's exposure before it is used.
//
// The finishing pass sharpens the resolved picture (contrast-adaptive sharpening) and, when
// asked, blurs it along the camera's motion or by its depth, into the HDR target.

struct Taa {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    jitter: vec4<f32>,      // xy this frame's jitter (px, y down), z still sample + 1 (0 live), w 1 drop the history
    screen: vec4<f32>,      // w, h, 1/w, 1/h
    blend: vec4<f32>,       // x history kept, y a sea pixel's, z reactive drop, w a moving pixel's
    finish: vec4<f32>,      // x sharpen, y motion blur shutter, z focus (m, 0 off), w most blur (px)
    flags: vec4<f32>,       // x the sea is drawn, y clip sigma, z motion (px) of least history, w near plane (m)
};

// What a velocity texel holds where the prepass drew nothing (taa.rs's NO_VELOCITY).
const NO_VELOCITY: f32 = 30000.0;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: Out;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

fn max3(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

// A colour compressed into [0, 1) and back: what is blended and clipped.
fn compress(c: vec3<f32>) -> vec3<f32> {
    return c / (1.0 + max3(c));
}
fn expand(c: vec3<f32>) -> vec3<f32> {
    return c / max(1.0 - max3(c), 1e-4);
}

fn to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}
fn from_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}
