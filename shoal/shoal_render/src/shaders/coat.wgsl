// A heavy coat's folds, seams and nap, a lifebelt's quilting (ADR 0369), in metres of their maps.

#import material
#import shading_models

// Round its body, and round a sleeve.
const COAT_ROUND: f32 = 1.037;
const COAT_SLEEVE: f32 = 0.36;
// The crook of its arm, round a sleeve from its top.
const COAT_CROOK: f32 = 0.09;
// Under it lie the collar and the pockets, which do not fold.
const COAT_FOLDS_OVER: f32 = 0.2;
// The lapels lie over this, their edge at the second; metres in from it they are stitched.
const COAT_LAPELS: vec2<f32> = vec2<f32>(0.1, 0.105);
const COAT_STITCH: f32 = 0.008;
// Metres a tuft of its nap is across, the fine and the coarse, and how far each stands.
const COAT_NAP: vec2<f32> = vec2<f32>(0.0034, 0.0105);
const COAT_NAP_HIGH: vec2<f32> = vec2<f32>(0.00007, 0.00016);
// A fold's height over which its hollow is a shade darker than its back.
const COAT_DEEP: f32 = 0.011;

// Any other garment's map, in uv1: metres round it that a quarter of its x tells apart, and up it.
const WORN_WIDE: f32 = 2.4;
const WORN_HIGH: f32 = 2.0;
// What it is there, a body being 0; the right side's limb lies two rounds further.
const WORN_SLEEVE: u32 = 1u;
const WORN_LEG: u32 = 2u;
const WORN_PLAIN: u32 = 3u;
const WORN_LEG_ROUND: f32 = 0.4;
// Metres to a pixel between which its smallest creases are no longer seen.
const WORN_FADE: vec2<f32> = vec2<f32>(0.002, 0.006);

// Its folds' picture (tools/figures/film_folds.py): metres to a texel, texels, those past an edge.
const FOLDS_TEXEL: f32 = 0.0024;
const FOLDS_SIZE: vec2<f32> = vec2<f32>(1024.0, 512.0);
const FOLDS_GUTTER: f32 = 8.0;
// The slope of a full channel.
const FOLDS_STEEPEST: f32 = 1.6;
// From where to where along it each piece goes, and its corner; the right side's limb by itself.
const FOLDS_TRUNK: vec4<f32> = vec4<f32>(0.705, 1.475, 0.0, 0.0);
const FOLDS_LEG_L: vec4<f32> = vec4<f32>(0.055, 0.965, 448.0, 0.0);
const FOLDS_LEG_R: vec4<f32> = vec4<f32>(0.055, 0.965, 632.0, 0.0);
const FOLDS_SLEEVE_L: vec4<f32> = vec4<f32>(0.195, 0.655, 816.0, 0.0);
const FOLDS_SLEEVE_R: vec4<f32> = vec4<f32>(0.195, 0.655, 816.0, 208.0);

// A lifebelt's map is its canvas laid out from its hem (film_wear.py), its back from here on.
const BELT_BEHIND: f32 = 2.0;
// Its blocks of cork: the middle of one to a side and up, a row to the next, half of one.
const BELT_BLOCK: vec2<f32> = vec2<f32>(0.1003, 0.2584);
const BELT_ROW: f32 = 0.1676;
const BELT_HALF: vec2<f32> = vec2<f32>(0.0923, 0.0778);
// Its canvas's edge to a side, the inner one of a strap, and the top of its breast.
const BELT_EDGE: vec3<f32> = vec3<f32>(0.2046, 0.1003, 0.5168);
// Metres in from an edge it is sewn down, from a stitch to the next, half how wide one is.
const BELT_SEWN: vec3<f32> = vec3<f32>(0.0075, 0.0060, 0.0008);

struct CoatLie {
    // Of its surface, along its map.
    slope: vec2<f32>,
    // Times its cloth's own colour.
    shade: f32,
};

