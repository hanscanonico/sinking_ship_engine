// Skinned depth-only pass for one shadow cascade.

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> light_vp: mat4x4<f32>;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(1) @binding(0) var<storage, read> palette: array<mat4x4<f32>>;

@vertex
fn vs(@location(0) pos: vec3<f32>, @location(4) joints: vec4<u32>, @location(5) weights: vec4<f32>,
      @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let inst = instances[ii];
    let base = u32(inst.normal[3].x);
    let skin = palette[base + joints.x] * weights.x + palette[base + joints.y] * weights.y
        + palette[base + joints.z] * weights.z + palette[base + joints.w] * weights.w;
    return light_vp * inst.model * skin * vec4<f32>(pos, 1.0);
}
