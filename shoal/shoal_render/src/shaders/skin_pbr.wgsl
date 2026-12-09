// Skinned variant of the PBR vertex stage: joints from a palette, offset per instance.
// The instance's normal matrix is unused for skinned draws; its 4th column holds the
// palette offset (x) instead. Last frame's palette (`prev_palette`, at the same offset) and
// model (motion.wgsl's `prev_models`) place the point where it was, for its motion.

#import pbr
#import common
#import instances
#import material
#import motion

@group(2) @binding(0) var<storage, read> palette: array<mat4x4<f32>>;
@group(2) @binding(1) var<storage, read> prev_palette: array<mat4x4<f32>>;

struct SkinIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
};

@vertex
fn vs_skinned(v: SkinIn, @builtin(instance_index) ii: u32) -> VsOut {
    let inst = instances[ii];
    let base = u32(inst.normal[3].x);
    let skin = palette[base + v.joints.x] * v.weights.x
        + palette[base + v.joints.y] * v.weights.y
        + palette[base + v.joints.z] * v.weights.z
        + palette[base + v.joints.w] * v.weights.w;
    let was_skin = prev_palette[base + v.joints.x] * v.weights.x
        + prev_palette[base + v.joints.y] * v.weights.y
        + prev_palette[base + v.joints.z] * v.weights.z
        + prev_palette[base + v.joints.w] * v.weights.w;
    let m = inst.model * skin;
    let world = m * vec4<f32>(v.pos, 1.0);
    var o: VsOut;
    o.clip = g.view_proj * world;
    o.world = world.xyz;
    o.now = motion.view_proj * world;
    o.was = motion.prev_view_proj * (prev_models[ii] * (was_skin * vec4<f32>(v.pos, 1.0)));
    o.normal = normalize((m * vec4<f32>(v.normal, 0.0)).xyz);
    o.tangent = vec4<f32>(normalize((m * vec4<f32>(v.tangent.xyz, 0.0)).xyz), v.tangent.w);
    o.uv = v.uv * mat.uv_xform.xy + mat.uv_xform.zw;
    o.view_z = -(g.view * world).z;
    o.layers = u32(inst.normal[3].y);
    return o;
}
