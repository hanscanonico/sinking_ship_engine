// What she and those in the water heap the open sea up by, over its waves (ADR 0613, 0616).

#import sea_contact

// wakes.wgsl's: height, its slopes, foam.
@group(0) @binding(41) var wakes_face: texture_2d<f32>;
// Water thrown up her plates: x how late it goes, y how open it lies, zw how it climbs.
@group(0) @binding(42) var splash: texture_2d_array<f32>;
// The cascades', but by the shape of a pixel that lies long on what it sees.
@group(0) @binding(43) var foam_sampler: sampler;

const WAKES_TEXEL: f32 = 0.1;
const WAKES_LAST_MIP: f32 = 4.0;
// Metres a side of the foam's picture, of its finer bubbles', and of tools/make_sea_froth.py's.
const FOAM_TILE: f32 = 9.0;
const FOAM_FINE_TILE: f32 = 3.1;
const FROTH_TILE: f32 = 0.55;
// Metres a side of the foam's picture as its grain.
const FOAM_GRAIN_TILE: f32 = 0.9;
// Foam near the eye: a pixel's metres it is whole and gone at.
const FROTH_NEAR: vec2<f32> = vec2<f32>(0.0025, 0.0085);
// How much wider its second reading is, and that one's share of where it tears.
const FROTH_SECOND: f32 = 2.7;
const FROTH_SHARES: f32 = 0.45;
// How much finer its third is, and the pixel's metres that one is whole and gone at.
const FROTH_THIRD: f32 = 0.29;
const FROTH_CLOSE: vec2<f32> = vec2<f32>(0.0004, 0.0011);
// How far it tears the lace, and how soft its edge is.
const FROTH_TEARS: f32 = 0.95;
const FROTH_EDGE: f32 = 0.05;
// How fast a film's goes down the wind over the water, m/s: in a match foam goes with its water.
const FOAM_DRIFT: f32 = 0.4;
// The second sheet of ripples' turn: its cosine and sine.
const CROSSED: vec2<f32> = vec2<f32>(0.8253, 0.5647);
// The ripples near the eye: the finest cascade so many times smaller, and how steep.
const FINE_SMALL: vec2<f32> = vec2<f32>(3.7, 9.3);
const FINE_LEANS: f32 = 0.6;
// A liner's own wave at 11.5 m/s, metres: a slower ship's bow wave and wash are so much smaller.
const HER_WAVE: f32 = 84.7;
// Of the height the sea she runs into would leap to, her bow wave's, and its least (m).
const BOW_LEAPS: f32 = 0.10;
const BOW_LEAST: f32 = 0.40;
// A film's bow wave, metres: how high, where aft of her stem that is, out for each metre aft.
const BOW_HIGH: f32 = 1.2;
const BOW_FULL: f32 = 13.0;
const BOW_RUNS: f32 = 0.17;
// Aft of one crest the next begins, each this much lower.
const BOW_CRESTS: f32 = 26.0;
const BOW_LOWER: f32 = 0.6;
// Metres aft between which it no longer breaks, and between which it has sunk into the sea.
const BOW_BREAKS: vec2<f32> = vec2<f32>(28.0, 90.0);
const BOW_GONE: vec2<f32> = vec2<f32>(100.0, 190.0);

// The beaten water along her: how wide at her stem, and wider for each metre aft.
const WAY_WIDE: vec2<f32> = vec2<f32>(1.1, 0.5);
const WAY_OPENS: f32 = 0.030;
// Seconds its white lasts astern of her, its air, and the smoothed water.
const WAY_WHITE: f32 = 9.0;
const WAY_AIR: f32 = 16.0;
const WAY_SMOOTH: f32 = 45.0;

