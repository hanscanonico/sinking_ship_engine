// Ground-truth ambient occlusion (Jimenez et al. 2016, "Practical Real-Time Strategies for
// Accurate Indirect Occlusion"), after Intel's XeGTAO, at half size (ADR 0036). For each pixel,
// slices of the hemisphere round the view: along each, the highest horizon either side found in
// the nearest-depth pyramid, the visible arc between them integrated against the cosine of the
// shading normal projected into the slice, and the bent normal (the mean unoccluded direction)
// with it. Writes the bent normal (rgb, world, 0..1) and the visibility (a); two edge-aware
// blurs after it take out the 4x4 noise.

#import common
#import screen
#import screen_pass

const HALF_PI: f32 = 1.5707963;
// Closer than this many pixels a sample is its own pixel.
const GTAO_TOO_CLOSE: f32 = 1.3;
// A sample this many pixels out reads the pyramid's mip log2(px) - this.
const GTAO_MIP_OFFSET: f32 = 3.3;
// Samples crowd toward the centre as the square of their place along the slice.
const GTAO_SPREAD: f32 = 2.0;

fn fast_acos(x: f32) -> f32 {
    let r = abs(x);
    let a = (-0.156583 * r + HALF_PI) * sqrt(max(1.0 - r, 0.0));
    return select(PI - a, a, x >= 0.0);
}

// `v` turned as the turn that takes (0, 0, -1) to `to` (XeGTAO's RotFromToMatrix).
fn turn_from_back(to: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let back = vec3<f32>(0.0, 0.0, -1.0);
    let e = dot(back, to);
    if (abs(e) > 1.0 - 0.0003) {
        return v;
    }
    let c = cross(back, to);
    return v * e + cross(c, v) + c * (dot(c, v) / (1.0 + e));
}

// The pyramid's depth at a place of the screen (uv), from mip `mip`.
fn gtao_depth(uv: vec2<f32>, mip: i32) -> f32 {
    let size = vec2<i32>(textureDimensions(hiz, mip));
    return textureLoad(hiz, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), mip).r;
}

