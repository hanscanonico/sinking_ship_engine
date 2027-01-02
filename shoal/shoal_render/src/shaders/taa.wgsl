// The resolve (taa.rs, ADR 0037).

#import taa_common
#import catmull_rom

// Was minus is, in UV; `d` reverse-Z, so the sky (w 0) moves by the camera's turn alone.
fn camera_motion(uv: vec2<f32>, d: f32, sea: bool) -> vec2<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = t.inv_view_proj * vec4<f32>(ndc, d, 1.0);
    let now = t.view_proj * h;
    // The sea that streams by her was elsewhere: looked for where it is now, its foam was smeared.
    let streams = sea && abs(h.y - t.went.y * h.w) < t.went.w * h.w;
    let was = t.prev_view_proj * select(h, h - vec4<f32>(t.went.x, 0.0, t.went.z, 0.0) * h.w, streams);
    let a = now.xy / now.w;
    let b = was.xy / was.w;
    return (b - a) * vec2<f32>(0.5, -0.5);
}

// Of the reactive drop, what is left where simulated water's own motion is followed.
const FOLLOWED: f32 = 0.45;

// Simulated water over what the prepass drew, its motion written over that one's.
fn runs_by_itself(px: vec2<i32>) -> bool {
    return textureLoad(reactive_tex, px, 0).g > 0.5;
}

// The sea, or anything else the lit pass alone drew, nearer than the prepass's depth.
fn over_prepass(px: vec2<i32>) -> bool {
    if (t.flags.x < 0.5 || runs_by_itself(px)) { return false; }
    let d = textureLoad(depth_tex, px, 0);
    let s = textureLoad(scene_depth_tex, px, 0);
    return d > s * 1.00001 + 1e-9;
}

// Its item's from the prepass, else the camera's.
fn motion_at(px: vec2<i32>) -> vec2<f32> {
    let v = textureLoad(velocity_tex, px, 0).xy;
    let sea = over_prepass(px);
    // A film's sea was judged by the camera's alone.
    if (v.x < NO_VELOCITY * 0.5 && !(sea && t.went.w == 0.0)) { return v; }
    let uv = (vec2<f32>(px) + 0.5) * t.screen.zw;
    return camera_motion(uv, textureLoad(depth_tex, px, 0), sea);
}

@group(0) @binding(0) var color_tex: texture_2d<f32>;
@group(0) @binding(1) var history_tex: texture_2d<f32>;
@group(0) @binding(2) var depth_tex: texture_depth_2d;
@group(0) @binding(3) var scene_depth_tex: texture_depth_2d;
@group(0) @binding(4) var velocity_tex: texture_2d<f32>;
@group(0) @binding(5) var reactive_tex: texture_2d<f32>;
@group(0) @binding(6) var lin: sampler;
@group(0) @binding(7) var<uniform> t: Taa;
// [linear pre-exposure, EV100, -, -] (ADR 0002).
@group(0) @binding(8) var<storage, read> exposure_state: array<f32, 4>;

// Catmull-Rom in five bilinear taps (Jimenez): one bilinear tap blurs more every moving frame.
fn history_at(uv: vec2<f32>) -> vec4<f32> {
    let size = t.screen.xy;
    let pos = uv * size;
    let c1 = floor(pos - 0.5) + 0.5;
    let f = pos - c1;
    let k = catmull_rom(f);
    let w0 = k.w0;
    let w12 = k.w12;
    let w3 = k.w3;
    let tc0 = (c1 - 1.0) * t.screen.zw;
    let tc3 = (c1 + 2.0) * t.screen.zw;
    let tc12 = (c1 + k.between) * t.screen.zw;
    var r = textureSampleLevel(history_tex, lin, vec2<f32>(tc12.x, tc0.y), 0.0) * (w12.x * w0.y);
    r += textureSampleLevel(history_tex, lin, vec2<f32>(tc0.x, tc12.y), 0.0) * (w0.x * w12.y);
    r += textureSampleLevel(history_tex, lin, vec2<f32>(tc12.x, tc12.y), 0.0) * (w12.x * w12.y);
    r += textureSampleLevel(history_tex, lin, vec2<f32>(tc3.x, tc12.y), 0.0) * (w3.x * w12.y);
    r += textureSampleLevel(history_tex, lin, vec2<f32>(tc12.x, tc3.y), 0.0) * (w12.x * w3.y);
    let total = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    // Within the four round it: what it overshoots by grew, frame on frame, to a zipper along an edge.
    var lo = vec3<f32>(1e30);
    var hi = vec3<f32>(0.0);
    let last = vec2<i32>(size) - 1;
    for (var k = 0; k < 4; k = k + 1) {
        let at = clamp(vec2<i32>(floor(c1)) + vec2<i32>(k & 1, k >> 1), vec2<i32>(0), last);
        let c = textureLoad(history_tex, at, 0).rgb;
        lo = min(lo, c);
        hi = max(hi, c);
    }
    // The exposure's log2 rides in alpha: the centre tap's, not a blend of neighbours'.
    let a = textureSampleLevel(history_tex, lin, uv, 0.0).a;
    return vec4<f32>(clamp(r.rgb / total, lo, hi), a);
}

