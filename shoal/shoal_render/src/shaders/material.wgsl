// A material as the lit passes read it (`GpuMaterial`, material.rs), group 1.

struct Material {
    base_color: vec4<f32>,
    emissive: vec4<f32>,          // rgb, w = alpha cutoff (0 = opaque)
    params: vec4<f32>,            // metallic, roughness, normal scale, occlusion strength
    uv_xform: vec4<f32>,          // scale xy, offset zw
    // Strake 0 none, > 0 plate (plating.wgsl, ADR 0026), < 0 ice (ice.wgsl, ADR 0031).
    plate: vec4<f32>,             // strake, seam, rows, rivet; ice: -grain, relief, blue, glaze
    plate_run: vec4<f32>,         // length, frame, relief, weather; ice: band, wet, through, snow
    grime: vec4<f32>,             // rgb, tide; ice: deep rgb
    // Seen through (clear.wgsl, ADR 0028); opaque is zeros.
    see_absorb: vec4<f32>,        // rgb, kind (0 opaque, 1 glass, 2 water)
    see_scatter: vec4<f32>,       // rgb, murk
    see_shape: vec4<f32>,         // refraction, ripple slope, ripple length, contact
    see_flow: vec4<f32>,          // Flow kind (ADR 0055), foam speed, sheet thickness, froth round
    // Shading model (shading_models.wgsl, ADR 0039); standard is zeros.
    shading: vec4<f32>,
    shading_more: vec4<f32>,
    shading_extra: vec4<f32>,
    // x 1 where it carries a block for material_extension.wgsl.
    extension: vec4<f32>,
    // Baked wear (wear.wgsl); none is zeros and the picture is not read.
    wear: vec4<f32>,              // on, occlusion taken, edge readiness, worn metalness
    wear_edge: vec4<f32>,         // rgb, roughness
    wear_grime: vec4<f32>,        // rgb, roughness
};
// False in a pipeline whose materials never ask for it, its code left out (`made.rs`, ADR 0606).
override HAS_WINDOW: bool = true;
override HAS_ICE: bool = true;
override HAS_PLATING: bool = true;

@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var t_base: texture_2d<f32>;
@group(1) @binding(2) var t_normal: texture_2d<f32>;
@group(1) @binding(3) var t_orm: texture_2d<f32>;
@group(1) @binding(4) var s_mat: sampler;
// Binding 5 is material_extension.wgsl's; the wear's picture is one texel without, clamped.
@group(1) @binding(6) var t_wear: texture_2d<f32>;
@group(1) @binding(7) var s_wear: sampler;
