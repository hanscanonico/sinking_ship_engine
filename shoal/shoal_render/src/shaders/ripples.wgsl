// Her water's own waves and foam near the eye (ADR 0312), over the columns the game gives.

const RIPPLE_SIZE: i32 = 512;
const RIPPLE_TEXEL: f32 = 0.04;
const RIPPLE_STIRS: u32 = 24u;
// Columns a side, and u32s each.
const COLUMNS: i32 = 96;
const COLUMN_WORDS: i32 = 3;
// m/s and metres a column's flow and depth are packed over.
const FLOW_MOST: f32 = 8.0;
const DEPTH_MOST: f32 = 8.0;
const GRAVITY: f32 = 9.81;

// The square root of a Laplacian as a polynomial of it: deep water's waves, stable by any wall.
const WAVES_1: f32 = 2.382867;
const WAVES_2: f32 = -0.808568;
const WAVES_3: f32 = 0.073004;
// Metres: from this deep its waves run as over deep water, thinner slower.
const RUNS_FREE: f32 = 0.09;
const DRY: f32 = 0.004;
const WALLED: f32 = -1.0;

// Per second: how fast a wave dies in deep water, in a film, and at the window's rim.
const CALMS: f32 = 0.55;
const FILM_CALMS: f32 = 5.0;
const RIM_CALMS: f32 = 9.0;
const RIM: f32 = 40.0;
const SMOOTHS: f32 = 0.014;
// The most of its depth, and the most metres, a wave stands or dips.
const HIGHEST_SHARE: f32 = 0.4;
const HIGHEST: f32 = 0.11;
const PEAKS: f32 = 0.25;

// Broken water pushes its face about: m/s², across so many metres, so many times a second.
const CHOPS: f32 = 5.5;
const CHOP_WIDE: f32 = 0.17;
const CHOP_QUICK: f32 = 5.0;
// What still water is never without, of the same.
const NEVER_STILL: f32 = 0.012;
// Deep fast water is rough with no help: from which m/s and metres it begins and is wholly so.
const RAPID_RUNS: vec2<f32> = vec2<f32>(0.6, 1.8);
const RAPID_DEEP: vec2<f32> = vec2<f32>(0.12, 0.45);
const RAPID_STIRS: f32 = 3.0;
const RAPID_CHOPS: f32 = 9.0;
const RAPID_WIDE: f32 = 0.22;
const RAPID_QUICK: f32 = 3.5;
// Fast water climbs a wall this near (m) and falls from it: its tongues' width, pace, m/s, white.
const CLIMB_NEAR: f32 = 0.1;
const CLIMB_WIDE: f32 = 0.12;
const CLIMB_QUICK: f32 = 5.0;
const CLIMBS: f32 = 1.0;
const CLIMB_WHITE: f32 = 6.0;
// The most a tongue whitens water: more, carried off the wall, hides who swims by it.
const CLIMB_MOST: f32 = 0.42;
// Water whitens where it rubs along a wall: from what m/s, how far off it (m), how white.
const RUBS_RUNS: vec2<f32> = vec2<f32>(0.2, 0.7);
const RUBS_WIDE: vec2<f32> = vec2<f32>(0.15, 0.65);
const RUBS_WHITE: f32 = 0.95;
const RUBS_RIM: vec2<f32> = vec2<f32>(30.0, 140.0);
// How deep (m) water climbs a wall and whitens along it: far shallower than it is rough by itself.
const WALLS_DEEP: vec2<f32> = vec2<f32>(0.04, 0.16);
// Metres a look for a wall goes at a time: further, it steps over a thin one from up against it.
const WALLS_THIN: f32 = 0.1;

// Share of a body's own way that heaps the water before it.
const PUSHES: f32 = 0.24;
// Eddies (m) that carry waves and foam aside: m/s in still, in broken and in fast water.
const EDDY: f32 = 0.38;
const EDDY_STILL: f32 = 0.012;
const EDDY_STIR: f32 = 0.30;
const EDDY_FAST: f32 = 0.16;