// Toward the box's middle until inside it.
fn clip_to_box(h: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> vec3<f32> {
    let mid = 0.5 * (lo + hi);
    let half = max(0.5 * (hi - lo), vec3<f32>(1e-5));
    let d = h - mid;
    let unit = abs(d / half);
    let most = max(unit.x, max(unit.y, unit.z));
    if (most > 1.0) { return mid + d / most; }
    return h;
}

// Past so reactive a pixel is drawn anew each frame: churned water, softened by filter and history.
const ANEW: vec2<f32> = vec2<f32>(0.9, 0.98);
// Unless an edge crosses it: how many times as far off as its nearest neighbour its farthest is.
const ANEW_EDGE: vec2<f32> = vec2<f32>(1.03, 1.1);
// The sea is compressed by this much less: as the rest, a glint was no brighter than foam.
const SEA_RANGE: f32 = 40.0;
// And filtered by this, not 2.29: what a glint spilled on its neighbours was white too, a disc.
const SEA_SHARP: f32 = 4.5;

@fragment
fn resolve(i: FullOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let size = vec2<i32>(t.screen.xy);
    let uv = i.clip.xy * t.screen.zw;
    // Rounded to half as the history's alpha holds it, so an unchanged exposure rescales by 1.
    let level = unpack2x16float(pack2x16float(vec2<f32>(log2(max(exposure_state[0], 1e-30)), 0.0))).x;
    let still = t.jitter.z;
    let sea = over_prepass(px);
    let range = select(1.0, SEA_RANGE, sea && t.went.w > 0.0);

    // Mean, spread, the frame filtered unjittered, and the nearest depth (an edge's motion).
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var filtered = vec3<f32>(0.0);
    var weights = 0.0;
    var nearest = textureLoad(depth_tex, px, 0);
    var nearest_px = px;
    var farthest = nearest;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let q = clamp(px + vec2<i32>(x, y), vec2<i32>(0), size - 1);
            let c = max(textureLoad(color_tex, q, 0).rgb, vec3<f32>(0.0));
            let ycc = to_ycocg(compress(c));
            m1 += ycc;
            m2 += ycc * ycc;
            let d = vec2<f32>(f32(x), f32(y)) - t.jitter.xy;
            let w = exp(select(-2.29, -SEA_SHARP, range > 1.0) * dot(d, d));
            filtered += compress(c / range) * w;
            weights += w;
            if (x == 0 || y == 0) {
                let dq = textureLoad(depth_tex, q, 0);
                farthest = min(farthest, dq);
                if (dq > nearest) {
                    nearest = dq;
                    nearest_px = q;
                }
            }
        }
    }
    let mean = m1 / 9.0;
    let sigma = sqrt(max(m2 / 9.0 - mean * mean, vec3<f32>(0.0)));
    var now = filtered / weights;
    let centre = max(textureLoad(color_tex, px, 0).rgb, vec3<f32>(0.0));

    let motion = motion_at(nearest_px);
    let back = uv + motion;
    let off = any(back < vec2<f32>(0.0)) || any(back > vec2<f32>(1.0));
    if (t.jitter.w > 0.5 || off) {
        // A still's first sample unfiltered.
        let first = select(expand(now) * range, centre, still > 0.5);
        return vec4<f32>(first, level);
    }
    var hist = history_at(back);
    hist = vec4<f32>(hist.rgb * exp2(level - hist.a), hist.a);

    // A still: the mean of its unfiltered samples (a box-filtered supersample).
    if (still > 0.5) {
        let k = still - 1.0;
        return vec4<f32>(hist.rgb + (centre - hist.rgb) / (k + 1.0), level);
    }

    let speed = length(motion * t.screen.xy);
    var keep = mix(t.blend.x, t.blend.w, clamp(speed / t.flags.z, 0.0, 1.0));
    var spread = t.flags.y;
    if (sea) {
        keep = min(keep, t.blend.y);
        spread = spread * select(1.2, 0.75, t.went.w == 0.0);
    }
    // From in the sea none of what marked it is seen: her bilge water left a dark box there.
    let marked = select(textureLoad(reactive_tex, px, 0).r, 0.0, t.flags.x < -0.5);
    let reactive = marked * select(1.0, FOLLOWED, runs_by_itself(px));
    keep = keep * (1.0 - reactive * t.blend.z);

    let h = to_ycocg(compress(hist.rgb));
    var clipped = from_ycocg(clip_to_box(h, mean - spread * sigma, mean + spread * sigma));
    // Held in the tight space: in the wide one a glint let all that was stale round it stand.
    if (range > 1.0) { clipped = compress(expand(clipped) / range); }
    let blended = mix(clipped, now, 1.0 - keep);
    let edge = smoothstep(ANEW_EDGE.x, ANEW_EDGE.y, nearest / max(farthest, 1e-9));
    let anew = smoothstep(ANEW.x, ANEW.y, reactive) * (1.0 - edge);
    return vec4<f32>(expand(mix(blended, compress(centre / range), anew)) * range, level);
}