// Smooth noise, -1 to 1, a cell to a unit.
fn swell(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let low = mix(shade_hash(c), shade_hash(c + vec2<i32>(1, 0)), s.x);
    let high = mix(shade_hash(c + vec2<i32>(0, 1)), shade_hash(c + vec2<i32>(1, 1)), s.x);
    return 2.0 * mix(low, high, s.y) - 1.0;
}

// A fold's back, rounded, where the noise passes nothing: 0 between folds, 1 along one.
fn fold(p: vec2<f32>) -> f32 {
    let n = swell(p);
    let back = 1.0 - min(1.0, 1.6 * sqrt(n * n + 0.012));
    return back * (0.55 + 0.45 * back);
}

fn stitched(off: f32, wide: f32) -> f32 {
    let d = off / wide;
    return -exp(-d * d);
}

// Deeper to the hem of what hangs from a waist.
fn flutes(at: vec2<f32>) -> f32 {
    return smoothstep(1.0, 0.72, at.y)
        * swell(vec2<f32>(at.x / 0.062 + 0.5 * swell(at * 4.0), at.y * 1.1 + 9.0));
}

// Metres it stands out, with its seams; `at` is round it from its front's middle, and up.
fn body_folds(at: vec2<f32>) -> f32 {
    let m = abs(at.x - COAT_ROUND * round(at.x / COAT_ROUND));
    var high = 0.0075 * flutes(at);
    high += 0.0016 * stitched(m - 0.262, 0.0022) * smoothstep(1.22, 1.18, at.y);
    // Along its flap's edge, whose map begins at 0.4, and down its back.
    high += 0.0015 * stitched(m - 0.409, 0.0018);
    return high + 0.0010 * stitched(at.y - 0.436, 0.0016);
}

// Pressed flat, but a little full toward where it is folded back.
fn lapel_folds(at: vec2<f32>) -> f32 {
    let inward = at.y - COAT_LAPELS.y;
    return 0.0016 * stitched(inward - COAT_STITCH, 0.0016) + 0.0022 * swell(at / 0.085 + 41.0);
}

// The seams of a sleeve; `at` is round it, and out along the arm.
fn sleeve_folds(at: vec2<f32>) -> f32 {
    let from_crook = abs(fract((at.x - COAT_CROOK) / COAT_SLEEVE + 0.5) - 0.5) * COAT_SLEEVE;
    return 0.0020 * stitched(at.y - 0.205, 0.003) + 0.0013 * stitched(from_crook - 0.12, 0.002)
        + 0.0020 * stitched(at.y - 0.604, 0.0025);
}

// Where a corner lies on what is worn (figure_shading.rs, `LaidOut`): round it, and along it.
struct Garment {
    limb: u32,
    at: vec2<f32>,
};

fn garment_at(uv1: vec2<f32>) -> Garment {
    let limb = min(floor(uv1.x * 4.0), 3.0);
    return Garment(u32(limb), vec2<f32>((uv1.x * 4.0 - limb - 0.5) * WORN_WIDE, uv1.y * WORN_HIGH));
}

// How cloth on that limb was found to fold there; `wx` and `wy` are its map's steps to a pixel.
fn draped(w: Garment, wx: vec2<f32>, wy: vec2<f32>) -> CoatLie {
    var round_it = COAT_ROUND;
    var piece = FOLDS_TRUNK;
    if (w.limb == WORN_SLEEVE) {
        round_it = COAT_SLEEVE;
        piece = select(FOLDS_SLEEVE_L, FOLDS_SLEEVE_R, w.at.x > round_it);
    } else if (w.limb == WORN_LEG) {
        round_it = WORN_LEG_ROUND;
        piece = select(FOLDS_LEG_L, FOLDS_LEG_R, w.at.x > round_it);
    }
    let texel = vec2<f32>(fract(w.at.x / round_it) * round_it, piece.y - clamp(w.at.y, piece.x, piece.y)) / FOLDS_TEXEL;
    let a_metre = vec2<f32>(1.0, -1.0) / (FOLDS_TEXEL * FOLDS_SIZE);
    let told = textureSampleGrad(t_wear, s_wear, (piece.zw + FOLDS_GUTTER + texel) / FOLDS_SIZE, wx * a_metre, wy * a_metre).rgb;
    // The little light in a crease is less again for the cloth's own colour, met more than once.
    return CoatLie((2.0 * told.rg - 1.0) * FOLDS_STEEPEST, 1.05 * told.b * sqrt(told.b));
}

