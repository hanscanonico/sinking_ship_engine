// Catmull-Rom upscale (ADR 0063), clamped to the nearest four texels: no dark halo on bright edges.

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

#import fullscreen

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    let at = i.uv * size - 0.5;
    let base = floor(at);
    let f = at - base;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    // Five bilinear taps for the 4 x 4: t12 is the point between the two inner texels.
    let t0 = (base - 0.5) / size;
    let t3 = (base + 2.5) / size;
    let t12 = (base + 0.5 + w2 / w12) / size;
    let k = array<vec3<f32>, 5>(
        vec3<f32>(t12.x, t0.y, w12.x * w0.y),
        vec3<f32>(t0.x, t12.y, w0.x * w12.y),
        vec3<f32>(t12.x, t12.y, w12.x * w12.y),
        vec3<f32>(t3.x, t12.y, w3.x * w12.y),
        vec3<f32>(t12.x, t3.y, w12.x * w3.y),
    );
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var n = 0; n < 5; n = n + 1) {
        sum += textureSampleLevel(scene, samp, k[n].xy, 0.0).rgb * k[n].z;
        weight += k[n].z;
    }
    let hi = vec2<i32>(size) - vec2<i32>(1);
    let p = vec2<i32>(base);
    let a = textureLoad(scene, clamp(p, vec2<i32>(0), hi), 0).rgb;
    let b = textureLoad(scene, clamp(p + vec2<i32>(1, 0), vec2<i32>(0), hi), 0).rgb;
    let c = textureLoad(scene, clamp(p + vec2<i32>(0, 1), vec2<i32>(0), hi), 0).rgb;
    let d = textureLoad(scene, clamp(p + vec2<i32>(1, 1), vec2<i32>(0), hi), 0).rgb;
    let low = min(min(a, b), min(c, d));
    let high = max(max(a, b), max(c, d));
    return vec4<f32>(clamp(sum / weight, low, high), 1.0);
}