// Seconds white water lasts, and the lace it leaves.
const FOAM_WHITE: f32 = 1.2;
const FOAM_LACE: f32 = 4.5;
const FOAM_COMES: f32 = 4.0;
// How much (m a metre) its picture is drawn out before it is evened, and texels round.
const SHEAR: vec2<f32> = vec2<f32>(0.05, 0.3);
const SHEAR_REACH: i32 = 4;
// Share a step: past a half a wrinkle as wide as the reach turns over each step, never settling.
const SHEAR_EVENS: f32 = 0.5;
// Metres across the patches it is made in; water this deep holds little air, and this deep all.
const FOAM_PATCH: f32 = 0.8;
const FOAM_DEEP: vec2<f32> = vec2<f32>(0.01, 0.09);
const FOAM_SHOAL: f32 = 0.18;
// Racing water: how many times faster than its waves, from what stir, and how deep (m).
const RACES: vec2<f32> = vec2<f32>(1.1, 1.7);
const RACES_BEATEN: vec2<f32> = vec2<f32>(0.4, 0.8);
const RACES_DEEP: vec2<f32> = vec2<f32>(0.012, 0.03);
// Of how long it lasts on deep water, how long a film's does; the most a foot beats into a film.
const FOAM_BURSTS: f32 = 0.3;
const FOAM_STAMPED: f32 = 0.1;
// A sheet running over a floor pushes foam before it: how far back (m), the depth that ends it.
const FRONT_WIDE: f32 = 0.16;
const FRONT_THIN: f32 = 0.012;
const FRONT_RUNS: vec2<f32> = vec2<f32>(0.1, 0.45);
const FRONT_WHITE: f32 = 0.95;
// Per second it froths where it comes fast (m/s): it is past a place in a twentieth of one.
const FRONT_COMES: f32 = 30.0;
const FRONT_FAST: vec2<f32> = vec2<f32>(0.5, 1.2);
// m/s its edge heaps itself up at.
const FRONT_HEAVES: f32 = 0.5;
// A wave this steep begins to break, then is broken: it whitens, and tumbles down.
const BREAKS: vec2<f32> = vec2<f32>(0.45, 0.9);
const BREAK_FOAM: f32 = 2.2;
const BREAK_FALLS: f32 = 0.09;

struct Stir {
    // x, z (m, the deck's own space), radius (m), how fast it drives the face down (m/s).
    at: vec4<f32>,
    // Its way (m/s), then the foam it makes (a second).
    going: vec4<f32>,
};
struct Ripples {
    // The window's low corner in texels, then how far it went since the last step.
    window: vec4<i32>,
    // x seconds a step, y the share of the last step shown, z how many stirs, w 0 from rest.
    step: vec4<f32>,
    // xy the columns' low corner (m), z 1 / a column (m), w the clock (s).
    bed: vec4<f32>,
    // xy 0 where the foam's first or second drift begins again, else 1; z the first one's share.
    drifts: vec4<f32>,
    stirs: array<Stir, RIPPLE_STIRS>,
};
@group(0) @binding(0) var<uniform> ripples: Ripples;
// Height, the height a step ago, foam, the water's depth (0 dry, under 0 a wall).
@group(0) @binding(1) var<storage, read> was: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> next: array<vec4<f32>>;
// Per column: its flow, its depth with its stir and foam, then its insets (`ripple_column`).
@group(0) @binding(3) var<storage, read> columns: array<u32>;
// Height, its slopes, foam.
@group(0) @binding(4) var face_out: texture_storage_2d<rgba16float, write>;
// Metres back to where the foam here lay as each of its two drifts began (x, z, then x, z).
@group(0) @binding(5) var<storage, read> drift_was: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read_write> drift_next: array<vec4<f32>>;
@group(0) @binding(7) var drift_out: texture_storage_2d<rgba16float, write>;