// Too small for that: creases all over, clinging where it is soaked, and a skirt's flutes.
fn crumples(w: Garment, wet: f32) -> f32 {
    let small = fold(vec2<f32>(w.at.x + 0.35 * w.at.y, w.at.y - 0.2 * w.at.x) / vec2<f32>(0.034, 0.10) + 23.0);
    let high = mix(0.0008, 0.0034, wet) * small;
    if (w.limb != 0u || w.at.y > 0.8) { return high; }
    return high + 0.0085 * smoothstep(0.8, 0.66, w.at.y) * flutes(w.at);
}

// A jacket's, a blouse's, a skirt's or trousers'.
fn garment_lie(w: Garment, wet: f32, wx: vec2<f32>, wy: vec2<f32>) -> CoatLie {
    var lie = draped(w, wx, wy);
    let span = max(length(wx), length(wy));
    let near = 1.0 - smoothstep(WORN_FADE.x, WORN_FADE.y, span);
    if (near > 0.0) {
        let step = max(0.0015, 0.75 * span);
        let here = crumples(w, wet);
        lie.slope += near / step * vec2<f32>(
            crumples(Garment(w.limb, w.at + vec2<f32>(step, 0.0)), wet) - here,
            crumples(Garment(w.limb, w.at + vec2<f32>(0.0, step)), wet) - here,
        );
    }
    return lie;
}

fn coat_folds(at: vec2<f32>, sleeve: bool) -> f32 {
    if (sleeve) {
        return sleeve_folds(at);
    }
    if (at.y > COAT_FOLDS_OVER) {
        return body_folds(at);
    }
    return select(0.0, lapel_folds(at), at.y > COAT_LAPELS.x);
}

fn coat_nap(at: vec2<f32>, shown: vec2<f32>) -> f32 {
    return COAT_NAP_HIGH.x * shown.x * swell(at / COAT_NAP.x)
        + COAT_NAP_HIGH.y * shown.y * swell(at / COAT_NAP.y + 5.0);
}

// `span`: metres to a pixel.
fn coat_lie(at: vec2<f32>, sleeve: bool, span: f32) -> CoatLie {
    let step = max(0.0012, 0.75 * span);
    let shown = 1.0 - smoothstep(COAT_NAP * 0.25, COAT_NAP * 0.8, vec2<f32>(span));
    let here = coat_folds(at, sleeve);
    let nap = coat_nap(at, shown);
    let round_it = at + vec2<f32>(step, 0.0);
    let up = at + vec2<f32>(0.0, step);
    let slope = vec2<f32>(
        coat_folds(round_it, sleeve) - here + coat_nap(round_it, shown) - nap,
        coat_folds(up, sleeve) - here + coat_nap(up, shown) - nap,
    ) / step;
    let deep = mix(0.76, 1.10, smoothstep(-0.7, 1.0, here / COAT_DEEP * 1.6));
    return CoatLie(slope, deep * (1.0 + 0.07 * swell(at / COAT_NAP.y + 5.0) * shown.y));
}

// Metres in from a block's edges, to its side and up; past its breast's top there is no block.
fn belt_in(at: vec2<f32>) -> vec2<f32> {
    let row = BELT_ROW * clamp(round((at.y - BELT_BLOCK.y) / BELT_ROW), -1.0, 1.0);
    return BELT_HALF - abs(vec2<f32>(abs(at.x) - BELT_BLOCK.x, at.y - BELT_BLOCK.y - row));
}