// Share of the significant height more wet where waves run up her (Unity's HullWetness REACH).
const WET_RUN_UP: f32 = 0.5;
// The wet band's top wanders along her by so much of its height: streaks run down her.
const WET_RAGGED: f32 = 0.45;
// Unity's DRY_SECONDS.
const WET_DRY_SECONDS: f32 = 150.0;
// Of the significant height, how high the crests gone by have wetted her.
const WET_CRESTS: f32 = 0.85;
// Metres over the sea that foam is left on her at most.
const CLINGS_HIGH: f32 = 0.34;
const CLINGS_UNDER: f32 = 0.16;
// How far off her the sea that is about to strike is looked for, and the most it throws up her (m).
const STRIKES_FROM: f32 = 0.9;
const STRIKES_MOST: f32 = 0.28;
// `tools/make_sea_splash.py`'s: metres a side, and the steepest its climbs are told.
const SPLASH_TILE: f32 = 0.9;
const SPLASH_STEEPEST: f32 = 2.0;
// Read again so many times wider, it goes sooner here than there: of one size, its rows were seen.
const SPLASH_WIDER: f32 = 3.7;
const SPLASH_WANDERS: f32 = 0.35;
const SPLASH_ROPES: u32 = 0u;
const SPLASH_DROPS: u32 = 1u;
// Of a pixel's reach (m), where it is drops: near, ropes were a web; farther, drops speckle.
const SPLASH_NEAR: vec2<f32> = vec2<f32>(0.0009, 0.002);
const SPLASH_SMALL: f32 = 0.667;
// And finer a hand from the eye, where a texel is wider than a pixel (m).
const SPLASH_FINER: f32 = 0.29;
const SPLASH_CLOSE: vec2<f32> = vec2<f32>(0.0004, 0.0013);
// Of a pixel's reach (m), where its edge is crisp and where it has settled to its mean.
const SPLASH_SETTLES: vec2<f32> = vec2<f32>(0.003, 0.06);