fn hashed(p: vec2<i32>, k: i32) -> f32 {
    var h = (u32(p.x) * 0x9E3779B1u) ^ (u32(p.y) * 0x85EBCA77u) ^ (u32(k) * 0xC2B2AE3Du);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

// Smooth over the face and in time, 0 to 1.
fn boiling(p: vec2<f32>, t: f32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let k = i32(floor(t));
    let s = smoothstep(0.0, 1.0, t - floor(t));
    var at = array<f32, 2>(0.0, 0.0);
    for (var n = 0; n < 2; n = n + 1) {
        at[n] = mix(
            mix(hashed(i, k + n), hashed(i + vec2<i32>(1, 0), k + n), u.x),
            mix(hashed(i + vec2<i32>(0, 1), k + n), hashed(i + vec2<i32>(1, 1), k + n), u.x),
            u.y);
    }
    return mix(at[0], at[1], s);
}

fn held(p: vec2<i32>) -> bool {
    return all(p >= vec2<i32>(0)) && all(p < vec2<i32>(RIPPLE_SIZE)) && ripples.step.w > 0.5;
}

fn was_at(p: vec2<i32>) -> vec4<f32> {
    if (!held(p)) { return vec4<f32>(0.0); }
    return was[p.y * RIPPLE_SIZE + p.x];
}

struct Column {
    flow: vec2<f32>,
    depth: f32,
    stir: f32,
    foam: f32,
};

fn column_words(c: vec2<i32>) -> vec3<u32> {
    let q = clamp(c, vec2<i32>(0), vec2<i32>(COLUMNS - 1));
    let at = (q.y * COLUMNS + q.x) * COLUMN_WORDS;
    return vec3<u32>(columns[at], columns[at + 1], columns[at + 2]);
}

fn column_of(w: vec3<u32>) -> Column {
    return Column(
        unpack2x16snorm(w.x) * FLOW_MOST,
        f32(w.y & 0xffffu) / 65535.0 * DEPTH_MOST,
        f32((w.y >> 16u) & 0xffu) / 255.0,
        f32(w.y >> 24u) / 255.0,
    );
}

// Between its column and those beside it, never past a wall; depth under 0 in one.
fn water_at(at: vec2<f32>) -> Column {
    let p = (at - ripples.bed.xy) * ripples.bed.z;
    let c = vec2<i32>(floor(p));
    let f = p - floor(p);
    let own = column_words(c);
    let insets = unpack4x8unorm(own.z);
    if (f.x < insets.x || 1.0 - f.x < insets.y || f.y < insets.z || 1.0 - f.y < insets.w || insets.x + insets.y > 0.99) {
        return Column(vec2<f32>(0.0), WALLED, 0.0, 0.0);
    }
    let side = vec2<i32>(select(-1, 1, f.x > 0.5), select(-1, 1, f.y > 0.5));
    let shut = vec2<f32>(select(insets.x, insets.y, f.x > 0.5), select(insets.z, insets.w, f.y > 0.5));
    let part = abs(f - 0.5) * select(vec2<f32>(1.0), vec2<f32>(0.0), shut > vec2<f32>(0.0));
    let a = column_of(own);
    let b = column_of(column_words(c + vec2<i32>(side.x, 0)));
    let d = column_of(column_words(c + vec2<i32>(0, side.y)));
    let e = column_of(column_words(c + side));
    let w = vec4<f32>((1.0 - part.x) * (1.0 - part.y), part.x * (1.0 - part.y), (1.0 - part.x) * part.y, part.x * part.y);
    return Column(
        a.flow * w.x + b.flow * w.y + d.flow * w.z + e.flow * w.w,
        a.depth * w.x + b.depth * w.y + d.depth * w.z + e.depth * w.w,
        a.stir * w.x + b.stir * w.y + d.stir * w.z + e.stir * w.w,
        a.foam * w.x + b.foam * w.y + d.foam * w.z + e.foam * w.w,
    );
}

fn catmull(t: f32) -> vec4<f32> {
    let t2 = t * t;
    let t3 = t2 * t;
    return 0.5 * vec4<f32>(-t3 + 2.0 * t2 - t, 3.0 * t3 - 5.0 * t2 + 2.0, -3.0 * t3 + 4.0 * t2 + t, t3 - t2);
}

// Read between texels without dulling what is there; a wall lends the nearest water's.
fn carried_from(at: vec2<f32>) -> vec3<f32> {
    let low = floor(at);
    let i = vec2<i32>(low);
    let near = was_at(vec2<i32>(floor(at + 0.5)));
    let wx = catmull(at.x - low.x);
    let wy = catmull(at.y - low.y);
    var sum = vec3<f32>(0.0);
    var least = 1.0;
    var most = 0.0;
    for (var y = 0; y < 4; y = y + 1) {
        for (var x = 0; x < 4; x = x + 1) {
            var s = was_at(i + vec2<i32>(x - 1, y - 1));
            if (s.w < 0.0) { s = near; }
            sum += s.xyz * (wx[x] * wy[y]);
            if ((x == 1 || x == 2) && (y == 1 || y == 2)) {
                least = min(least, s.z);
                most = max(most, s.z);
            }
        }
    }
    return vec3<f32>(sum.xy, clamp(sum.z, least, most));
}

// Read between texels; dry floor and walls lend the nearest water's.
fn drifted_from(at: vec2<f32>) -> vec4<f32> {
    let i = vec2<i32>(floor(at));
    let f = at - floor(at);
    let near = vec2<i32>(floor(at + 0.5));
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < 4; k = k + 1) {
        let on = vec2<i32>(k & 1, k >> 1u);
        var c = i + on;
        if (was_at(c).w < DRY) { c = near; }
        if (!held(c)) { continue; }
        let share = mix(1.0 - f, f, vec2<f32>(on));
        sum += drift_was[c.y * RIPPLE_SIZE + c.x] * (share.x * share.y);
    }
    return sum;
}

