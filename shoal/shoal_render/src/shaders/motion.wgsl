// Motion for temporal anti-aliasing (taa.rs, ADR 0037), with pbr.wgsl: the vertex stages carry
// each point's place this frame and last, both unjittered, and the depth prepass writes the
// difference as the pixel's velocity. Motion blur and any pass that reprojects last frame (as
// screen-space reflections may) read it too.

struct Motion {
    view_proj: mat4x4<f32>,       // this frame's, unjittered
    prev_view_proj: mat4x4<f32>,  // last frame's, unjittered
};
@group(0) @binding(30) var<uniform> motion: Motion;
// Each instance's model matrix last frame, by instance index: its current one when it is new
// this frame (a pass's instances that the prepass does not draw hold their current one).
@group(0) @binding(31) var<storage, read> prev_models: array<mat4x4<f32>>;

// Where a point that is at `world` now was last frame, by its instance's last model: `here`
// the point in the instance's own space, `model` its model now. Moved as the instance moved,
// whatever was added to `world` beyond its model (a wire's widening).
fn prev_world_of(world: vec3<f32>, here: vec3<f32>, model: mat4x4<f32>, ii: u32) -> vec3<f32> {
    let p = vec4<f32>(here, 1.0);
    return world + (prev_models[ii] * p - model * p).xyz;
}

// A pixel's velocity from its point's unjittered clip positions now and last frame: where it was
// minus where it is, in UV (taa.rs's `velocity_uv`).
fn velocity_of(now: vec4<f32>, was: vec4<f32>) -> vec2<f32> {
    return (was.xy / was.w - now.xy / now.w) * vec2<f32>(0.5, -0.5);
}
