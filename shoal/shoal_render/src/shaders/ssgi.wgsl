// Screen-space global illumination at half size (ADR 0036): one bounce of the light the last
// frame showed. A few rays a pixel, cosine-distributed round the prepass's normal, each marched
// a few metres through the nearest-depth pyramid (from its mip 1); what one meets is read from
// the history at the mip of the cone the ray stands for, so a sunlit floor, a lamp's pool on the
// panelling or a bright doorway lights what faces it in its own colour. Writes the mean of what
// the rays met (rgb, pre-exposed by this frame) and the share of them that met something (a);
// the lit pass takes the rest from the room probe or the sky. Its light was itself lit by the
// frame before, so bounces add up over frames. Four edge-aware blurs after it take out the noise.

#import common
#import screen
#import screen_pass

// The tangent of the half angle of the cone one ray stands for.
const GI_CONE: f32 = 0.5;
// How far off its face a ray sets out, metres, and that much more a metre away.
const GI_LIFT: f32 = 0.02;
const GI_LIFT_PER_M: f32 = 0.004;

// A direction about `n`, cosine-distributed, from two numbers in 0..1.
fn cosine_dir(n: vec3<f32>, xi: vec2<f32>) -> vec3<f32> {
    // Duff et al.'s basis about n, without a branch but on the sign.
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let bt = vec3<f32>(b, s + n.y * n.y * a, -n.y);
    let r = sqrt(xi.x);
    let phi = 2.0 * PI * xi.y;
    return normalize(t * (r * cos(phi)) + bt * (r * sin(phi)) + n * sqrt(max(1.0 - xi.x, 0.0)));
}

@fragment
fn fs_ssgi(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(fc.xy);
    let p = q * 2;
    let d = ss_depth(p);
    if (d <= 0.0) {
        return vec4<f32>(0.0);
    }
    let n = ss_normal(p);
    let uv = (vec2<f32>(p) + 0.5) / ss.size.xy;
    let world = ss_world(uv, d);
    let zd = ss_view_depth(d);
    let start = world + n * (GI_LIFT + GI_LIFT_PER_M * zd);
    let s0 = ss_project(start);
    if (s0.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let origin = s0.xyz;
    let rays = max(u32(ss.steps.y), 1u);
    let k = bayer4(vec2<u32>(q));
    let noise = vec2<f32>((f32(k) + 0.5) / 16.0, fract(0.5 + f32(k) * 0.6180339887));
    var sum = vec3<f32>(0.0);
    var met = 0.0;
    for (var i = 0u; i < rays; i = i + 1u) {
        // The R2 sequence from the pixel's noise: the rays of a 4x4 block share the hemisphere.
        let xi = fract(noise + f32(i) * vec2<f32>(0.7548776662, 0.5698402910));
        let dir = cosine_dir(n, xi);
        let end = ss_segment(start, dir, ss.gi.x);
        if (end.w < 0.5) {
            continue;
        }
        let hit = ss_trace(origin, end.xyz - origin, 1, u32(ss.steps.z), 1.0);
        if (hit.w < 0.5) {
            continue;
        }
        let thick = ss.gi.y * (1.0 + 0.02 * ss_view_depth(hit.z));
        let h = ss_hit(hit.xyz, origin.xy, thick);
        if (h.w <= 0.0) {
            continue;
        }
        let hp = vec2<i32>(hit.xy * ss.size.xy);
        if (dot(ss_normal(hp), dir) > 0.0) {
            continue;
        }
        let travelled = distance(start, h.xyz);
        let pixel_m = 2.0 * ss.lens.y * ss_view_depth(ss_depth(hp)) / ss.size.y;
        let wide = 2.0 * GI_CONE * travelled / max(pixel_m, 1e-6);
        let mip = clamp(log2(max(wide, 1.0)), ss.gi.z, ss.counts.y - 1.0);
        let seen = ss_history(h.xyz, mip);
        let w = h.w * seen.a;
        sum += seen.rgb * w;
        met += w;
    }
    return vec4<f32>(sum / f32(rays), met / f32(rays));
}

@fragment
fn fs_ssgi_blur(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return ss_blur(fc, vec2<i32>(pass_u.a.xy), i32(pass_u.a.z), true);
}
