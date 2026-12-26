// The work the GPU is timed on (ADR 0560): reads scattered over a wide target, and sums on each.

@group(0) @binding(0) var noise: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

#import fullscreen

const TAPS: i32 = 24;

fn hash(p: vec2<f32>) -> vec4<f32> {
    let q = fract(p.xyxy * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    let r = q + dot(q, q.wzxy + 33.33);
    return fract((r.xxyz + r.yzzw) * r.zywx);
}

// Noise, so that no GPU packs the target into less than its bytes.
@fragment
fn fs_fill(i: FullOut) -> @location(0) vec4<f32> {
    return hash(floor(i.clip.xy));
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    var sum = vec4<f32>(0.0);
    var way = vec2<f32>(0.0021, 0.0);
    for (var n = 0; n < TAPS; n = n + 1) {
        let tap = textureSampleLevel(noise, samp, i.uv + way * sqrt(f32(n) + 0.5), 0.0);
        let lit = normalize(tap.xyz - 0.5 + sum.xyz * 0.01);
        sum += vec4<f32>(pow(abs(lit), vec3<f32>(2.2)) / (1.0 + tap.w * dot(lit, lit)), tap.w);
        way = vec2<f32>(way.x * -0.7374 - way.y * 0.6755, way.x * 0.6755 - way.y * 0.7374);
    }
    return sum / f32(TAPS);
}