fn off_rim(p: vec2<i32>) -> f32 {
    return f32(min(min(p.x, p.y), min(RIPPLE_SIZE - 1 - p.x, RIPPLE_SIZE - 1 - p.y)));
}

// Where water whitens, broad and small, 0 to 1: patches that stood still would trail streaks.
fn whitens_at(q: vec2<f32>, t: f32) -> vec2<f32> {
    return vec2<f32>(smoothstep(0.2, 0.75, boiling(q / FOAM_PATCH + 41.0, t * 0.4)), boiling(q / 0.21 + 19.0, t * 0.7));
}

// How much of a running sheet's front it is there: the water before it is all but none.
fn front_at(at: vec2<f32>, flow: vec2<f32>, speed: f32) -> f32 {
    if (speed <= FRONT_RUNS.x) { return 0.0; }
    let ahead = water_at(at + flow / speed * FRONT_WIDE);
    // A wall is no front: white all along it draws the water as a loaf set down in the room.
    if (ahead.depth < 0.0) { return 0.0; }
    return smoothstep(FRONT_RUNS.x, FRONT_RUNS.y, speed) * (1.0 - smoothstep(0.0, FRONT_THIN, ahead.depth));
}

// The share of the four ways a wall stands within `near` metres, 1 from two on.
fn by_a_wall(at: vec2<f32>, near: f32) -> f32 {
    var walls = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        let on = select(vec2<f32>(0.0, f32(k * 2 - 5)), vec2<f32>(f32(k * 2 - 1), 0.0), k < 2);
        for (var off = near; off > 0.0; off -= WALLS_THIN) {
            if (water_at(at + on * off).depth < 0.0) {
                walls += 0.7;
                break;
            }
        }
    }
    return min(walls, 1.0);
}

