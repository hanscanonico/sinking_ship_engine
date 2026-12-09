// The sun's shadow cascades (shadows.wgsl) and the sampler that compares against them.

@group(0) @binding(2) var shadow_map: texture_depth_2d_array;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;
