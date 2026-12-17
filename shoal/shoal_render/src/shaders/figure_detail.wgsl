// What people's surfaces hold up close (ADR 0163): skin's relief, weaves, patterns, irises, fur.

#import common
#import material
#import shading_models

// Metres a texel's brightness stands for: creases and pores are darker than the skin round them.
const SKIN_RELIEF: f32 = 0.0016;
// Past this many texels a pixel the relief is below what it shows.
const SKIN_RELIEF_FADE: vec2<f32> = vec2<f32>(3.0, 8.0);
const SKIN_FLUSHED: vec3<f32> = vec3<f32>(1.0, 0.66, 0.60);
const STUBBLE_SHADE: vec3<f32> = vec3<f32>(0.50, 0.53, 0.58);
// Hairs across the texture: about a millimetre apart.
const STUBBLE_CELLS: f32 = 1300.0;
// Threads lean the normal this far, and differ in tone by so much.
const WEAVE_LEAN: f32 = 0.45;
const WEAVE_FLECK: f32 = 0.22;
// Threads to a pixel between which the weave settles to its mean.
const WEAVE_FADE: vec2<f32> = vec2<f32>(0.2, 0.6);
// What a pattern's pale and dark yarns draw the cloth toward.
const PALE_YARN: vec3<f32> = vec3<f32>(0.52, 0.49, 0.43);
const DARK_YARN: f32 = 0.22;
// The brown iris's own linear luminance, as `figure_eyes` has it.
const IRIS_OWN: f32 = 0.05;
const FUR_FADE: vec2<f32> = vec2<f32>(0.35, 0.9);
// Hairs along and across a lock, and a streak within it: u runs down a face on its map.
const FUR_LOCK: vec2<f32> = vec2<f32>(16.0, 5.0);
const FUR_STREAK: vec2<f32> = vec2<f32>(12.0, 1.3);

const PATTERN_PINSTRIPE: u32 = 1u;
const PATTERN_STRIPE: u32 = 2u;
const PATTERN_HERRINGBONE: u32 = 3u;
const PATTERN_CHECK: u32 = 4u;
const PATTERN_SPOTS: u32 = 5u;

struct FigureDetail {
    n: vec3<f32>,
    albedo: vec3<f32>,
    // Of a hair's own brightness, for its highlight.
    tone: f32,
};

fn figure_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn figure_uv(uv: vec2<f32>) -> vec2<f32> {
    let scale = select(mat.uv_xform.xy, vec2<f32>(1.0), abs(mat.uv_xform.xy) < vec2<f32>(1e-6));
    return (uv - mat.uv_xform.zw) / scale;
}

// `n` leant by a height's slope, metres per unit of uv (Mikkelsen's surface gradient).
fn lean(n: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>, slope: vec2<f32>) -> vec3<f32> {
    let det = dux.x * duy.y - dux.y * duy.x;
    if (abs(det) < 1e-16) {
        return n;
    }
    // Screen axes to uv, then the height's slope along each screen axis.
    let hx = dot(slope, dux);
    let hy = dot(slope, duy);
    let across_x = cross(dpy, n);
    let across_y = cross(n, dpx);
    let area = dot(dpx, across_x);
    if (abs(area) < 1e-16) {
        return n;
    }
    let grad = (across_x * hx + across_y * hy) / area;
    // Never past some 50 degrees: a seam in the uv would stand on edge.
    let steep = length(grad);
    return normalize(n - grad * min(1.0, 1.2 / max(steep, 1e-6)));
}

// Bars `duty` wide at each whole `x`, meant over `w`: no moire however far off.
fn bars(x: f32, duty: f32, w: f32) -> f32 {
    let span = max(w, 1e-4);
    let a = x - 0.5 * span;
    let b = x + 0.5 * span;
    let ia = floor(a) * duty + min(fract(a), duty);
    let ib = floor(b) * duty + min(fract(b), duty);
    return clamp((ib - ia) / span, 0.0, 1.0);
}

