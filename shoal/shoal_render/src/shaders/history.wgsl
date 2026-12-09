// The history (ADR 0036): the frame's HDR colour as the lit and transparent passes left it, and
// beside it (a) how far each pixel's point lay from the eye, then box-filtered down its mips.
// The next frame's reflections and bounced light read it where their rays meet the scene, the
// mip by the cone they stand for, and check the distance against the point they expect.

#import common
#import screen
#import screen_pass

// What the sky's pixels hold for their distance: further than anything a ray meets.
const HISTORY_SKY: f32 = 60000.0;

@fragment
fn fs_history_first(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(fc.xy);
    let c = textureLoad(input_a, p, 0).rgb;
    let d = ss_depth(p);
    var dist = HISTORY_SKY;
    if (d > 0.0) {
        let uv = (vec2<f32>(p) + 0.5) / ss.size.xy;
        dist = distance(ss_world(uv, d), g.camera_pos.xyz);
    }
    return vec4<f32>(min(c, vec3<f32>(60000.0)), dist);
}

// A mip from the one above: the bilinear tap at the corner its 2x2 texels share is their mean.
@fragment
fn fs_history_down(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let src = vec2<f32>(textureDimensions(input_a));
    return textureSampleLevel(input_a, linear_samp, floor(fc.xy) * 2.0 / src + 1.0 / src, 0.0);
}
