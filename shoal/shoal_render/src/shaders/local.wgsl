// Local exposure's blur (ADR 0096, local.rs): the stops (log2) of the light round a texel, the
// taps weighed by how near they are and how near their light is to the texel's own, so a room
// and the day outside its door each keep their own. Across from the bloom's level, then down.

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
// step: one tap's stride in uv; first: 1 where `src` is the picture, 0 where it is stops.
struct LocalParams { step: vec2<f32>, first: f32, pad: f32 };
@group(0) @binding(2) var<uniform> lp: LocalParams;

#import fullscreen

// The taps to each side, and the blur's width in taps.
const LOCAL_TAPS: i32 = 12;
const LOCAL_WIDE: f32 = 6.0;
// How far apart in stops two lights are before they count as two regions.
const LOCAL_APART: f32 = 1.5;
// The darkest light told apart, pre-exposed (1 is white).
const LOCAL_FLOOR: f32 = 0.0001;

fn local_stops_at(uv: vec2<f32>) -> f32 {
    let t = textureSampleLevel(src, samp, uv, 0.0);
    if (lp.first > 0.5) {
        return log2(max(dot(t.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), LOCAL_FLOOR));
    }
    return t.r;
}

@fragment
fn blur(i: FullOut) -> @location(0) vec4<f32> {
    let own = local_stops_at(i.uv);
    var sum = own;
    var weight = 1.0;
    for (var k = 1; k <= LOCAL_TAPS; k++) {
        let near = f32(k) / LOCAL_WIDE;
        for (var side = -1.0; side < 2.0; side += 2.0) {
            let l = local_stops_at(i.uv + lp.step * (f32(k) * side));
            let apart = (l - own) / LOCAL_APART;
            let w = exp(-0.5 * (near * near + apart * apart));
            sum += l * w;
            weight += w;
        }
    }
    return vec4<f32>(sum / weight, 0.0, 0.0, 1.0);
}