// The share of a pattern's own yarn at `p`, in repeats.
fn pattern_yarn(kind: u32, p: vec2<f32>, w: vec2<f32>) -> f32 {
    if (kind == PATTERN_PINSTRIPE) {
        return bars(p.x, 0.09, w.x);
    }
    if (kind == PATTERN_STRIPE) {
        return bars(p.x, 0.32, w.x);
    }
    if (kind == PATTERN_HERRINGBONE) {
        let zig = p.y * 4.0 + abs(fract(p.x) - 0.5) * 4.0;
        return bars(zig, 0.5, w.y * 4.0 + w.x * 4.0);
    }
    if (kind == PATTERN_CHECK) {
        let wide = 0.5 * (bars(p.x, 0.4, w.x) + bars(p.y, 0.4, w.y));
        let fine = max(bars(p.x + 0.3, 0.06, w.x), bars(p.y + 0.3, 0.06, w.y));
        return max(wide, fine);
    }
    if (kind == PATTERN_SPOTS) {
        let row = floor(p.y);
        let at = fract(vec2<f32>(p.x + 0.5 * (row - 2.0 * floor(row * 0.5)), p.y)) - 0.5;
        let wide = max(w.x, w.y);
        let spot = 1.0 - smoothstep(0.22 - 0.5 * wide, 0.22 + 0.5 * wide, length(at));
        return mix(spot, 0.15, smoothstep(0.4, 1.0, wide));
    }
    return 0.0;
}

// Call where the whole quad runs (derivatives); a standard material leaves at once.
fn figure_detail(
    n: vec3<f32>, world: vec3<f32>, uv: vec2<f32>, uv1: vec2<f32>, albedo: vec3<f32>,
) -> FigureDetail {
    var o = FigureDetail(n, albedo, 1.0);
    let kind = u32(mat.shading.x + 0.5);
    if (kind == SHADE_STANDARD) {
        return o;
    }
    let uv0 = figure_uv(uv);
    let dpx = dpdx(world);
    let dpy = dpdy(world);
    let dux = dpdx(uv0);
    let duy = dpdy(uv0);
    let span = max(length(dux), length(duy));
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    if (kind == SHADE_SKIN) {
        let texel = 1.0 / f32(textureDimensions(t_base).x);
        let fade = 1.0 - smoothstep(SKIN_RELIEF_FADE.x, SKIN_RELIEF_FADE.y, span / texel);
        if (mat.shading.y > 0.0 && fade > 0.0) {
            let s = max(texel, 0.5 * span);
            let hl = figure_luma(textureSampleGrad(t_base, s_mat, uv - vec2<f32>(s, 0.0), gx, gy).rgb);
            let hr = figure_luma(textureSampleGrad(t_base, s_mat, uv + vec2<f32>(s, 0.0), gx, gy).rgb);
            let hd = figure_luma(textureSampleGrad(t_base, s_mat, uv - vec2<f32>(0.0, s), gx, gy).rgb);
            let hu = figure_luma(textureSampleGrad(t_base, s_mat, uv + vec2<f32>(0.0, s), gx, gy).rgb);
            let slope = vec2<f32>(hr - hl, hu - hd) * (SKIN_RELIEF * mat.shading.y * fade / (2.0 * s));
            o.n = lean(n, dpx, dpy, dux, duy, slope);
        }
        o.albedo *= mix(vec3<f32>(1.0), SKIN_FLUSHED, uv1.y * mat.shading.z);
        let bristle = uv1.x * mat.shading.w;
        if (bristle > 0.0) {
            let at = uv0 * STUBBLE_CELLS;
            let cell = vec2<i32>(floor(at));
            let off = fract(at) - vec2<f32>(0.3 + 0.4 * shade_hash(cell), 0.3 + 0.4 * shade_hash(cell + vec2<i32>(57, 113)));
            let hair = 1.0 - smoothstep(0.12, 0.38, length(off));
            let near = 1.0 - smoothstep(0.35, 0.9, span * STUBBLE_CELLS);
            o.albedo *= mix(vec3<f32>(1.0), STUBBLE_SHADE, bristle * mix(0.5, 0.2 + 0.8 * hair, near));
        }
        return o;
    }
    if (kind == SHADE_HAIR && mat.shading.y > 0.0) {
        // Dark at the roots, each lock a tone of its own.
        let at = uv0 * mat.shading.y;
        let tone = 0.65 + 0.35 * fur_locks(at / FUR_LOCK) + 0.35 * fur_locks(at / FUR_STREAK);
        o.tone = 0.5 * tone * smoothstep(0.0, 0.9, uv1.x);
        o.albedo *= mix(0.35, 1.0, smoothstep(0.0, 0.75, uv1.x)) * tone;
        return o;
    }
    if (kind == SHADE_EYE && mat.shading_extra.w > 0.0) {
        let d = min(distance(uv0, mat.shading.yz), distance(uv0, vec2<f32>(mat.shading.w, mat.shading_more.x)))
            / max(mat.shading_more.y, 1e-4);
        let own = mat.shading_extra.rgb * (figure_luma(albedo) / IRIS_OWN);
        o.albedo = mix(own, albedo, smoothstep(0.86, 1.0, d));
        return o;
    }
    if (kind == SHADE_CLOTH) {
        let threads = abs(mat.shading_extra.x);
        if (threads > 0.0) {
            let t = uv0 * threads;
            let fade = 1.0 - smoothstep(WEAVE_FADE.x, WEAVE_FADE.y, span * threads);
            if (fade > 0.0) {
                var lie: vec2<f32>;
                if (mat.shading_extra.x < 0.0) {
                    // Twill: ridges a yarn steps aside every row.
                    lie = vec2<f32>(0.7, 0.7) * cos(6.2831853 * (t.x + t.y) * 0.5);
                } else {
                    lie = vec2<f32>(cos(6.2831853 * t.x), cos(6.2831853 * t.y));
                }
                o.n = lean(n, dpx, dpy, dux, duy, lie * (WEAVE_LEAN * fade * mat.shading_more.z) * metres_a_unit(dpx, dpy, dux, duy));
                let cell = vec2<i32>(floor(t * vec2<f32>(1.0, 0.25)));
                o.albedo *= 1.0 + (shade_hash(cell) - 0.5) * WEAVE_FLECK * fade;
            }
        }
        let pattern = u32(mat.shading_extra.y + 0.5);
        if (pattern > 0u) {
            // uv1 holds the way the cloth hangs, unmarked as it is laid.
            let marked = uv1 * 2.0 - 1.0;
            let hang = select(normalize(marked), vec2<f32>(0.0, 1.0), uv1.x + uv1.y < 0.01);
            let laid = uv0 * mat.shading_extra.z;
            let p = vec2<f32>(laid.x * hang.y - laid.y * hang.x, dot(laid, hang));
            let w = abs(mat.shading_extra.z) * vec2<f32>(
                abs(dux.x * hang.y - dux.y * hang.x) + abs(duy.x * hang.y - duy.y * hang.x),
                abs(dot(dux, hang)) + abs(dot(duy, hang)),
            );
            let yarn = pattern_yarn(pattern, p, w) * abs(mat.shading_extra.w);
            let toward = select(o.albedo * DARK_YARN, PALE_YARN, mat.shading_extra.w > 0.0);
            o.albedo = mix(o.albedo, toward, yarn);
        }
    }
    return o;
}

