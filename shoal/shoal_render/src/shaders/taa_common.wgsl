// Shared by TAA's resolve and finish (taa.rs, ADR 0037); history keeps its exposure's log2 in a.

struct Taa {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    jitter: vec4<f32>,      // xy jitter (px, y down), z still sample+1 (0 live), w 1 = no history
    screen: vec4<f32>,      // w, h, 1/w, 1/h
    blend: vec4<f32>,       // x history kept, y a sea pixel's, z reactive drop, w a moving pixel's
    finish: vec4<f32>,      // x sharpen, y the shutter's share, z its tile's side, w its longest streak (px)
    flags: vec4<f32>,       // x sea on (-1 from in it), y clip sigma, z least-history motion (px), w near plane (m)
    went: vec4<f32>,        // xz metres the sea went by since the last frame, y its level, w how near it is sea (m)
};

// Where the prepass drew nothing (taa.rs's NO_VELOCITY).
const NO_VELOCITY: f32 = 30000.0;

#import fullscreen

fn max3(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

// Blended and clipped compressed into [0, 1), so one bright pixel doesn't flicker the rest.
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
