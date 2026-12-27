// The sun's shadow cascades (shadows.wgsl) and the sampler that compares against them.

@group(0) @binding(2) var shadow_map: texture_depth_2d_array;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;

#import common

// Past the last one's end, still the last.
fn cascade_at(view_z: f32) -> i32 {
    for (var i = 0; i < 4; i = i + 1) {
        if (view_z < g.cascade_splits[i]) { return i; }
    }
    return 3;
}

// One comparison tap; all of the sun beside the cascade's map.
fn sun_tap(p: vec3<f32>, cascade: i32) -> f32 {
    let lp = g.cascade_vp[cascade] * vec4<f32>(p, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return 1.0; }
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, cascade, ndc.z);
}
