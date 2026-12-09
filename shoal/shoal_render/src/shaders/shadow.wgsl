// Depth-only pass for one shadow cascade.

#import instances
@group(0) @binding(0) var<uniform> light_vp: mat4x4<f32>;

@vertex
fn vs(@location(0) pos: vec3<f32>, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    return light_vp * instances[ii].model * vec4<f32>(pos, 1.0);
}