// Carried on by the current and its eddies, pushed about by what is in it, and whitened.
@compute @workgroup_size(8, 8, 1)
fn carry(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let out = p.y * RIPPLE_SIZE + p.x;
    let at = (vec2<f32>(ripples.window.xy + p) + 0.5) * RIPPLE_TEXEL;
    let water = water_at(at);
    if (water.depth < DRY) {
        next[out] = vec4<f32>(0.0, 0.0, 0.0, select(0.0, WALLED, water.depth < 0.0));
        drift_next[out] = vec4<f32>(0.0);
        return;
    }
    let dt = ripples.step.x;
    let t = ripples.bed.w;
    let speed = length(water.flow);
    let rapid = smoothstep(RAPID_RUNS.x, RAPID_RUNS.y, speed) * smoothstep(RAPID_DEEP.x, RAPID_DEEP.y, water.depth);

    let turns = EDDY_STILL + EDDY_STIR * water.stir + EDDY_FAST * min(speed, 2.0);
    let q = at / EDDY;
    let d = 0.2;
    let here = boiling(q, t * 0.9);
    let eddy = vec2<f32>(boiling(q + vec2<f32>(0.0, d), t * 0.9) - here, here - boiling(q + vec2<f32>(d, 0.0), t * 0.9)) / d;
    let way = water.flow + eddy * turns;

    let source = p + ripples.window.zw;
    let gone = way * (dt / RIPPLE_TEXEL);
    var s = carried_from(vec2<f32>(source) - gone);
    if (dot(gone, gone) < 1e-5) { s = was_at(source).xyz; }
    let drift = (drifted_from(vec2<f32>(source) - gone) - way.xyxy * dt) * ripples.drifts.xxyy;
    drift_next[out] = drift;

    // Pressed about, not lifted: what it raises here it lowers beside.
    let stirred = NEVER_STILL + water.stir * water.stir * (0.35 + 0.65 * water.stir);
    let coarse = boiling(at / CHOP_WIDE + 3.7, t * CHOP_QUICK);
    let fine = boiling(at / (0.47 * CHOP_WIDE) + 11.3, t * CHOP_QUICK * 1.7);
    s.x += dt * dt * CHOPS * max(stirred, RAPID_STIRS * rapid) * (0.8 * coarse + 1.1 * fine - 0.95);
    if (rapid > 0.0) {
        s.x += dt * dt * RAPID_CHOPS * rapid * (boiling(at / RAPID_WIDE + 17.9, t * RAPID_QUICK) - 0.5);
    }

    var made = 0.0;
    var climbed = 0.0;
    let at_walls = smoothstep(WALLS_DEEP.x, WALLS_DEEP.y, water.depth);
    let strikes = smoothstep(RAPID_RUNS.x, RAPID_RUNS.y, speed) * at_walls;
    if (strikes > 0.0) {
        // In tongues, white as they rise: level along a wall its edge is a pane's, and bare it is glass.
        let climbs = strikes * by_a_wall(at, CLIMB_NEAR) * (2.0 * boiling(at / CLIMB_WIDE + 29.3, t * CLIMB_QUICK) - 1.0);
        s.x += dt * CLIMBS * climbs;
        climbed = CLIMB_WHITE * max(climbs, 0.0);
    }
    for (var k = 0u; k < u32(ripples.step.z); k = k + 1u) {
        let stir = ripples.stirs[k];
        let off = (at - stir.at.xy) / stir.at.z;
        let r2 = dot(off, off);
        if (r2 > 6.0) { continue; }
        let near = exp(-1.5 * r2);
        // Heaped before it and drawn down behind; a plunge's crater thrown up round it.
        s.x += dt * (dot(stir.going.xy, off) * PUSHES * near - stir.at.w * (1.0 - 1.5 * r2) * near);
        made += stir.going.z * near * (0.25 + 1.5 * boiling(at / 0.13 + f32(k) * 7.0, t * 3.0));
    }

    // White where the field breaks, in rags and not in columns' squares.
    let first = ripples.drifts.z;
    let whitened = mix(whitens_at(at + drift.zw + 7.0, t), whitens_at(at + drift.xy, t), first) - 0.5;
    // Two patterns' mean is flatter than either: left so, foam swells and thins at each half period.
    let whitens = saturate(0.5 + whitened / sqrt(first * first + (1.0 - first) * (1.0 - first)));
    // However thin, water faster than its own waves is beaten full of air.
    let waves = sqrt(9.81 * max(water.depth, 0.01));
    let races = smoothstep(RACES.x, RACES.y, speed / waves) * smoothstep(RACES_BEATEN.x, RACES_BEATEN.y, water.stir) * smoothstep(RACES_DEEP.x, RACES_DEEP.y, water.depth);
    let holds = mix(FOAM_SHOAL, 1.0, max(smoothstep(FOAM_DEEP.x, FOAM_DEEP.y, water.depth), races));
    // Water that breaks hard is white all the time: in patches there, it surges in from nowhere.
    let ragged = (0.35 + 1.3 * whitens.y) * mix(0.2 + 1.1 * whitens.x, 1.0, smoothstep(0.25, 0.8, water.foam));
    let front = FRONT_WHITE * front_at(at, water.flow, speed);
    let white = max(min(water.foam * ragged * holds, 1.0), front);
    let lasts = mix(FOAM_LACE, FOAM_WHITE, smoothstep(0.2, 0.75, s.z)) * mix(FOAM_BURSTS, 1.0, holds) * (0.5 + 1.2 * whitens.x);
    var foam = s.z * exp(-dt / lasts);
    foam += max(white - foam, 0.0) * min(dt * FOAM_COMES, 1.0);
    let rolls = smoothstep(FRONT_FAST.x, FRONT_FAST.y, speed) * (0.3 + 0.9 * whitens.y);
    s.x += dt * FRONT_HEAVES * front * rolls;
    foam += max(front * rolls - foam, 0.0) * min(dt * FRONT_COMES, 1.0);
    foam += climbed * dt * max(CLIMB_MOST * smoothstep(0.15, 0.7, whitens.y) - foam, 0.0);
    // Past the field's rim no wall whitens: whole up to there, its white ends in a lump.
    let rubs = smoothstep(RUBS_RUNS.x, RUBS_RUNS.y, speed) * at_walls * smoothstep(RUBS_RIM.x, RUBS_RIM.y, off_rim(p));
    if (rubs > 0.0) {
        // Its swell hides the last 15 cm from the eye: froth no wider is not seen.
        let wide = mix(RUBS_WIDE.x, RUBS_WIDE.y, boiling(at / RUBS_WIDE.y + 5.3, t * 1.7));
        let beaten = RUBS_WHITE * rubs * min(by_a_wall(at, wide) / 0.7, 1.0) * smoothstep(0.05, 0.4, whitens.y);
        foam += max(beaten - foam, 0.0) * min(dt * FOAM_COMES, 1.0);
    }
    // A film has little water to beat white: a foot in it leaves a print, not a mat of foam.
    foam += made * dt * max(mix(FOAM_STAMPED, 1.0, holds) - foam, 0.0);

    let high = min(HIGHEST, HIGHEST_SHARE * water.depth);
    next[out] = vec4<f32>(clamp(s.x, -high, high), clamp(s.y, -high, high), clamp(foam, 0.0, 1.0), water.depth);
}