// Metres to the nearest line it is sewn along, and how far along that it is.
fn belt_sewn(at: vec2<f32>) -> vec2<f32> {
    let m = abs(at.x);
    let strap = at.y > BELT_EDGE.z;
    var line = vec2<f32>(BELT_EDGE.x - BELT_SEWN.x - m, at.y);
    if (strap) {
        let inner = m - BELT_EDGE.y - BELT_SEWN.x;
        return select(line, vec2<f32>(inner, at.y), abs(inner) < abs(line.x));
    }
    let row = (at.y - BELT_BLOCK.y) / BELT_ROW;
    let seam = BELT_BLOCK.y + BELT_ROW * (clamp(floor(row), -1.0, 0.0) + 0.5);
    for (var k = 0u; k < 4u; k = k + 1u) {
        var other = vec2<f32>(at.x, at.y);
        if (k == 1u) { other = vec2<f32>(at.y - seam, at.x); }
        if (k == 2u) { other = vec2<f32>(at.y - BELT_SEWN.x, at.x); }
        if (k == 3u) { other = vec2<f32>(select(1.0, BELT_EDGE.z - BELT_SEWN.x - at.y, m < BELT_EDGE.y), at.x); }
        if (abs(other.x) < abs(line.x)) { line = other; }
    }
    return line;
}

fn belt_folds(at: vec2<f32>) -> f32 {
    var high = 0.0012 * swell(at / 0.034 + 5.0);
    if (at.y < 0.0) { return high; }
    let sewn = belt_sewn(at);
    high += 0.0011 * stitched(sewn.x, 0.0016);
    if (at.y > BELT_EDGE.z) {
        // Creased where it is bent over a shoulder.
        return high + 0.0030 * fold(vec2<f32>(at.y / 0.026 + 0.7 * swell(at / 0.05), at.x / 0.07 + 7.0));
    }
    let inward = belt_in(at);
    // Gathered at its seams, a pucker across each; slack between them.
    let near = exp(-max(inward, vec2<f32>(0.0)) / 0.017);
    high += 0.0017 * near.y * swell(vec2<f32>(at.x / 0.0095, at.y / 0.060 + 3.0));
    high += 0.0017 * near.x * swell(vec2<f32>(at.y / 0.0095 + 11.0, at.x / 0.060));
    return high + 0.0022 * fold(vec2<f32>(at.x + 0.6 * at.y, at.y - 0.6 * at.x) / vec2<f32>(0.055, 0.13) + 19.0);
}

// Canvas handled and stowed for years: grey in its seams, marked where it was carried.
fn belt_lie(map: vec2<f32>, span: f32) -> CoatLie {
    // Its back is its breast over again, but not its marks.
    let behind = map.y > 0.5 * BELT_BEHIND;
    let at = map - vec2<f32>(0.0, select(0.0, BELT_BEHIND, behind));
    let own = at + select(0.0, 3.7, behind);
    let step = max(0.0012, 0.75 * span);
    let here = belt_folds(at);
    let slope = vec2<f32>(
        belt_folds(at + vec2<f32>(step, 0.0)) - here,
        belt_folds(at + vec2<f32>(0.0, step)) - here,
    ) / step;
    var shade = 1.0 - 0.22 * smoothstep(0.10, 0.75, swell(own / 0.057 + 2.0));
    shade *= 1.0 - 0.07 * smoothstep(0.0, 0.8, swell(vec2<f32>(own.x / 0.034, own.y / 0.052) + 23.0));
    if (at.y > 0.0) {
        if (at.y < BELT_EDGE.z) {
            let inward = belt_in(at);
            shade *= mix(0.62, 1.0, smoothstep(-0.007, 0.016, min(inward.x, inward.y)));
        }
        let sewn = belt_sewn(at);
        let off = sewn.x / BELT_SEWN.z;
        let along = fract(sewn.y / BELT_SEWN.y);
        let thread = smoothstep(0.12, 0.24, along) * (1.0 - smoothstep(0.70, 0.82, along)) * exp(-off * off);
        let seen = 1.0 - smoothstep(0.0008, 0.0022, span);
        let sunk = off / 2.6;
        shade *= 1.0 - 0.30 * exp(-sunk * sunk);
        shade *= 1.0 + 0.85 * thread * seen;
    }
    return CoatLie(slope, shade);
}
