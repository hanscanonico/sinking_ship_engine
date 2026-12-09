// The room probe (ADR 0036, probe.rs): its capture, its box, and its reflection as the lit
// passes read it.

#import common

struct ProbeU {
    box_min: vec4<f32>,   // w = 1 when a probe is set and captured
    box_max: vec4<f32>,   // w = mip count
    capture: vec4<f32>,   // xyz where it was captured from, w = fade distance (m)
};
@group(0) @binding(12) var probe_tex: texture_cube<f32>;
@group(0) @binding(13) var<uniform> probe: ProbeU;
@group(0) @binding(14) var probe_sampler: sampler;

// The room probe along reflection `r` from `world`, projected onto its box (rgb), and its
// weight (a): 0 outside the box or with no probe, rising to 1 within the fade distance.
fn probe_reflection(world: vec3<f32>, r: vec3<f32>, rough: f32) -> vec4<f32> {
    if (probe.box_min.w < 0.5 || capturing()) { return vec4<f32>(0.0); }
    let lo = world - probe.box_min.xyz;
    let hi = probe.box_max.xyz - world;
    let edge = min(min(min(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
    if (edge <= 0.0) { return vec4<f32>(0.0); }
    let w = clamp(edge / probe.capture.w, 0.0, 1.0);
    let rs = select(r, vec3<f32>(1e-5), abs(r) < vec3<f32>(1e-5));
    let t_hi = (probe.box_max.xyz - world) / rs;
    let t_lo = (probe.box_min.xyz - world) / rs;
    let tf = max(t_hi, t_lo);
    let t = min(min(tf.x, tf.y), tf.z);
    let d = world + r * t - probe.capture.xyz;
    // The capture is the world mirrored in Z (probe.rs, FACES).
    let lod = rough * (probe.box_max.w - 1.0);
    let c = textureSampleLevel(probe_tex, probe_sampler, vec3<f32>(d.x, d.y, -d.z), lod).rgb;
    return vec4<f32>(c, w);
}