const GROUP: i32 = 16;
const REACH: i32 = 3;
const TILE: i32 = 22;
const TILE_ALL: u32 = 484u;
// Height and how freely waves run there, then the polynomial as it is worked out.
var<workgroup> tile: array<vec2<f32>, TILE_ALL>;
var<workgroup> once: array<f32, TILE_ALL>;
var<workgroup> twice: array<f32, TILE_ALL>;

fn runs_free(depth: f32) -> f32 {
    return clamp(depth / RUNS_FREE, 0.0, 1.0);
}

// Between two texels as freely as in the shallower; none past a wall or onto a dry floor.
fn between(t: i32, on: i32) -> f32 {
    return min(tile[t].y, tile[t + on].y);
}

fn spread_h(t: i32) -> f32 {
    return between(t, 1) * (tile[t].x - tile[t + 1].x) + between(t, -1) * (tile[t].x - tile[t - 1].x)
        + between(t, TILE) * (tile[t].x - tile[t + TILE].x) + between(t, -TILE) * (tile[t].x - tile[t - TILE].x);
}

fn spread_once(t: i32) -> f32 {
    return between(t, 1) * (once[t] - once[t + 1]) + between(t, -1) * (once[t] - once[t - 1])
        + between(t, TILE) * (once[t] - once[t + TILE]) + between(t, -TILE) * (once[t] - once[t - TILE]);
}

