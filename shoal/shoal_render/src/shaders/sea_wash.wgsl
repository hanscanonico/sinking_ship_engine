// What she and those in the water heap the open sea up by, over its waves (ADR 0613, 0616).

#import sea_contact

@group(1) @binding(7) var edge_sampler: sampler;
// wakes.wgsl's: height, its slopes, foam.
@group(1) @binding(8) var wakes_face: texture_2d<f32>;
// xy its low corner (m), z 1 / its side, w 0 with none, up to 1 as it has had time to foam.
@group(1) @binding(9) var<uniform> wakes_window: vec4<f32>;

const WAKES_TEXEL: f32 = 0.1;
const WAKES_LAST_MIP: f32 = 4.0;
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

// Height, its slopes, foam; nothing past the window.
fn wakes_at(rest: vec2<f32>, foot: f32) -> vec4<f32> {
    let uv = (rest - wakes_window.xy) * wakes_window.z;
    if (wakes_window.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    let lod = clamp(log2(max(foot, 1e-6) / WAKES_TEXEL), 0.0, WAKES_LAST_MIP);
    return textureSampleLevel(wakes_face, edge_sampler, uv, lod);
}

// How far the window's own foam stands for what is only guessed past it.
fn wakes_known(rest: vec2<f32>) -> f32 {
    let uv = (rest - wakes_window.xy) * wakes_window.z;
    let rim = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    return wakes_window.w * smoothstep(0.02, 0.12, rim);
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
    let wide = WAY_WIDE.x + WAY_WIDE.y * k + WAY_OPENS * min(aft, ends.y - ends.x);
    let closed = smoothstep(0.0, 2.0 * beam, astern);
    let inner = hull_section(q.x).x * (1.0 - closed);
    let outer = mix(hull_section(q.x).x + wide, 0.6 * beam + wide, closed) + 0.028 * astern;
    if (abs(q.z) > 1.6 * outer + 2.0) { return out; }

    // Torn as it goes by with the water, drawn out the way it goes.
    let water = hers_in_water(p);
    let size = 1.0 / mix(0.35, 1.0, min(k, 1.0));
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
