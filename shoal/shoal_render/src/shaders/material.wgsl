// A material as the lit passes read it (`GpuMaterial`, material.rs): its uniform and its
// textures, group 1.

struct Material {
    base_color: vec4<f32>,
    emissive: vec4<f32>,          // rgb, w = alpha cutoff (0 = opaque)
    params: vec4<f32>,            // metallic, roughness, normal scale, occlusion strength
    uv_xform: vec4<f32>,          // scale xy, offset zw
    // Riveted plate over it (plating.wgsl, ADR 0026): strake, seam, rows, rivet; length,
    // frame, relief, weather; grime rgb, tide. A strake of 0 is none. A negative strake is ice
    // (ice.wgsl, ADR 0031): -grain, relief, blue, glaze; band, wet, through, snow; deep rgb.
    plate: vec4<f32>,
    plate_run: vec4<f32>,
    grime: vec4<f32>,
    // Seen through (clear.wgsl, ADR 0028): absorb rgb, kind (0 opaque, 1 glass, 2 water);
    // scatter rgb, murk; refraction, ripple slope, ripple length, contact; its flow (ADR
    // 0055): kind (0 still, 1 a body, 2 a sheet, 3 froth), foam's speed, a sheet's thickness,
    // froth's round. Opaque is zeros.
    see_absorb: vec4<f32>,
    see_scatter: vec4<f32>,
    see_shape: vec4<f32>,
    see_flow: vec4<f32>,
    // How it is lit (shading_models.wgsl, ADR 0039): the kind and its own. Standard is zeros.
    shading: vec4<f32>,
    shading_more: vec4<f32>,
    // A livery over the plating (livery.wgsl, ADR 0038): `Livery::packed`, its flag [1].w.
    livery: array<vec4<f32>, 56>,
    // x 1 where it carries a block for the material extension (material_extension.wgsl).
    extension: vec4<f32>,
};
@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var t_base: texture_2d<f32>;
@group(1) @binding(2) var t_normal: texture_2d<f32>;
@group(1) @binding(3) var t_orm: texture_2d<f32>;
@group(1) @binding(4) var s_mat: sampler;
