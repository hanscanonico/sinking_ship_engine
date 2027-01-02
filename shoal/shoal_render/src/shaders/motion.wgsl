// Motion for TAA (taa.rs, ADR 0037): the prepass writes each pixel's unjittered velocity.

struct Motion {
    view_proj: mat4x4<f32>,       // unjittered
    prev_view_proj: mat4x4<f32>,  // unjittered
    sea_went: vec4<f32>,          // xz metres the sea went by since the last frame
};
@group(0) @binding(30) var<uniform> motion: Motion;
// The current model for an instance new this frame or not drawn in the prepass.
@group(0) @binding(31) var<storage, read> prev_models: array<mat4x4<f32>>;

// Keeps whatever was added to `world` beyond its model (a wire's widening).
fn prev_world_of(world: vec3<f32>, here: vec3<f32>, model: mat4x4<f32>, ii: u32) -> vec3<f32> {
    let p = vec4<f32>(here, 1.0);
    return world + (prev_models[ii] * p - model * p).xyz;
}

// Where it was minus where it is, in UV (taa.rs's `velocity_uv`).
fn velocity_of(now: vec4<f32>, was: vec4<f32>) -> vec2<f32> {
    return (was.xy / was.w - now.xy / now.w) * vec2<f32>(0.5, -0.5);
}