// Fixed, so the same sea every run.
fn foam_hash(c: vec2<i32>) -> u32 {
    var h = bitcast<u32>(c.x) * 0x8da6b343u + bitcast<u32>(c.y) * 0xd8163841u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn foam_hash01(c: vec2<i32>) -> f32 {
    return f32(foam_hash(c) >> 8u) * (1.0 / 16777216.0);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = foam_hash01(c);
    let b = foam_hash01(c + vec2<i32>(1, 0));
    let e = foam_hash01(c + vec2<i32>(0, 1));
    let h = foam_hash01(c + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(e, h, u.x), u.y);
}

// Where the foam's picture is read over the water resting at `p`, blown over it at `drift` m/s.
fn foam_rides(p: vec2<f32>, t: f32, drift: f32) -> vec2<f32> {
    let q = p - sea_contact.wind.xy * (drift * t);
    let warp = vec2<f32>(value_noise(q * 0.31 + t * 0.05), value_noise(q * 0.31 + vec2<f32>(9.2, 4.7) - t * 0.04));
    return q + warp * 1.1;
}

// Height, its slopes, foam; nothing past the window.
fn wakes_at(rest: vec2<f32>, foot: f32) -> vec4<f32> {
    let window = sea_contact.window;
    let uv = (rest - window.xy) * window.z;
    if (window.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    let lod = clamp(log2(max(foot, 1e-6) / WAKES_TEXEL), 0.0, WAKES_LAST_MIP);
    // The frame's sampler repeats: held off the rim, it reads nothing from the far side.
    let rim = 0.5 * WAKES_TEXEL * window.z * exp2(ceil(lod));
    return textureSampleLevel(wakes_face, contact_sampler, clamp(uv, vec2<f32>(rim), vec2<f32>(1.0 - rim)), lod);
}

// How far the window's own foam stands for what is only guessed past it.
fn wakes_known(rest: vec2<f32>) -> f32 {
    let uv = (rest - sea_contact.window.xy) * sea_contact.window.z;
    let rim = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    return sea_contact.window.w * smoothstep(0.02, 0.12, rim);
}

struct BowWave {
    high: f32,
    foam: f32,
};

// How large her own waves are beside a liner's, by her speed; a film's are a liner's.
fn her_waves() -> f32 {
    let going = sea_contact.stream.zw;
    return select(clamp(6.2831853 * dot(going, going) / (9.81 * HER_WAVE), 0.3, 1.5), 1.0, sea_contact.told.x > 0.0);
}

// Along her and across, metres of the water going by.
fn hers_in_water(p: vec2<f32>) -> vec2<f32> {
    return hull_local(vec3<f32>(p.x - sea_contact.stream.x, sea_contact.sea.x, p.y - sea_contact.stream.y)).xz;
}

// The crests that peel off her bow, as high as her way makes them; `least` their least width.
fn bow_wave(p: vec2<f32>, least: f32) -> BowWave {
    var out = BowWave(0.0, 0.0);
    let way = select(sea_contact.told.y, 1.0, sea_contact.told.x > 0.0);
    if (way < 0.02 || !hull_given()) { return out; }
    let k = her_waves();
    let q = hull_local(vec3<f32>(p.x, sea_contact.sea.x, p.y));
    let aft = (sea_contact.ends.y - q.x) / k;
    if (aft < 3.0 || aft > BOW_GONE.y) { return out; }
    // It stands still beside her; only where it is torn goes by with the water, drawn out along her.
    let water = hers_in_water(p) / mix(0.4, 1.0, min(k, 1.0));
    let off = (abs(q.z) - hull_section(q.x).x) / k;
    if (off > 12.0 + 0.4 * aft) { return out; }
    let fine = least / k;
    let torn = value_noise(water * vec2<f32>(0.24, 0.45) + 7.0);
    let streaks = 0.6 * value_noise(water * vec2<f32>(0.4, 1.9)) + 0.4 * value_noise(water * vec2<f32>(1.3, 4.3) + 5.0);
    let line = off + 2.2 * (value_noise(water * 0.12) - 0.5);
    let leaps = way * (BOW_LEAST + BOW_LEAPS * dot(sea_contact.stream.zw, sea_contact.stream.zw) / (2.0 * 9.81));
    // Near the eye the stirred window heaps up her bow's own: this is what is left of it past there.
    let stirred = wakes_known(p - sea_contact.stream.xy);
    let highest = select(leaps * (1.0 - 0.7 * stirred), BOW_HIGH, sea_contact.told.x > 0.0);
    let lasts = 1.0 - smoothstep(BOW_GONE.x, BOW_GONE.y, aft);
    // A small ship's crest is as white as a liner's for its size, and more: thin, it was a rim.
    let broad = 1.0 / sqrt(min(k, 1.0));
    var lower = 1.0;
    for (var k = 0u; k < 3u; k = k + 1u) {
        let own = aft - BOW_CRESTS * f32(k);
        if (own < 3.0) { break; }
        let high = highest * lower * lasts * smoothstep(3.0, BOW_FULL, own)
            * pow(max(own, BOW_FULL) / BOW_FULL, -0.62) * (0.7 + 0.6 * torn);
        let u = line - 1.6 - BOW_RUNS * own;
        // Steep to the sea she has not yet crossed, long behind.
        let behind = max(2.4 + 0.05 * own, fine);
        let wide = select(behind, max(0.9 + 0.02 * own, fine), u > 0.0);
        let at = u / wide;
        let trough = (u + 2.6 * behind) / (1.4 * behind);
        out.high += high * (exp(-at * at) - 0.3 * exp(-trough * trough));
        // White from its lip back, a small ship's to her side; over the lip it only just falls.
        let lip = u + 0.8 * behind + 1.6 * (0.5 - streaks);
        let spilt = lip / (0.75 * behind * select(broad * broad, 1.0, lip > 0.0));
        let breaks = lower * smoothstep(6.0, 16.0, own) * (1.0 - smoothstep(BOW_BREAKS.x, BOW_BREAKS.y, own));
        out.foam = max(out.foam, breaks * exp(-spilt * spilt) * (0.4 + 0.7 * torn + 0.5 * streaks));
        lower *= BOW_LOWER;
    }
    // Between it and her the sea is laced with what it left.
    let within = 1.0 - smoothstep(-2.0, 0.0, line - 1.6 - BOW_RUNS * aft);
    let left = smoothstep(0.32, 0.72, 0.6 * streaks + 0.4 * value_noise(water * vec2<f32>(0.1, 0.3) + 3.0));
    let laced = within * smoothstep(8.0, 20.0, aft) * (1.0 - smoothstep(60.0, 170.0, aft)) * (0.12 * broad + 0.68 * left);
    out.foam = clamp(max(out.foam, laced), 0.0, 1.0) * lasts * min(way * 1.6, 1.0);
    return out;
}

struct Wash {
    foam: f32,
    // Beaten into the water under it, and how far its ripples are smoothed.
    air: f32,
    smoothed: f32,
};

// The water she has beaten as she goes: a band along each side of her that closes in her wake.
fn way_wash(p: vec2<f32>, foot: f32) -> Wash {
    var out = Wash(0.0, 0.0, 0.0);
    let way = sea_contact.told.y;
    if (way < 0.02 || !hull_given()) { return out; }
    let ends = sea_contact.ends;
    let q = hull_local(vec3<f32>(p.x, sea_contact.sea.x, p.y));
    let aft = ends.y - q.x;
    let astern = max(ends.x - q.x, 0.0);
    let fast = length(sea_contact.stream.zw);
    if (aft < 0.0 || astern > 2.5 * WAY_SMOOTH * fast) { return out; }
    let beam = hull_section(0.5 * (ends.x + ends.y)).x;
    let k = her_waves();
    let size = 1.0 / mix(0.35, 1.0, min(k, 1.0));
    let water = hers_in_water(p);
    // Its outer edge runs out in tongues and draws in again: of one width it ended on a ruled line.
    let tongue = vec2<f32>(water.x * 0.13 * size, select(3.0, 23.0, q.z > 0.0));
    let runs_out = 0.6 * value_noise(tongue) + 0.4 * value_noise(tongue * vec2<f32>(2.7, 1.0) + 9.0);
    let reaches = select(mix(0.35, 1.75, smoothstep(0.2, 0.8, runs_out)), 1.0, sea_contact.told.x > 0.0);
    let wide = (WAY_WIDE.x + WAY_WIDE.y * k + WAY_OPENS * min(aft, ends.y - ends.x)) * reaches;
    let closed = smoothstep(0.0, 2.0 * beam, astern);
    let inner = hull_section(q.x).x * (1.0 - closed);
    let outer = mix(hull_section(q.x).x + wide, 0.6 * beam + wide, closed) + 0.028 * astern;
    if (abs(q.z) > 1.6 * outer + 2.0) { return out; }

    // Torn as it goes by with the water, drawn out the way it goes.
    let far = smoothstep(0.25, 1.2, foot);
    let ragged = value_noise(water * vec2<f32>(0.045, 0.17) * size + 3.0) * 0.6 + value_noise(water * vec2<f32>(0.16, 0.6) * size + 11.0) * 0.4;
    let threads = value_noise(water * vec2<f32>(0.13, 0.55) * size) * 0.55 + mix(value_noise(water * vec2<f32>(0.62, 1.7) * size + 5.0), 0.5, far) * 0.45;
    let over = (abs(q.z) - inner) / max(outer - inner, 0.1);
    let at = over + 0.9 * (ragged - 0.5);
    let starts = smoothstep(0.0, 1.0 + 5.0 * k, aft) * min(way * 1.6, 1.0);

    // Beside her it is thickest against her; astern, in her screws' race and along both its rims.
    let beside = mix(0.92, 0.70, smoothstep(0.1, 0.9, aft / (ends.y - ends.x))) * (1.0 - smoothstep(0.25, 1.05, at));
    let race = exp(-pow(q.z / (0.32 * outer), 2.0));
    let rims = exp(-pow((at - 0.8) / 0.2, 2.0));
    let left = exp(-astern / (WAY_WHITE * fast));
    let behind = left * (0.35 + 0.65 * race + 0.4 * rims) * (1.0 - smoothstep(0.75, 1.15, at));
    let lies = mix(beside, behind, closed);
    out.foam = clamp(lies * (0.45 + 1.1 * threads), 0.0, 1.0) * starts;
    let within = 1.0 - smoothstep(0.35, 1.15, at);
    out.air = within * exp(-astern / (WAY_AIR * fast)) * (0.45 + 0.55 * ragged) * starts;
    out.smoothed = within * exp(-astern / (WAY_SMOOTH * fast)) * starts;
    return out;
}

// Metres the water resting at `water` is lifted over the waves there.
fn wash_high(water: vec2<f32>, foot: f32) -> f32 {
    return wakes_at(water, foot).x + bow_wave(water + sea_contact.stream.xy, foot).high;
}

// A pixel's metres `ocean.wgsl` is taken to draw its waves by, near the eye.
const DRAWN_FOOT: f32 = 0.12;

// Where the water drawn there rests before its orbit, as `ocean.wgsl` reads it by.
fn rests(at: vec2<f32>) -> vec2<f32> {
    let here = at - sea_contact.stream.xy;
    var rest = here;
    for (var k = 0; k < 4; k = k + 1) { rest = here - waves_move(rest, DRAWN_FOOT).xz; }
    return rest;
}

// As `ocean.wgsl` draws it, her wash on it: without, the near plane cut the sea open.
fn drawn_high(at: vec2<f32>) -> f32 {
    let rest = rests(at);
    return sea_contact.sea.x + waves_move(rest, DRAWN_FOOT).y + wash_high(rest, DRAWN_FOOT);
}

// How white the foam it left clings to her where `sea_wetness` was last asked.
var<private> foam_clung: f32 = 0.0;
// And there, from its dips to its tops, how far it stands: all as white, it was cut-out paper.
var<private> foam_clung_stands: f32 = 1.0;
// How it leans what it lies on, out of its climbs.
var<private> foam_clung_leans: vec3<f32>;
// How far the next pixel across and down lies in the world, as `sea_wetness` is asked `live`.
var<private> seen_right: vec3<f32>;
var<private> seen_down: vec3<f32>;

// `live` off in the depth prepass, which runs before the cascades: the mean sea there.
fn sea_wetness(p: vec3<f32>, n: vec3<f32>, reach: f32, foot: f32, live: bool) -> f32 {
    let tall = sea_contact.sea.z;
    let run_up = WET_RUN_UP * tall;
    foam_clung = 0.0;
    foam_clung_leans = vec3<f32>(0.0);
    var along = p.x + p.z;
    var by = along;
    // Her outer plating: a low deck behind its bulwark, and the house on it, stay dry of the crests.
    var side = 1.0 - smoothstep(0.6, 0.85, abs(n.y));
    if (hull_given()) {
        let q = hull_local(p);
        along = q.x;
        by = hers_in_water(p.xz).x;
        side *= 1.0 - smoothstep(1.0, 1.8, hull_section(q.x).x - abs(q.z));
    }
    // Each streak settles to its mean as a pixel grows toward it: no shimmer far off.
    let coarse = mix(0.5, contact_noise(along * 0.6), 1.0 - smoothstep(0.3, 1.2, foot));
    let fine = mix(0.5, contact_noise(along * 2.3 + 13.0), 1.0 - smoothstep(0.08, 0.3, foot));
    let rag = coarse * 0.6 + fine * 0.4;
    let top = (reach + run_up) * (1.0 - WET_RAGGED + 2.0 * WET_RAGGED * rag);
    var level = sea_contact.sea.x;
    var surface = level;
    let filmed = sea_contact.told.x > 0.0;
    if (sea_drawn() && p.y < level + 2.0 * tall + top + 1.5) {
        if (!filmed && side > 0.0) { level += side * wash_high(p.xz - sea_contact.stream.xy, max(foot, 0.1)); }
        surface = level;
        if (live) {
            surface += sea_height_at(p.xz, foot) - sea_contact.sea.x;
            if (!filmed && side > 0.0) {
                // The wash goes with the water as the waves shift it: asked for here, foam hung over the sea.
                let water = p.xz - sea_contact.stream.xy;
                let came = water - waves_move(water, foot).xz;
                surface += side * (wash_high(came, max(foot, 0.1)) - wash_high(water, max(foot, 0.1)));
                foam_clung = side * clings(p, n, by, p.y - surface, foot);
            }
        }
    }
    var wet = 1.0 - smoothstep(0.5 * top, top, p.y - surface);
    // The crests gone by have been higher than the water is now, by more here than there.
    let crests = WET_CRESTS * tall * (0.45 + 1.1 * rag) + reach;
    if (!filmed) { wet = max(wet, side * (1.0 - smoothstep(0.55 * crests, crests, p.y - level))); }
    // The last moment the sea stood within reach of this point, and how far it has dried since.
    let count = u32(sea_contact.ends.w);
    let mean = sea_contact.sea.x;
    var h_was = p.y - mean - reach;
    if (h_was <= 0.0) {
        wet = 1.0;
    } else if (count > 0u) {
        var age_was = 0.0;
        for (var k = 0u; k < count; k = k + 1u) {
            let h = dot(sea_contact.past_y[k], vec4<f32>(p, 1.0)) - mean - reach;
            let age = sea_contact.past_age[k / 4u][k % 4u];
            if (h <= 0.0) {
                let since = age_was + (age - age_was) * h_was / max(h_was - h, 1e-5);
                wet = max(wet, clamp(1.0 - since / WET_DRY_SECONDS, 0.0, 1.0));
                break;
            }
            h_was = h;
            age_was = age;
        }
    }
    return wet;
}

// Water thrown up her and running back down: a sheet at the sea, then ropes, then drops.
fn clings(p: vec3<f32>, n: vec3<f32>, by: f32, over: f32, foot: f32) -> f32 {
    // With no lower end it painted her white to her keel, seen through the sea as flat turquoise.
    if (over > 4.5 * CLINGS_HIGH || over < -CLINGS_UNDER || foot > 0.2) { return 0.0; }
    var under = 1.0;
    if (over < 0.75 * CLINGS_UNDER) {
        // From in the sea it ends at its face: what hung under that was icing on her, with teeth.
        let sunk = drawn_high(sea_contact.wind.zw) - sea_contact.told.w;
        let ends = 0.6 * smoothstep(-0.1, -0.06, sunk) + 0.75 * smoothstep(0.0, 0.1, sunk) - 1.0;
        under = smoothstep(ends * CLINGS_UNDER, (ends + 0.4) * CLINGS_UNDER, over);
        if (under <= 0.0) { return 0.0; }
    }
    let water = p.xz - sea_contact.stream.xy;
    let white = max(wakes_at(water, max(foot, 0.1)).w, max(way_wash(p.xz, foot).foam, bow_wave(p.xz, foot).foam));
    if (white < 0.03) { return 0.0; }
    // It laps as the water going by does; what it left stands on her.
    let lap = value_noise(vec2<f32>(by * 0.9, 3.0)) * 0.55 + value_noise(vec2<f32>(by * 3.1, 7.0)) * 0.45;
    // Here it has just been thrown up and there it lies low: of one height all along, it was a fringe.
    let surges = mix(0.6, 1.9, smoothstep(0.2, 0.8, value_noise(vec2<f32>(by * 0.27, 13.0))));
    var hem = CLINGS_HIGH * white * surges * mix(0.3, 1.0, smoothstep(0.25, 0.75, lap));
    let near = 1.0 - smoothstep(SPLASH_NEAR.x, SPLASH_NEAR.y, foot);
    if (near > 0.0) {
        let bursts = value_noise(vec2<f32>(by * 0.95, 13.0)) * 0.65 + value_noise(vec2<f32>(by * 2.3, 29.0)) * 0.35;
        // Higher off her than at her, the sea is about to strike: hidden by it, she was bare.
        let off_her = p.xz + normalize(n.xz + vec2<f32>(1e-5)) * STRIKES_FROM;
        let stands_off = sea_height_at(off_her, foot) + wash_high(off_her - sea_contact.stream.xy, max(foot, 0.1));
        let strikes = clamp(stands_off - (p.y - over), 0.0, STRIKES_MOST) * smoothstep(0.03, 0.3, white);
        let low = CLINGS_HIGH * white * mix(0.8, 1.35, smoothstep(0.3, 0.75, bursts));
        hem = mix(hem, (low + strikes) * mix(0.6, 1.0, smoothstep(0.25, 0.75, lap)), near);
    }
    // It stands on her plates as she heels and heaves; over her transom it runs from side to side.
    var way = vec3<f32>(1.0, 0.0, 1.0);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    var on = vec2<f32>(p.x + p.z, -p.y);
    if (hull_given()) {
        let q = hull_local(p);
        way = hull_to_world_dir(vec3<f32>(1.0, 0.0, 0.0));
        let astern = abs(dot(n, way)) > 0.8;
        if (astern) { way = hull_to_world_dir(vec3<f32>(0.0, 0.0, 1.0)); }
        up = hull_to_world_dir(up);
        on = vec2<f32>(select(q.x, q.z, astern), -q.y);
    }
    let right = vec2<f32>(dot(way, seen_right), -dot(up, seen_right)) / SPLASH_TILE;
    let down = vec2<f32>(dot(way, seen_down), -dot(up, seen_down)) / SPLASH_TILE;
    var thrown = textureSampleGrad(splash, foam_sampler, on / SPLASH_TILE, SPLASH_ROPES, right, down);
    if (near > 0.0) {
        let small = on / (SPLASH_TILE * SPLASH_SMALL);
        let drops = textureSampleGrad(splash, foam_sampler, small, SPLASH_DROPS, right / SPLASH_SMALL, down / SPLASH_SMALL);
        thrown = mix(thrown, drops, near);
    }
    let wide = on / (SPLASH_TILE * SPLASH_WIDER) + 0.37;
    let wider = textureSampleGrad(splash, foam_sampler, wide, SPLASH_ROPES, right / SPLASH_WIDER, down / SPLASH_WIDER).r;
    let share = max(over / max(hem, 1e-3), -1.3 * over / CLINGS_UNDER);
    // The sheet goes first, then its ropes, and the drops that flew off it last.
    let goes = 1.3 * (1.0 - exp(-1.1 * share)) - 0.06;
    let close = 1.0 - smoothstep(SPLASH_CLOSE.x, SPLASH_CLOSE.y, foot);
    if (close > 0.0) {
        let fine = on / (SPLASH_TILE * SPLASH_FINER) + 0.61;
        let finer = textureSampleGrad(splash, foam_sampler, fine, SPLASH_DROPS, right / SPLASH_FINER, down / SPLASH_FINER);
        thrown += close * vec4<f32>(SPLASH_WANDERS, 0.6, 0.6, 0.6) * (finer - vec4<f32>(0.45, thrown.g, 0.5, 0.5));
    }
    let left = thrown.r + SPLASH_WANDERS * (wider - 0.45) - goes;
    let crisp = saturate(left / mix(0.08, 0.5, smoothstep(SPLASH_SETTLES.x, SPLASH_SETTLES.y, foot)) + 0.5);
    // Thin ropes let her through, a drop hardly does: as clear as they, it was brown.
    let ropes = crisp * mix(mix(0.38, 0.95, saturate(left / 0.5)), mix(0.5, 0.95, smoothstep(0.0, 0.35, left)), near);
    // Between them a film of it still runs down her: cut out white or bare, it was fur.
    let film = mix(0.34, 0.18, near) * saturate(1.0 - 0.8 * share) * saturate((left + 0.35) / 0.4);
    foam_clung_stands = thrown.g;
    let climbs = (thrown.ba - 0.5) * (2.0 * SPLASH_STEEPEST);
    foam_clung_leans = up * climbs.y - way * climbs.x;
    return max(ropes, film) * under * smoothstep(0.03, 0.25, white) * (1.0 - smoothstep(0.06, 0.2, foot));
}