fn spread_twice(t: i32) -> f32 {
    return between(t, 1) * (twice[t] - twice[t + 1]) + between(t, -1) * (twice[t] - twice[t - 1])
        + between(t, TILE) * (twice[t] - twice[t + TILE]) + between(t, -TILE) * (twice[t] - twice[t - TILE]);
}

// Foam's picture drawn out too far looks like hair: its drift is evened out where it shears.
fn unsheared(p: vec2<i32>) -> vec4<f32> {
    let own = drift_was[p.y * RIPPLE_SIZE + p.x];
    var beside = array<vec4<f32>, 4>(own, own, own, own);
    for (var k = 0; k < 4; k = k + 1) {
        let on = select(vec2<i32>(0, k * 2 - 5), vec2<i32>(k * 2 - 1, 0), k < 2) * SHEAR_REACH;
        let c = p + on;
        // Only through open water: none is evened with what runs past a wall.
        if (was_at(c).w >= DRY && was_at(p + on / 2).w >= DRY) { beside[k] = drift_was[c.y * RIPPLE_SIZE + c.x]; }
    }
    let across = (beside[1] - beside[0]) / (2.0 * f32(SHEAR_REACH) * RIPPLE_TEXEL);
    let along = (beside[3] - beside[2]) / (2.0 * f32(SHEAR_REACH) * RIPPLE_TEXEL);
    let drawn = sqrt(vec2<f32>(dot(across.xy, across.xy) + dot(along.xy, along.xy), dot(across.zw, across.zw) + dot(along.zw, along.zw)));
    let evens = SHEAR_EVENS * smoothstep(vec2<f32>(SHEAR.x), vec2<f32>(SHEAR.y), drawn);
    return mix(own, (beside[0] + beside[1] + beside[2] + beside[3]) * 0.25, evens.xxyy);
}

@compute @workgroup_size(16, 16, 1)
fn advance(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let corner = vec2<i32>(group.xy) * GROUP - REACH;
    for (var k = 0u; k < 2u; k = k + 1u) {
        let t = index + k * 256u;
        if (t < TILE_ALL) {
            let c = corner + vec2<i32>(i32(t) % TILE, i32(t) / TILE);
            var s = vec4<f32>(0.0, 0.0, 0.0, WALLED);
            if (all(c >= vec2<i32>(0)) && all(c < vec2<i32>(RIPPLE_SIZE))) { s = was[c.y * RIPPLE_SIZE + c.x]; }
            tile[t] = vec2<f32>(s.x, runs_free(s.w));
        }
    }
    workgroupBarrier();
    for (var k = 0; k < 2; k = k + 1) {
        let n = i32(index) + k * 256;
        if (n < 400) {
            let t = (n / 20 + 1) * TILE + n % 20 + 1;
            once[t] = WAVES_3 * spread_h(t) + WAVES_2 * tile[t].x;
        }
    }
    workgroupBarrier();
    for (var k = 0; k < 2; k = k + 1) {
        let n = i32(index) + k * 256;
        if (n < 324) {
            let t = (n / 18 + 2) * TILE + n % 18 + 2;
            twice[t] = spread_once(t) + WAVES_1 * tile[t].x;
        }
    }
    workgroupBarrier();

    let p = vec2<i32>(id.xy);
    let at = p.y * RIPPLE_SIZE + p.x;
    let own = was[at];
    if (own.w < DRY) {
        drift_next[at] = vec4<f32>(0.0);
        next[at] = own;
        return;
    }
    drift_next[at] = unsheared(p);
    let t = (i32(local.y) + REACH) * TILE + i32(local.x) + REACH;
    let dt = ripples.step.x;
    let calms = CALMS + FILM_CALMS * (1.0 - smoothstep(0.01, 0.07, own.w)) + 1.5 * own.z + RIM_CALMS * (1.0 - smoothstep(0.0, RIM, off_rim(p)));
    let rising = (own.x - own.y) * exp(-calms * dt);
    var h = own.x + rising - GRAVITY / RIPPLE_TEXEL * dt * dt * spread_twice(t);
    let steep = length(vec2<f32>(tile[t + 1].x - tile[t - 1].x, tile[t + TILE].x - tile[t - TILE].x)) / (2.0 * RIPPLE_TEXEL);
    let broken = smoothstep(BREAKS.x, BREAKS.y, steep);
    h -= (SMOOTHS + BREAK_FALLS * broken) * dt * 60.0 * spread_h(t);
    h *= exp(-0.25 * calms * dt);
    let foam = own.z + broken * BREAK_FOAM * smoothstep(FOAM_DEEP.x, FOAM_DEEP.y, own.w) * dt * (1.0 - own.z);
    let high = min(HIGHEST, HIGHEST_SHARE * own.w);
    next[at] = vec4<f32>(clamp(h, -high, high), own.x, foam, own.w);
}

