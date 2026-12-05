// Depth-only pass for one shadow cascade.

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> light_vp: mat4x4<f32>;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;

@vertex
fn vs(@location(0) pos: vec3<f32>, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    return light_vp * instances[ii].model * vec4<f32>(pos, 1.0);
}