@fragment
fn fs_gtao(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(fc.xy);
    let p = q * 2;
    let d = ss_depth(p);
    let none = vec4<f32>(0.5, 0.5, 0.5, 1.0);
    if (d <= 0.0) {
        return none;
    }
    let nw = ss_normal(p);
    let uv = (vec2<f32>(p) + 0.5) / ss.size.xy;
    // Pulled toward the eye a hair against the depth's own rounding.
    let centre = ss_view_pos(uv, d) * 0.99999;
    let view_vec = normalize(-centre);
    let nr = (g.view * vec4<f32>(nw, 0.0)).xyz;
    let normal = vec3<f32>(nr.x, nr.y, -nr.z);

    let radius = ss.ao.x;
    let falloff_range = max(ss.ao.y * radius, 1e-4);
    let falloff_from = radius * (1.0 - ss.ao.y);
    let falloff_mul = -1.0 / falloff_range;
    let falloff_add = falloff_from / falloff_range + 1.0;
    // A full-size pixel across, metres, at the centre's depth; the radius in those pixels.
    let pixel_m = 2.0 * ss.lens.x * centre.z / ss.size.x;
    let radius_px = radius / pixel_m;
    if (radius_px < 1.0) {
        return vec4<f32>(nw * 0.5 + 0.5, 1.0);
    }
    var visibility = clamp((10.0 - radius_px) / 100.0, 0.0, 1.0) * 0.5;
    let min_s = GTAO_TOO_CLOSE / radius_px;
    let slices = max(u32(ss.counts.z), 1u);
    let steps = max(u32(ss.counts.w), 1u);
    let k = bayer4(vec2<u32>(q));
    let noise_slice = (f32(k) + 0.5) / 16.0;
    let noise_sample = fract(0.5 + f32(k) * 0.6180339887);
    var bent = vec3<f32>(0.0);
    for (var slice = 0u; slice < slices; slice = slice + 1u) {
        let phi = (f32(slice) + noise_slice) / f32(slices) * PI;
        let cos_phi = cos(phi);
        let sin_phi = sin(phi);
        let omega = vec2<f32>(cos_phi, -sin_phi) * radius_px;
        let direction = vec3<f32>(cos_phi, sin_phi, 0.0);
        let ortho = direction - dot(direction, view_vec) * view_vec;
        let axis = normalize(cross(ortho, view_vec));
        let projected = normal - axis * dot(normal, axis);
        let sign_n = select(-1.0, 1.0, dot(ortho, projected) >= 0.0);
        var projected_len = length(projected);
        let cos_n = clamp(dot(projected, view_vec) / max(projected_len, 1e-5), 0.0, 1.0);
        let n = sign_n * fast_acos(cos_n);
        let low0 = cos(n + HALF_PI);
        let low1 = cos(n - HALF_PI);
        var horizon0 = low0;
        var horizon1 = low1;
        for (var st = 0u; st < steps; st = st + 1u) {
            let base_noise = f32(slice + st * steps) * 0.6180339887;
            let s_noise = fract(noise_sample + base_noise);
            var s = (f32(st) + s_noise) / f32(steps);
            s = pow(s, GTAO_SPREAD) + min_s;
            var offset = s * omega;
            let offset_len = length(offset);
            let mip = i32(clamp(log2(offset_len) - GTAO_MIP_OFFSET, 0.0, ss.counts.x - 1.0));
            offset = round(offset) / ss.size.xy;
            let uv0 = uv + offset;
            let uv1 = uv - offset;
            let p0 = ss_view_pos(uv0, gtao_depth(uv0, mip));
            let p1 = ss_view_pos(uv1, gtao_depth(uv1, mip));
            let delta0 = p0 - centre;
            let delta1 = p1 - centre;
            let dist0 = length(delta0);
            let dist1 = length(delta1);
            let w0 = clamp(dist0 * falloff_mul + falloff_add, 0.0, 1.0);
            let w1 = clamp(dist1 * falloff_mul + falloff_add, 0.0, 1.0);
            let shc0 = mix(low0, dot(delta0 / max(dist0, 1e-6), view_vec), w0);
            let shc1 = mix(low1, dot(delta1 / max(dist1, 1e-6), view_vec), w1);
            horizon0 = max(horizon0, shc0);
            horizon1 = max(horizon1, shc1);
        }
        projected_len = mix(projected_len, 1.0, 0.05);
        var h0 = -fast_acos(horizon1);
        var h1 = fast_acos(horizon0);
        h0 = n + clamp(h0 - n, -HALF_PI, HALF_PI);
        h1 = n + clamp(h1 - n, -HALF_PI, HALF_PI);
        let sin_n = sin(n);
        let iarc0 = (cos_n + 2.0 * h0 * sin_n - cos(2.0 * h0 - n)) / 4.0;
        let iarc1 = (cos_n + 2.0 * h1 * sin_n - cos(2.0 * h1 - n)) / 4.0;
        visibility += projected_len * (iarc0 + iarc1);
        // The slice's mean unoccluded direction, cosine-weighted (XeGTAO's bent normal).
        let t0 = (6.0 * sin(h0 - n) - sin(3.0 * h0 - n) + 6.0 * sin(h1 - n) - sin(3.0 * h1 - n)
            + 16.0 * sin_n - 3.0 * (sin(h0 + n) + sin(h1 + n))) / 12.0;
        let t1 = (-cos(3.0 * h0 - n) - cos(3.0 * h1 - n) + 8.0 * cos(n)
            - 3.0 * (cos(h0 + n) + cos(h1 + n))) / 12.0;
        let slice_bent = vec3<f32>(direction.x * t0, direction.y * t0, -t1);
        bent += turn_from_back(view_vec, slice_bent) * projected_len;
    }
    visibility = max(pow(max(visibility / f32(slices), 0.0), ss.ao.z), 0.03);
    // Back from GTAO's eye space (z ahead) to the eye's (z behind), then to the world.
    let bv = normalize(bent + vec3<f32>(0.0, 0.0, -1e-6));
    let view3 = mat3x3<f32>(g.view[0].xyz, g.view[1].xyz, g.view[2].xyz);
    let bw = normalize(transpose(view3) * vec3<f32>(bv.x, bv.y, -bv.z));
    return vec4<f32>(bw * 0.5 + 0.5, visibility);
}

@fragment
fn fs_gtao_blur(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return ss_blur(fc, vec2<i32>(pass_u.a.xy), i32(pass_u.a.z), false);
}
