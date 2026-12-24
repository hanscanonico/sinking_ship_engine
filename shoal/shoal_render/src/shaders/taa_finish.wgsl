// TAA's finishing pass (taa.rs, ADR 0037).

#import taa_common

@group(0) @binding(0) var resolved_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> ft: Taa;

fn resolved_at(px: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(ft.screen.xy);
    return textureLoad(resolved_tex, clamp(px, vec2<i32>(0), size - 1), 0).rgb;
}

@fragment
fn finish(i: FullOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let c = compress(resolved_at(px));

    // Contrast-adaptive sharpening (Lottes, AMD FidelityFX CAS) on the cross round the pixel.
    let a = compress(resolved_at(px + vec2<i32>(0, -1)));
    let b = compress(resolved_at(px + vec2<i32>(-1, 0)));
    let d = compress(resolved_at(px + vec2<i32>(1, 0)));
    let e = compress(resolved_at(px + vec2<i32>(0, 1)));
    let lo = min(min(min(a, b), min(d, e)), c);
    let hi = max(max(max(a, b), max(d, e)), c);
    let amp = sqrt(clamp(min(lo, 1.0 - hi) / max(hi, vec3<f32>(1e-5)), vec3<f32>(0.0), vec3<f32>(1.0)));
    let w = amp * (-1.0 / mix(8.0, 5.0, ft.finish.x));
    let sharp = clamp((c + (a + b + d + e) * w) / (1.0 + 4.0 * w), vec3<f32>(0.0), vec3<f32>(0.999));
    return vec4<f32>(expand(select(c, sharp, ft.finish.x > 0.0)), 1.0);
}
