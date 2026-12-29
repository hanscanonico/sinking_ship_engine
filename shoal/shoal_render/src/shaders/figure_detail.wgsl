// What people's surfaces hold up close (ADR 0163): skin's relief, weaves, patterns, irises, fur.

#import common
#import material
#import shading_models
#import coat

// Metres a texel's brightness stands for: creases and pores are darker than the skin round them.
const SKIN_RELIEF: f32 = 0.0016;
// Past this many texels a pixel the relief is below what it shows.
const SKIN_RELIEF_FADE: vec2<f32> = vec2<f32>(3.0, 8.0);
const SKIN_FLUSHED: vec3<f32> = vec3<f32>(1.0, 0.66, 0.60);
// Patches across the skin's map where its blood lies nearer, broad and fine, and those that shine.
const SKIN_PATCHES: vec3<f32> = vec3<f32>(58.0, 190.0, 96.0);
const SKIN_PATCHED: vec3<f32> = vec3<f32>(0.03, -0.17, -0.20);
const SKIN_SHEEN: f32 = 0.16;
// Tufts and hairs across the skin's map where hair stands in it; their breadth to their length.
const ROOT_ACROSS: vec2<f32> = vec2<f32>(760.0, 2300.0);
const ROOT_LONG: f32 = 0.16;
// How much of the skin they hide, and how unevenly.
const ROOTS_HIDE: f32 = 0.85;
const ROOTS_UNEVEN: f32 = 0.45;
const STUBBLE_SHADE: vec3<f32> = vec3<f32>(0.50, 0.53, 0.58);
// Hairs across the texture: about a millimetre apart.
const STUBBLE_CELLS: f32 = 1300.0;
// Threads lean the normal this far, and differ in tone by so much.
const WEAVE_LEAN: f32 = 0.45;
const WEAVE_FLECK: f32 = 0.22;
// Threads to a pixel between which the weave settles to its mean.
const WEAVE_FADE: vec2<f32> = vec2<f32>(0.2, 0.6);
// Metres to a unit of a coat's own map between which it shows none: it is drawn out there.
const MAP_DRAWN: vec2<f32> = vec2<f32>(1.25, 1.9);
// What a pattern's pale and dark yarns draw the cloth toward.
const PALE_YARN: vec3<f32> = vec3<f32>(0.52, 0.49, 0.43);
const DARK_YARN: f32 = 0.22;
// The brown iris's own linear luminance, as `figure_eyes` has it.
const IRIS_OWN: f32 = 0.05;
// Metres its middle lies under the cornea, and the bend of light into that.
const IRIS_DEEP: f32 = 0.0026;
const EYE_INDEX: f32 = 1.336;
const LID_SHADE: vec3<f32> = vec3<f32>(0.66, 0.3, 0.45);
// The lower lids' wet edges on the skin's map: u, the nose's v, how far to its sides, half as long.
const LID_EDGE: vec4<f32> = vec4<f32>(0.8405, 0.5186, 0.0308, 0.0095);
const LID_EDGE_WIDE: f32 = 0.0015;
const LID_EDGE_SHADE: vec3<f32> = vec3<f32>(0.55, 0.36, 0.34);
const LID_EDGE_WET: f32 = 0.85;
// Cold drives the blood out of wet skin and leaves it in blotches: cells across the map, two sizes.
const SKIN_COLD: vec3<f32> = vec3<f32>(0.90, 0.95, 0.99);
const SKIN_MOTTLED: vec3<f32> = vec3<f32>(1.03, 0.80, 0.76);
const MOTTLES: vec2<f32> = vec2<f32>(27.0, 71.0);
const FUR_FADE: vec2<f32> = vec2<f32>(0.35, 0.9);
// Hairs along and across a lock, and a streak within it: u runs down a face on its map.
const FUR_LOCK: vec2<f32> = vec2<f32>(16.0, 5.0);
const FUR_STREAK: vec2<f32> = vec2<f32>(12.0, 1.3);
// Hairs of a lock to a pixel: the most drawn one by one, and where they settle to their mean.
const LOCK_FINEST: f32 = 0.5;
const LOCK_FADE: vec2<f32> = vec2<f32>(0.5, 1.1);
// That mean, and of a lock's length where the first of its hairs ends and the last does.
const LOCK_FILLS: f32 = 0.54;
const LOCK_ENDS: vec2<f32> = vec2<f32>(0.25, 1.0);
// Of a pixel, what a hair covers to be drawn whole, with depth and motion: less is blended after.
const HAIR_CORE: f32 = 0.7;
// And a lock seen by its mean: they lie several deep, and all of them would be lit for one pixel.
const LOCK_CORE: f32 = 0.3;
// Past this much of it a pixel moves as the hair does, not as what lies behind it.
const HAIR_MOVES: f32 = 0.12;
// Of its colour, what lies under the locks and at their roots; and, over that, each lock's own.
const LOCKS_UNDER: f32 = 0.5;
const LOCK_TONES: vec2<f32> = vec2<f32>(0.78, 0.4);
// Of its shine, short hair's: it lies every way; and how much of its strips it fills.
const SHORT_SHINE: f32 = 0.5;
const SHORT_FILLS: f32 = 0.42;
// The hairs of what they lie on, to a radian about the line they are combed along: tufts to hairs.
const SHEET_HAIRS: array<f32, 3> = array<f32, 3>(24.0, 76.0, 210.0);
const SHEET_PARTS: array<f32, 3> = array<f32, 3>(0.75, 0.9, 0.7);
const SHEET_LONG: f32 = 7.0;
const SHEET_SHINE: f32 = 0.6;
const SHEET_TONES: vec2<f32> = vec2<f32>(0.4, 1.5);
// Strands a soaked lock draws together into, and how tight at its end.
const SOAKED_STRANDS: f32 = 3.0;
const SOAKED_TIGHT: f32 = 1.5;
// Drops on wet skin: cells across its map, by size, and the share of them that hold one.
const DROP_CELLS: vec2<f32> = vec2<f32>(420.0, 180.0);
const DROP_HOLDS: vec2<f32> = vec2<f32>(0.34, 0.15);
const DROP_SPLASHES: f32 = 31.0;
// How steep a drop's rim is, and how much more light its lower half gathers than its upper.
const DROP_RIM: f32 = 0.62;
const DROP_LENS: f32 = 0.16;
// Cells to a pixel between which they are no longer seen one by one.
const DROP_FADE: vec2<f32> = vec2<f32>(0.14, 0.4);
// None is drawn round the nose and the mouth: its u on the map, how far off along it, and across.
const DROP_NONE: vec3<f32> = vec3<f32>(0.892, 0.046, 0.022);
// Of the skin's wetness, what lies between the drops.
const DROP_FILM: f32 = 0.6;
// Those that run: lanes across the map, times down it, the share that do, how fast (a second).
const RUN_LANES: f32 = 78.0;
const RUN_LONG: f32 = 5.0;
const RUN_HOLDS: f32 = 0.4;
const RUN_FAST: f32 = 0.11;
// Half how wide one is, and the line it leaves, of a lane.
const RUN_WIDE: vec2<f32> = vec2<f32>(0.13, 0.05);

