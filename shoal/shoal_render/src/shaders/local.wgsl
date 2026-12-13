// Local exposure's light round each pixel (ADR 0096, local.rs), in stops (log2), pre-exposed.

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
// In uv: a scene texel for the gather, one tap's stride for the blur.
struct LocalParams { step: vec2<f32>, pad: vec2<f32> };
@group(0) @binding(2) var<uniform> lp: LocalParams;

#import fullscreen

const LOCAL_TAPS: i32 = 12;
const LOCAL_WIDE: f32 = 6.0;
// Stops apart before two lights count as two regions.
const LOCAL_APART: f32 = 1.5;
const LOCAL_FLOOR: f32 = 0.0001;
const LOCAL_CEILING: f32 = 4096.0;

// The stops' mean, not the light's: a sun's glint does not make a region bright.
@fragment
fn gather(i: FullOut) -> @location(0) vec4<f32> {
    var sum = 0.0;
    for (var y = -3.0; y < 4.0; y += 2.0) {
        for (var x = -3.0; x < 4.0; x += 2.0) {
            let c = textureSampleLevel(src, samp, i.uv + lp.step * vec2<f32>(x, y), 0.0).rgb;
            let light = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
            sum += log2(clamp(light, LOCAL_FLOOR, LOCAL_CEILING));
        }
    }
    return vec4<f32>(sum / 16.0, 0.0, 0.0, 1.0);
}

@fragment
fn blur(i: FullOut) -> @location(0) vec4<f32> {
    let own = textureSampleLevel(src, samp, i.uv, 0.0).r;
    var sum = own;
    var weight = 1.0;
    for (var k = 1; k <= LOCAL_TAPS; k++) {
        let near = f32(k) / LOCAL_WIDE;
        for (var side = -1.0; side < 2.0; side += 2.0) {
            let l = textureSampleLevel(src, samp, i.uv + lp.step * (f32(k) * side), 0.0).r;
            let apart = (l - own) / LOCAL_APART;
            let w = exp(-0.5 * (near * near + apart * apart));
            sum += l * w;
            weight += w;
        }
    }
    return vec4<f32>(sum / weight, 0.0, 0.0, 1.0);
}