// Metres to a unit of uv here: makes a slope given per metre one per unit of uv.
fn metres_a_unit(dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>) -> f32 {
    return (length(dpx) + length(dpy)) / max(length(dux) + length(duy), 1e-9);
}

fn fur_locks(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let low = mix(shade_hash(c), shade_hash(c + vec2<i32>(1, 0)), f.x);
    let high = mix(shade_hash(c + vec2<i32>(0, 1)), shade_hash(c + vec2<i32>(1, 1)), f.x);
    return mix(low, high, f.y);
}

// Fur's shells: uv1 x how far out a shell stands, y how thick it grows; prepass and lit alike.
fn fur_parted(uv: vec2<f32>, uv1: vec2<f32>, frag: vec2<f32>) -> bool {
    let cells = mat.shading.y;
    if (u32(mat.shading.x + 0.5) != SHADE_HAIR || cells <= 0.0) {
        return false;
    }
    let at = figure_uv(uv) * cells;
    let w = fwidth(at);
    let far = smoothstep(FUR_FADE.x, FUR_FADE.y, max(w.x, w.y));
    let cell = vec2<i32>(floor(at));
    let grows = shade_hash(cell);
    let off = fract(at) - vec2<f32>(0.3 + 0.4 * shade_hash(cell + vec2<i32>(57, 113)), 0.3 + 0.4 * shade_hash(cell + vec2<i32>(131, 17)));
    // Each tapers to its tip, and few reach the whole length.
    let lock = 0.55 + 0.45 * fur_locks(at / FUR_LOCK);
    let reach = lock * (0.7 + 0.3 * shade_hash(cell + vec2<i32>(211, 89)));
    let wide = 0.7 * sqrt(max(0.0, 1.0 - uv1.x / reach));
    // Rounded off toward its edges: the outer shells need thicker growth.
    let edge = 0.85 * uv1.x / lock;
    let mean = smoothstep(edge, edge + 0.3, uv1.y);
    let strand = select(0.0, 0.5 + (wide - length(off)), grows < mean && uv1.x < reach);
    let px = vec2<i32>(frag) & vec2<i32>(63);
    let rank = fract(textureLoad(blue_noise, px, 0).r + 0.618034 * g.clock.y);
    return mix(strand, mean, far) < mix(0.5, rank, far);
}