const PATTERN_PINSTRIPE: u32 = 1u;
const PATTERN_STRIPE: u32 = 2u;
const PATTERN_HERRINGBONE: u32 = 3u;
const PATTERN_CHECK: u32 = 4u;
const PATTERN_SPOTS: u32 = 5u;
const PATTERN_KNIT: u32 = 6u;
const PATTERN_TAILORED: u32 = 7u;
const PATTERN_QUILTED: u32 = 8u;
// Of a cloth's tangent w past 1, what tells a radian its map is turned from hanging down its v.
const HANG_TURNS: f32 = 0.06;
// A stitch's legs climb this much of its height across it; how dark the hollows between them lie.
const KNIT_CLIMB: f32 = 1.3;
const KNIT_HOLLOW: f32 = 0.45;

struct FigureDetail {
    n: vec3<f32>,
    albedo: vec3<f32>,
    // Of a hair's own brightness, for its highlight.
    tone: f32,
    wet: f32,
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

// Stocking stitch, ribs of V's a unit wide: its slope along u and v, and its height, 0 to 1.
fn knit(t: vec2<f32>) -> vec3<f32> {
    let tau = 6.2831853;
    let x = fract(t.x) - 0.5;
    let a = abs(x);
    let rib = sin(tau * a);
    let turn = tau * (t.y + KNIT_CLIMB * a);
    let leg = 0.62 + 0.38 * cos(turn);
    let down = -0.38 * sin(turn);
    let across = (cos(tau * a) * leg + rib * down * KNIT_CLIMB) * sign(x);
    return vec3<f32>(across, rib * down, rib * leg);
}

// Off the middle of the drop in this cell, in its own radii: over 1 is past its rim.
fn drop_off(at: vec2<f32>, holds: f32, salt: i32) -> vec2<f32> {
    let cell = vec2<i32>(floor(at)) + vec2<i32>(salt, 0);
    let own = shade_hash(cell) / max(holds, 1e-4);
    if (own > 1.0) {
        return vec2<f32>(9.0);
    }
    let middle = vec2<f32>(0.38 + 0.24 * shade_hash(cell + vec2<i32>(57, 113)), 0.38 + 0.24 * shade_hash(cell + vec2<i32>(131, 17)));
    // Longer down the face than across it, as its weight draws it.
    return (fract(at) - middle) / (mix(0.33, 0.12, sqrt(own)) * vec2<f32>(1.15, 1.0));
}

// The same of one that runs down, by fits, and of the line it leaves above it.
fn run_off(uv0: vec2<f32>) -> vec2<f32> {
    let across = uv0.y * RUN_LANES;
    let lane = i32(floor(across));
    let own = shade_hash(vec2<i32>(lane, 211)) / RUN_HOLDS;
    // Down a face alone: on the rest of the map u may lie along anything.
    if (own > 1.0 || abs(uv0.y - LID_EDGE.y) > 0.062 || uv0.x < 0.77 || uv0.x > 0.945) {
        return vec2<f32>(9.0);
    }
    let strays = 0.2 * sin(uv0.x * 67.0 + 43.0 * own) + 0.08 * sin(uv0.x * 211.0 + 17.0 * own);
    let aside = fract(across) - 0.5 - strays;
    let long = g.clock.x * RUN_FAST * (0.5 + own) + 31.0 * own;
    let head = long + 0.12 * sin(long * 7.0);
    // How far over its foremost end this is, in runs; under it, less than nought.
    var over = fract(head - uv0.x * RUN_LONG);
    if (over > 0.9) {
        over -= 1.0;
    }
    let foot = vec2<f32>(-over * RUN_LANES / RUN_LONG * 0.8, aside) / RUN_WIDE.x;
    if (dot(foot, foot) < 1.0 || over < 0.0) {
        return foot;
    }
    // It thins out and breaks into beads the longer ago it was laid.
    let beads = sin(uv0.x * 830.0 + 19.0 * own) + 0.7 * sin(uv0.x * 1490.0 + 7.0 * own);
    let thins = RUN_WIDE.y * (0.9 - over / 0.32 + 0.8 * beads);
    return vec2<f32>(0.0, select(9.0, aside / max(thins, 1e-4), thins > 0.012));
}

// Call where the whole quad runs (derivatives); `hand` is tangent w, by which a cloth hangs.
fn figure_detail(
    n: vec3<f32>, world: vec3<f32>, uv: vec2<f32>, uv1: vec2<f32>, hand: f32, albedo: vec3<f32>, wet: f32,
) -> FigureDetail {
    var o = FigureDetail(n, albedo, 1.0, wet);
    let kind = u32(mat.shading.x + 0.5);
    if (!HAS_SHADING || kind == SHADE_STANDARD) {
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
        o.albedo *= mix(vec3<f32>(1.0), SKIN_FLUSHED, max(2.0 * uv1.y - 1.0, 0.0) * mat.shading.z);
        let rooted = max(1.0 - 2.0 * uv1.y, 0.0) * mat.shading_extra.w;
        var haired = 0.0;
        if (rooted > 0.0) {
            // Thicker here and thinner there, by hairs that run down the map; each to its mean far off.
            let near = 1.0 - smoothstep(vec2<f32>(0.3), vec2<f32>(0.8), span * ROOT_ACROSS);
            let fine = mix(0.5, fur_locks(uv0 * vec2<f32>(ROOT_ACROSS.y * ROOT_LONG, ROOT_ACROSS.y)), near.y);
            let tufts = mix(0.5, fur_locks(uv0 * vec2<f32>(ROOT_ACROSS.x * ROOT_LONG, ROOT_ACROSS.x) + 7.1), near.x);
            let grows = 0.3 * tufts + 0.7 * fine;
            haired = smoothstep(0.1, 1.3, rooted + ROOTS_UNEVEN * (grows - 0.5));
            o.albedo = mix(o.albedo, mat.shading_extra.rgb, ROOTS_HIDE * haired);
        }
        let patches = 0.6 * fur_locks(uv0 * SKIN_PATCHES.x) + 0.4 * fur_locks(uv0 * SKIN_PATCHES.y + 5.3) - 0.5;
        o.albedo *= 1.0 + SKIN_PATCHED * patches;
        o.wet = max(o.wet, SKIN_SHEEN * smoothstep(0.35, 0.95, fur_locks(uv0 * SKIN_PATCHES.z + 11.7)));
        let lid = (uv0.x - LID_EDGE.x) / LID_EDGE_WIDE;
        let along = abs(abs(uv0.y - LID_EDGE.y) - LID_EDGE.z);
        let on_lid = exp(-lid * lid) * (1.0 - smoothstep(LID_EDGE.w, 1.3 * LID_EDGE.w, along));
        o.albedo *= mix(vec3<f32>(1.0), LID_EDGE_SHADE, on_lid);
        let bristle = uv1.x * mat.shading.w;
        if (bristle > 0.0) {
            let at = uv0 * STUBBLE_CELLS;
            let cell = vec2<i32>(floor(at));
            let off = fract(at) - vec2<f32>(0.3 + 0.4 * shade_hash(cell), 0.3 + 0.4 * shade_hash(cell + vec2<i32>(57, 113)));
            let hair = 1.0 - smoothstep(0.12, 0.38, length(off));
            let near = 1.0 - smoothstep(0.35, 0.9, span * STUBBLE_CELLS);
            o.albedo *= mix(vec3<f32>(1.0), STUBBLE_SHADE, bristle * mix(0.5, 0.2 + 0.8 * hair, near));
        }
        if (wet > 0.0) {
            let blood = smoothstep(0.35, 0.75, 0.65 * fur_locks(uv0 * MOTTLES.x + 3.1) + 0.35 * fur_locks(uv0 * MOTTLES.y));
            o.albedo *= mix(vec3<f32>(1.0), mix(SKIN_COLD, SKIN_MOTTLED, blood), wet);
            // More in some places than others, as it splashed there.
            let holds = DROP_HOLDS * wet * smoothstep(0.25, 0.85, fur_locks(uv0 * DROP_SPLASHES));
            var off = drop_off(uv0 * DROP_CELLS.x, holds.x, 0);
            let large = drop_off(uv0 * DROP_CELLS.y, holds.y, 977);
            if (dot(large, large) < dot(off, off)) { off = large; }
            let runs = run_off(uv0);
            if (dot(runs, runs) < min(dot(off, off), 1.2)) { off = runs; }
            let seen = 1.0 - smoothstep(DROP_FADE.x, DROP_FADE.y, span * DROP_CELLS.x);
            let of_nose = length((uv0 - vec2<f32>(DROP_NONE.x, LID_EDGE.y)) / DROP_NONE.yz);
            let there = (1.0 - smoothstep(0.8, 1.08, length(off))) * seen * smoothstep(0.75, 1.1, of_nose);
            if (there > 0.0) {
                let rim = off * (-DROP_RIM * metres_a_unit(dpx, dpy, dux, duy));
                o.n = normalize(mix(o.n, lean(n, dpx, dpy, dux, duy, rim), there));
                o.albedo *= 1.0 + DROP_LENS * there * off.x;
            }
            o.wet = mix(wet * DROP_FILM, 1.0, there);
        }
        // Among hair no film lies whole: a wet scalp that mirrored the sky was a hole in it.
        o.wet = max(o.wet, LID_EDGE_WET * on_lid) * (1.0 - haired);
        return o;
    }
    if (kind == SHADE_HAIR && mat.shading.w > 0.0) {
        if (uv0.y < 0.0) {
            let tone = sheet_tone(uv1, uv0.y);
            o.tone = SHEET_SHINE * tone;
            o.albedo *= LOCKS_UNDER * mix(SHEET_TONES.x, SHEET_TONES.y, tone);
            // It has no strands to break a wet shine up.
            o.wet = 0.0;
            return o;
        }
        let short = uv0.y > 1.5;
        let across = (abs(dux.x) + abs(duy.x)) * strands_tight(uv0, wet);
        let hairs = hairs_drawn(across, short);
        let far = smoothstep(LOCK_FADE.x, LOCK_FADE.y, across * hairs);
        let tone = mix(hair_of(uv0, hairs, wet).z, 0.5, far);
        let lock = LOCK_TONES.x + LOCK_TONES.y * shade_hash(vec2<i32>(i32(floor(uv0.x)), 5));
        o.tone = tone * lock * select(1.0, SHORT_SHINE, short);
        o.albedo *= (0.6 + 0.8 * tone) * lock * mix(LOCKS_UNDER, 1.0, smoothstep(0.0, 0.2, uv0.y));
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
        let off = eye_off(uv0, mat.shading, mat.shading_more);
        // Its iris lies under the cornea, so it is seen moved aside, by as much as it lies deep there.
        let way = refract(normalize(world - g.camera_pos.xyz), n, 1.0 / EYE_INDEX);
        let deep = IRIS_DEEP * max(1.0 - dot(off, off), 0.0) / max(-dot(way, n), 0.4);
        let aside = (way - n * dot(way, n)) * deep;
        let across_x = cross(dpy, n);
        let across_y = cross(n, dpx);
        let area = dot(dpx, across_x);
        let steps = vec2<f32>(dot(aside, across_x), dot(aside, across_y)) / select(area, -1e-16, abs(area) < 1e-16);
        let seen = textureSampleGrad(t_base, s_mat, uv + gx * steps.x + gy * steps.y, gx, gy).rgb * mat.base_color.rgb;
        let d = length(eye_off(uv0 + dux * steps.x + duy * steps.y, mat.shading, mat.shading_more));
        let own = mat.shading_extra.rgb * (figure_luma(seen) / IRIS_OWN);
        // The lids and their lashes shade it: the upper most, the lower and the corners a little.
        let shaded = (1.0 - LID_SHADE.x * smoothstep(0.05, 0.95, -off.y))
            * (1.0 - LID_SHADE.y * smoothstep(0.7, 1.25, off.y))
            * (1.0 - LID_SHADE.z * smoothstep(1.0, 2.1, abs(off.x)));
        o.albedo = mix(own, seen, smoothstep(0.86, 1.0, d)) * shaded;
        return o;
    }
    if (kind == SHADE_CLOTH) {
        let threads = abs(mat.shading_extra.x);
        let pattern = u32(mat.shading_extra.y + 0.5);
        if (threads > 0.0) {
            let t = uv0 * threads;
            var fade = 1.0 - smoothstep(WEAVE_FADE.x, WEAVE_FADE.y, span * threads);
            // Drawn out over a shoulder, a map in metres makes ropes of its threads.
            if (fade > 0.0 && (pattern == PATTERN_TAILORED || pattern == PATTERN_QUILTED)) {
                fade *= 1.0 - smoothstep(MAP_DRAWN.x, MAP_DRAWN.y, most_a_unit(dpx, dpy, dux, duy));
            }
            if (fade > 0.0) {
                var lie: vec2<f32>;
                if (pattern == PATTERN_KNIT) {
                    let stitch = knit(t);
                    lie = stitch.xy * 1.5;
                    o.albedo *= 1.0 + KNIT_HOLLOW * fade * (stitch.z - 0.6);
                } else if (mat.shading_extra.x < 0.0) {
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
        let worn = garment_at(uv1);
        if (pattern == PATTERN_TAILORED || pattern == PATTERN_QUILTED) {
            // Their maps are in metres, upside down.
            let at = vec2<f32>(uv0.x, 1.0 - uv0.y);
            var lie: CoatLie;
            if (pattern == PATTERN_QUILTED) {
                lie = belt_lie(at, span);
            } else {
                lie = coat_lie(at, worn.limb == WORN_SLEEVE, span);
                if (mat.shading_more.w > 0.0 && (worn.limb == WORN_SLEEVE || at.y > COAT_FOLDS_OVER)) {
                    let up = vec2<f32>(1.0, -1.0);
                    let folded = draped(Garment(worn.limb, at), dux * up, duy * up);
                    lie = CoatLie(lie.slope + folded.slope, lie.shade * folded.shade);
                }
            }
            o.n = lean(o.n, dpx, dpy, dux, duy, vec2<f32>(lie.slope.x, -lie.slope.y));
            o.albedo *= lie.shade;
            return o;
        }
        if (pattern > 0u && pattern != PATTERN_KNIT) {
            let turn = (abs(hand) - 1.0) / HANG_TURNS;
            let hang = vec2<f32>(sin(turn), cos(turn));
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
        let wx = dpdx(uv1) * vec2<f32>(4.0 * WORN_WIDE, WORN_HIGH);
        let wy = dpdy(uv1) * vec2<f32>(4.0 * WORN_WIDE, WORN_HIGH);
        if (mat.shading_more.w > 0.0 && worn.limb != WORN_PLAIN) {
            let lie = garment_lie(worn, wet, wx, wy);
            o.n = lean(o.n, dpx, dpy, wx, wy, lie.slope * mat.shading_more.w);
            o.albedo *= mix(1.0, lie.shade, mat.shading_more.w);
        }
    }
    return o;
}

// Metres to a unit of uv here: makes a slope given per metre one per unit of uv.
fn metres_a_unit(dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>) -> f32 {
    return (length(dpx) + length(dpy)) / max(length(dux) + length(duy), 1e-9);
}

// The most metres a unit of uv lies over here, whichever way.
fn most_a_unit(dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>) -> f32 {
    let det = dux.x * duy.y - dux.y * duy.x;
    let u = (dpx * duy.y - dpy * dux.y) / select(det, 1e-16, abs(det) < 1e-16);
    let v = (dpy * dux.x - dpx * duy.x) / select(det, 1e-16, abs(det) < 1e-16);
    let uu = dot(u, u);
    let vv = dot(v, v);
    let uv = dot(u, v);
    return sqrt(0.5 * (uu + vv + sqrt((uu - vv) * (uu - vv) + 4.0 * uv * uv)));
}

fn fur_locks(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let low = mix(shade_hash(c), shade_hash(c + vec2<i32>(1, 0)), f.x);
    let high = mix(shade_hash(c + vec2<i32>(0, 1)), shade_hash(c + vec2<i32>(1, 1)), f.x);
    return mix(low, high, f.y);
}

// Hairs a lock is drawn with, `across` locks to a pixel: by twos where each is finer than it shows.
fn hairs_drawn(across: f32, short: bool) -> f32 {
    // A strip of short ones holds too few of them to do with fewer: past that they settle to a mean.
    if (short) { return mat.shading.w; }
    let fine = log2(max(across * mat.shading.w / LOCK_FINEST, 1.0));
    return max(mat.shading.w * exp2(-ceil(min(fine, 3.0))), 2.0);
}

fn along_noise(x: f32, salt: i32) -> f32 {
    let cell = i32(floor(x));
    let low = shade_hash(vec2<i32>(cell, salt));
    return mix(low, shade_hash(vec2<i32>(cell + 1, salt)), smoothstep(0.0, 1.0, fract(x)));
}

// How light the hairs lie here in what locks lie on: `turns`, about the line they are combed along.
fn sheet_tone(turns: vec2<f32>, along: f32) -> f32 {
    let round = turns * 2.0 - 1.0;
    let wide = length(dpdx(round)) + length(dpdy(round));
    if (dot(turns, turns) < 1e-4) {
        return 0.5;
    }
    let turn = atan2(round.y, round.x) + 0.012 * sin(along * 11.0 + 3.0 * round.x);
    var tone = 0.5;
    for (var k = 0; k < 3; k++) {
        let hairs = SHEET_HAIRS[k];
        let seen = 1.0 - smoothstep(0.35, 1.1, wide * hairs);
        // Each starts and ends somewhere: no line runs from the brow to the nape.
        let lies = along_noise(turn * hairs, 11 + k);
        let begins = along_noise(along * SHEET_LONG + 40.0 * along_noise(floor(turn * hairs), 23 + k), 31 + k);
        tone += SHEET_PARTS[k] * seen * (0.65 * lies + 0.35 * begins - 0.5);
    }
    return saturate(tone);
}

// How far along its lock a hair is: two over its v is a short one.
fn along_lock(told: vec2<f32>) -> f32 {
    return told.y - select(0.0, 2.0, told.y > 1.5);
}

// How far across it: they stray together along the strip, and a few cross its edge.
fn across_lock(told: vec2<f32>) -> f32 {
    let lock = i32(floor(told.x));
    let bends = 3.0 + 4.0 * shade_hash(vec2<i32>(lock, 1));
    let turn = 6.2831853 * shade_hash(vec2<i32>(lock, 2));
    return fract(told.x) + 0.045 * sin(along_lock(told) * bends + turn);
}

// How many times its width a soaked strand has for room; water never draws short hairs together.
fn strands_tight(told: vec2<f32>, wet: f32) -> f32 {
    return 1.0 + select(SOAKED_TIGHT * wet * smoothstep(0.02, 0.6, told.y), 0.0, told.y > 1.5);
}

// How much of the pixel a soaked lock's strands cover here, `across` locks to a pixel.
fn strands_cover(told: vec2<f32>, across: f32, tight: f32) -> f32 {
    let w = max(across * SOAKED_STRANDS, 1e-3);
    let gap = 0.5 - 0.5 / tight;
    let off = 0.5 - abs(fract(across_lock(told) * SOAKED_STRANDS) - 0.5);
    let bare = clamp((gap - off) / w + 0.5, 0.0, 1.0) * min(2.0 * gap / w, 1.0);
    return 1.0 - mix(bare, 2.0 * gap, smoothstep(LOCK_FADE.x, LOCK_FADE.y, w));
}

// A lock's hair here: how far off its middle and half how wide, of a hair's room; its tone.
fn hair_of(told: vec2<f32>, hairs: f32, wet: f32) -> vec3<f32> {
    let at = vec2<f32>(told.x, along_lock(told));
    let lock = i32(floor(at.x));
    var across = across_lock(told) * hairs;
    var strand = -1;
    if (wet > 0.0 && told.y <= 1.5) {
        let x = across_lock(told) * SOAKED_STRANDS;
        strand = i32(floor(x));
        let drawn = clamp((fract(x) - 0.5) * strands_tight(told, wet), -0.499, 0.499);
        across = (floor(x) + 0.5 + drawn) / SOAKED_STRANDS * hairs;
    }
    let own = vec2<i32>(lock * 64 + i32(floor(across)), 3);
    // Drawn together they end together: each by itself, a strand broke where fewer are drawn of it.
    let ends = select(own, vec2<i32>(lock * 64 + strand, 4), strand >= 0);
    let root = 0.08 * shade_hash(ends);
    let tip = 0.55 + 0.45 * shade_hash(ends + vec2<i32>(0, 31));
    let life = smoothstep(root, root + 0.04, at.y) * (1.0 - smoothstep(tip - 0.3, tip, at.y));
    // As many hairs in less room: a soaked strand is all but whole.
    let wide = (0.17 + 0.2 * shade_hash(own + vec2<i32>(0, 57))) * sqrt(life) * strands_tight(told, wet);
    let middle = 0.5 + 0.24 * (shade_hash(own + vec2<i32>(0, 83)) - 0.5);
    return vec3<f32>(abs(fract(across) - middle), wide, shade_hash(own + vec2<i32>(0, 113)));
}

// Of a pixel, what the hair met last covers to be drawn whole.
var<private> hair_core: f32 = HAIR_CORE;

// How much of the pixel a lock's hairs cover here.
fn lock_cover(at: vec2<f32>, wet: f32) -> f32 {
    let across = fwidth(at.x);
    // What locks lie on: half its number's fraction is how much of it is there, less at its line.
    if (at.y < 0.0) {
        return min(2.0 * fract(at.x), 1.0);
    }
    let short = at.y > 1.5;
    let tight = strands_tight(at, wet);
    let hairs = hairs_drawn(across * tight, short);
    let w = max(across * tight * hairs, 1e-3);
    let hair = hair_of(at, hairs, wet);
    let near = clamp((hair.y - hair.x) / w + 0.5, 0.0, 1.0) * min(2.0 * hair.y / w, 1.0);
    // Their mean is the lock's, not that of the hair met here: finer than a pixel, that is noise.
    let along = along_lock(at);
    let there = smoothstep(0.0, 0.12, along) * (1.0 - smoothstep(LOCK_ENDS.x, LOCK_ENDS.y, along));
    let far = min(LOCK_FILLS * tight, 1.0) * sqrt(there) * select(1.0, SHORT_FILLS, short);
    let meant = smoothstep(LOCK_FADE.x, LOCK_FADE.y, w);
    hair_core = mix(HAIR_CORE, LOCK_CORE, select(meant, 0.0, short));
    return mix(near, far, meant) * strands_cover(at, across, tight);
}

// Hair whose edges are blended over the picture (ADR 0447): `Hair::sheer` or `Hair::locks`.
fn hair_fringed() -> bool {
    return u32(mat.shading.x + 0.5) == SHADE_HAIR && max(mat.shading.z, mat.shading.w) > 0.0;
}

// How much of the pixel such hair covers; `alpha` its picture's, that a lock has none of.
fn hair_cover(uv: vec2<f32>, alpha: f32, wet: f32) -> f32 {
    if (mat.shading.w > 0.0) {
        return lock_cover(figure_uv(uv), wet);
    }
    return alpha;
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
