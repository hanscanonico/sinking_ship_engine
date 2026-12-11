// Screen-space reflections at half size (ADR 0036): the view mirrored in the shading normal,
// marched (screen.wgsl's ss_trace) and read from last frame's colour at the roughness cone's
// mip. Writes the reflection premultiplied by its weight (rgb) and the weight (a).

#import common
#import screen
#import screen_pass

// The tangent of the half angle of the cone a face of GGX alpha a spreads a mirror over, a share
// of a.
const SSR_CONE: f32 = 0.9;
// The ray's first segment, metres: only its direction on the screen matters.
const SSR_SEGMENT: f32 = 1.0;
// Below this roughness the filter keeps a pixel as it is, but where its neighbours' weights
// differ by more than the first of these: there it is smoothed, wholly by the second.
const SSR_SHARP: f32 = 0.1;
const SSR_EDGE: vec2<f32> = vec2<f32>(0.25, 0.75);

@fragment
fn fs_ssr(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(fc.xy);
    let p = q * 2;
    let d = ss_depth(p);
    if (d <= 0.0) {
        return vec4<f32>(0.0);
    }
    let nr = textureLoad(normal_tex, p, 0);
    let rough = nr.b;
    if (rough >= ss.ssr.z) {
        return vec4<f32>(0.0);
    }
    let n = oct_decode(nr.rg);
    let uv = (vec2<f32>(p) + 0.5) / ss.size.xy;
    let world = ss_world(uv, d);
    let r = reflect(normalize(world - g.camera_pos.xyz), n);
    let end = ss_segment(world, r, SSR_SEGMENT);
    if (end.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let origin = vec3<f32>(uv, d);
    let hit = ss_trace(origin, end.xyz - origin, 0, u32(ss.steps.x), 1e30);
    if (hit.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let thick = ss.ssr.x + ss.ssr.y * ss_view_depth(hit.z);
    let met = ss_hit(hit.xyz, uv, thick);
    if (met.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    // A surface met from behind is not what the mirror shows.
    if (dot(ss_normal(vec2<i32>(hit.xy * ss.size.xy)), r) > 0.0) {
        return vec4<f32>(0.0);
    }
    // The cone's width where it meets the surface, in the history's full-size pixels there.
    let a = rough * rough;
    let travelled = distance(world, met.xyz);
    let pixel_m = 2.0 * ss.lens.y * ss_view_depth(ss_depth(vec2<i32>(hit.xy * ss.size.xy))) / ss.size.y;
    let wide = 2.0 * SSR_CONE * a * travelled / max(pixel_m, 1e-6);
    let mip = clamp(log2(max(wide, 1.0)), 0.0, ss.counts.y - 1.0);
    let seen = ss_history(met.xyz, mip);
    let fade = 1.0 - smoothstep(ss.ssr.w, ss.ssr.z, rough);
    let w = met.w * seen.a * fade;
    return vec4<f32>(seen.rgb * w, w);
}

// The traced reflection smoothed over a 3x3 of half pixels, one apart or two as the face is
// rougher, by depth and normal: a rough face's half-size steps and the history's misses blurred
// together; a smooth one's kept sharp, but along the ragged edge of what its rays met.
@fragment
fn fs_ssr_filter(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(fc.xy);
    let c = textureLoad(input_a, q, 0);
    let rough = textureLoad(normal_tex, q * 2, 0).b;
    let dc = ss_depth(q * 2);
    if (dc <= 0.0) {
        return c;
    }
    let stride = select(1, 2, rough > 0.3);
    let zc = ss_view_depth(dc);
    let nc = ss_normal(q * 2);
    let last = vec2<i32>(ss.size.zw) - 1;
    var sum = vec4<f32>(0.0);
    var wsum = 0.0;
    // The least and the most its own face's neighbours believe their reflections.
    var span = vec2<f32>(c.a);
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let t = clamp(q + vec2<i32>(x, y) * stride, vec2<i32>(0), last);
            let zt = ss_view_depth(ss_depth(t * 2));
            let near = max(0.0, 1.0 - abs(zt - zc) / (BLUR_DEPTH * zc));
            let turn = pow(max(dot(ss_normal(t * 2), nc), 0.0), 16.0);
            let w = exp2(-f32(x * x + y * y)) * near * turn;
            let s = textureLoad(input_a, t, 0);
            if (near * turn > 0.5) {
                span = vec2<f32>(min(span.x, s.a), max(span.y, s.a));
            }
            sum += s * w;
            wsum += w;
        }
    }
    let smoothed = sum / max(wsum, 1e-5);
    if (rough < SSR_SHARP) {
        return mix(c, smoothed, smoothstep(SSR_EDGE.x, SSR_EDGE.y, span.y - span.x));
    }
    return smoothed;
}
