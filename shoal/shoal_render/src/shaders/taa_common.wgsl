// What TAA's resolve (taa.wgsl) and finishing pass (taa_finish.wgsl) share (taa.rs, ADR 0037).
// Colours are blended compressed (c / (1 + c)) so one bright pixel doesn't flicker the rest; the
// history keeps its exposure's log2 in alpha and is brought to this frame's before use.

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

#import fullscreen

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
