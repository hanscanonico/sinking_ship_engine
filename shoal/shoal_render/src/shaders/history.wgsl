// The history (ADR 0036): HDR colour, distance from the eye in (a), for next frame's rays.

#import common
#import screen
#import screen_pass

// The sky's distance: further than anything a ray meets.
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

// The bilinear tap at the corner its 2x2 texels share is their mean.
@fragment
fn fs_history_down(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let src = vec2<f32>(textureDimensions(input_a));
    return textureSampleLevel(input_a, linear_samp, floor(fc.xy) * 2.0 / src + 1.0 / src, 0.0);
}
