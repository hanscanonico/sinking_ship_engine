// Half-size SSR (ADR 0036) from last frame's colour at the cone's mip; rgb premultiplied by a.

#import common
#import oct
#import screen
#import screen_pass

// The cone's half-angle tangent as a share of GGX alpha.
const SSR_CONE: f32 = 0.9;
// Metres: only its direction on the screen matters.
const SSR_SEGMENT: f32 = 1.0;
// Below this roughness the filter keeps a pixel unless its neighbours' weights differ (SSR_EDGE).
const SSR_SHARP: f32 = 0.1;
const SSR_EDGE: vec2<f32> = vec2<f32>(0.25, 0.75);
// A rough face mirrors no brighter than this: a lamp's gloss on it is in its direct light.
const SSR_BRIGHTEST: f32 = 3.0;
const SSR_ROUGH: vec2<f32> = vec2<f32>(0.1, 0.25);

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
    let dir = end.xyz - origin;
    let steps = u32(ss.steps.x);
    let hit = past_the_near(dir, ss_trace(origin, dir, 0, steps, 1e30), steps);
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
    // The cone's width at the hit, in the history's full-size pixels.
    let a = rough * rough;
    let travelled = distance(world, met.xyz);
    let pixel_m = 2.0 * ss.lens.y * ss_view_depth(ss_depth(vec2<i32>(hit.xy * ss.size.xy))) / ss.size.y;
    let wide = 2.0 * SSR_CONE * a * travelled / max(pixel_m, 1e-6);
    let mip = clamp(log2(max(wide, 1.0)), 0.0, ss.counts.y - 1.0);
    let seen = ss_history(met.xyz, mip);
    let fade = 1.0 - smoothstep(ss.ssr.w, ss.ssr.z, rough);
    let w = met.w * seen.a * fade;
    let bright = max(seen.r, max(seen.g, seen.b));
    let held = min(1.0, SSR_BRIGHTEST / max(bright, 1e-6));
    let kept = mix(1.0, held, smoothstep(SSR_ROUGH.x, SSR_ROUGH.y, rough));
    return vec4<f32>(seen.rgb * (w * kept), w);
}

// 3x3 by depth and normal: rough faces blurred, smooth ones sharp but on their rays' ragged edge.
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
    // Least and most weight among its own face's neighbours.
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
