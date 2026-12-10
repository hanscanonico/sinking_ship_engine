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
    // scatter rgb, murk; refraction, ripple slope, ripple length, contact; flow (ADR 0055): kind
    // (0 still, 1 body, 2 sheet, 3 froth), foam speed, sheet thickness, froth round. Opaque: zeros.
    see_absorb: vec4<f32>,
    see_scatter: vec4<f32>,
    see_shape: vec4<f32>,
    see_flow: vec4<f32>,
    // How it is lit (shading_models.wgsl, ADR 0039): the kind and its own. Standard is zeros.
    shading: vec4<f32>,
    shading_more: vec4<f32>,
    // x 1 where it carries a block for the material extension (material_extension.wgsl).
    extension: vec4<f32>,
    // Its baked wear (wear.wgsl, `Wear`): 1 where it has a picture, the occlusion taken, how
    // readily its edges wear, a worn edge's metalness; the edge's rgb and roughness; the
    // grime's rgb and roughness. None: zeros, and the picture is not read.
    wear: vec4<f32>,
    wear_edge: vec4<f32>,
    wear_grime: vec4<f32>,
};
@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var t_base: texture_2d<f32>;
@group(1) @binding(2) var t_normal: texture_2d<f32>;
@group(1) @binding(3) var t_orm: texture_2d<f32>;
@group(1) @binding(4) var s_mat: sampler;
// Binding 5 is the material extension's block (material_extension.wgsl). The wear's picture
// (one texel of none for a material without) and its sampler, clamped to the picture's edges.
@group(1) @binding(6) var t_wear: texture_2d<f32>;
@group(1) @binding(7) var s_wear: sampler;