// Crests are drawn up and troughs laid flat: as high as they are deep, waves are gel.
fn peaked(h: f32) -> f32 {
    return PEAKS * (exp(h / PEAKS) - 1.0);
}

fn stands(p: vec2<i32>) -> vec4<f32> {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(RIPPLE_SIZE - 1));
    let s = was[q.y * RIPPLE_SIZE + q.x];
    return vec4<f32>(peaked(mix(s.y, s.x, ripples.step.y)), s.z, s.w, 0.0);
}

fn drifts_at(p: vec2<i32>) -> vec4<f32> {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(RIPPLE_SIZE - 1));
    return drift_was[q.y * RIPPLE_SIZE + q.x];
}

// As drawn: between its last two steps; in a wall the water beside it, so none is read as level.
@compute @workgroup_size(8, 8, 1)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    var own = stands(p);
    if (own.z < DRY) {
        var sum = vec3<f32>(0.0);
        var drifts = vec4<f32>(0.0);
        for (var k = 0; k < 25; k = k + 1) {
            let c = p + vec2<i32>(k % 5 - 2, k / 5 - 2);
            let s = stands(c);
            if (s.z >= DRY) {
                sum += vec3<f32>(s.xy, 1.0);
                drifts += drifts_at(c);
            }
        }
        // Water is drawn up to 12.5 cm past its column, to a wall thinner than one (ADR 0429).
        for (var k = 0; k < 8 && own.z < 0.0 && sum.z == 0.0; k = k + 4) {
            for (var way = 0; way < 4; way = way + 1) {
                let far = (3 + k / 4) * (1 - 2 * (way & 1));
                let c = p + select(vec2<i32>(0, far), vec2<i32>(far, 0), way < 2);
                let s = stands(c);
                if (s.z >= DRY) {
                    sum += vec3<f32>(s.xy, 1.0);
                    drifts += drifts_at(c);
                }
            }
        }
        textureStore(drift_out, p, drifts / max(sum.z, 1.0));
        let lent = sum.xy / max(sum.z, 1.0) * select(0.0, 1.0, own.z < 0.0);
        textureStore(face_out, p, vec4<f32>(lent.x, 0.0, 0.0, lent.y));
        return;
    }
    // Its last step taken back by the share of it not yet shown.
    let way = water_at((vec2<f32>(ripples.window.xy + p) + 0.5) * RIPPLE_TEXEL).flow;
    textureStore(drift_out, p, drifts_at(p) + way.xyxy * (ripples.step.x * (1.0 - ripples.step.y)));
    var beside = array<f32, 4>(own.x, own.x, own.x, own.x);
    for (var k = 0; k < 4; k = k + 1) {
        let on = select(vec2<i32>(0, k * 2 - 5), vec2<i32>(k * 2 - 1, 0), k < 2);
        let s = stands(p + on);
        if (s.z >= 0.0) { beside[k] = s.x; }
    }
    let slope = vec2<f32>(beside[1] - beside[0], beside[3] - beside[2]) / (2.0 * RIPPLE_TEXEL);
    let fade = smoothstep(0.0, RIM, off_rim(p));
    textureStore(face_out, p, vec4<f32>(own.x, slope, own.y) * fade);
}
