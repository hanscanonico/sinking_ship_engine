// A heavy coat's folds, seams and nap, a lifebelt's quilting (ADR 0369), in metres of their maps.

#import shading_models

// Round its body, and round a sleeve.
const COAT_ROUND: f32 = 1.037;
const COAT_SLEEVE: f32 = 0.36;
// Its armpit from the middle of its front, and up; the crook of its arm round a sleeve, and out.
const COAT_ARMPIT: vec2<f32> = vec2<f32>(0.26, 1.26);
const COAT_CROOK: vec2<f32> = vec2<f32>(0.09, 0.43);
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

// Metres it stands out over its body; `at` is round it from its front's middle, and up.
fn body_folds(at: vec2<f32>) -> f32 {
    let turn = at.x - COAT_ROUND * round(at.x / COAT_ROUND);
    let m = abs(turn);
    let other = select(17.0, 0.0, turn > 0.0);
    // Flutes, deeper to the hem.
    var high = 0.0075 * smoothstep(1.0, 0.72, at.y)
        * swell(vec2<f32>(at.x / 0.062 + 0.5 * swell(at * 4.0), at.y * 1.1 + 9.0));
    // Drawn from the armpit across its breast and its back.
    let off = vec2<f32>(m, at.y) - COAT_ARMPIT;
    let far = length(off);
    let way = atan2(off.x, -off.y);
    high += 0.0070 * smoothstep(0.015, 0.07, far) * (1.0 - smoothstep(0.14, 0.40, far))
        * fold(vec2<f32>(way * 2.1 + 0.4 * swell(at * 9.0) + other, far * 4.0));
    // Sat down on its waist.
    let sits = (at.y - 1.04) / 0.07;
    high += 0.0040 * exp(-sits * sits)
        * fold(vec2<f32>(at.x / 0.16 + other, at.y / 0.045 + 0.8 * swell(at * 6.0)));
    high += 0.0024 * swell(at / 0.13 + 31.0);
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

// The same of a sleeve; `at` is round it, and out along the arm.
fn sleeve_folds(at: vec2<f32>) -> f32 {
    // From the crook's side, so nothing breaks where its map ends.
    let round_it = abs(fract((at.x - COAT_CROOK.x) / COAT_SLEEVE + 0.5) - 0.5) * COAT_SLEEVE;
    let past = at.y - COAT_CROOK.y;
    // Pressed together in the crook, and spread from there.
    let bend = past / 0.085;
    var high = 0.0100 * exp(-bend * bend) * (1.0 - 0.75 * smoothstep(0.02, 0.16, round_it))
        * fold(vec2<f32>(past / 0.034 + sign(past) * round_it * 5.0 + 0.5 * swell(at * 11.0), round_it / 0.12 + 3.0));
    high += 0.0085 * (1.0 - smoothstep(0.34, 0.42, at.y))
        * fold(vec2<f32>((round_it + (at.y - 0.2) * 0.6) / 0.075, at.y / 0.16));
    high += 0.0070 * smoothstep(0.46, 0.52, at.y) * (1.0 - smoothstep(0.56, 0.60, at.y))
        * fold(vec2<f32>((round_it - past * 0.5) / 0.07 + 7.0, at.y / 0.18));
    high += 0.0025 * swell(vec2<f32>(round_it, at.y) / 0.09 + 13.0);
    high += 0.0020 * stitched(at.y - 0.205, 0.003) + 0.0013 * stitched(round_it - 0.12, 0.002);
    return high + 0.0020 * stitched(at.y - 0.604, 0.0025);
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
    shade *= 1.0 - 0.12 * smoothstep(0.0, 0.8, swell(vec2<f32>(own.x / 0.016, own.y / 0.11) + 23.0));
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
