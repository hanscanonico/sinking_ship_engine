// The view with the eye in the open sea (ADR 0615): the day down in it, shafts, the waves over it.

#import common
#import dither
#import sea_contact
#import sea_wash
#import shadow_map
#import under_view

// Per cascade: the height's slope along x and z, the sideways shift's stretch along x and z.
@group(1) @binding(4) var leans: texture_2d_array<f32>;
// The frame's depth once the sea is drawn; `depth` is from before.
@group(1) @binding(5) var with_sea: texture_depth_2d;
// The sea's foam, as `ocean.wgsl` has it: its rafts, and its bubbles.
@group(1) @binding(6) var under_lace: texture_2d<f32>;
@group(1) @binding(7) var under_froth: texture_2d<f32>;
// How far its waves moved it the frame before (`waves_move`).
@group(1) @binding(8) var waves_were: texture_2d_array<f32>;

const IOR: f32 = 1.333;
// Lost a metre: of a look, of the day on its way down; and sent on a metre, of the light there.
const SEEN: vec3<f32> = vec3<f32>(0.36, 0.100, 0.080);
const DOWN: vec3<f32> = vec3<f32>(0.30, 0.075, 0.052);
const SENT: vec3<f32> = vec3<f32>(0.0060, 0.0170, 0.0225);
// By night the water sends so much more, or a swimmer under it sees nothing at all.
const NIGHT_LIFT: f32 = 6.5;
const NIGHT_LUX: vec2<f32> = vec2<f32>(5.0, 300.0);
// Metres past which there is only the water.
const FARTHEST: f32 = 60.0;
// The sun's shafts: looks along the ray, and how the waves over it gather its light.
const SHAFT_STEPS: u32 = 10u;
const LIT_LOOKS: u32 = 6u;
const LIT_HALVES: u32 = 4u;
const SHAFT_LOST: f32 = 0.16;
const SHAFT_GATHERS: f32 = 19.0;
// `foam_sampler`'s `anisotropy_clamp` (`ocean.rs`): past it, it blurs across as well.
const FOAM_LONGEST: f32 = 8.0;
// How far the murk that sends their light on varies, of itself.
const MURK_VARIES: f32 = 1.3;
// What hangs in it: at how many depths, how far apart for each metre off, how fast down (m/s).
const SNOW: u32 = 11u;
const SNOW_APART: f32 = 0.042;
const SNOW_SINKS: f32 = 0.006;
// The share of places that hold a flake in a swarm, and what it sends on of the light on it.
const SNOW_MOST: f32 = 0.9;
const SNOW_SENDS: vec3<f32> = vec3<f32>(0.018, 0.040, 0.044);
// Half across, metres, the least and the widest; how far those by the eye blur, and up to where.
const SNOW_WIDE: vec2<f32> = vec2<f32>(0.0006, 0.0021);
const SNOW_BLURS: f32 = 0.003;
const SNOW_SHARP: f32 = 1.1;
// Seconds the eye takes each in over.
const SNOW_SHUTTER: f32 = 0.005;
const NEAR_FACE: f32 = 0.12;
// Metres her wash and her wake lift or sink the face by, at most.
const FACE_WITHIN: f32 = 1.2;
// Of the light a thing has in air, what it has under water, where less comes from beside it.
const LIT_UNDER: f32 = 0.6;
// The least cosine of a look that gets out of the water.
const WINDOW_EDGE: f32 = sqrt(1.0 - 1.0 / (IOR * IOR));
// The cosines over which the window ends, and where its finest ripples are drawn.
const WINDOW_SOFT: f32 = 0.09;
const WINDOW_BROKEN: f32 = 0.03;
// A pixel's metres along the face those ripples fade out over.
const RIPPLES_NEAR: vec2<f32> = vec2<f32>(0.003, 0.020);
// Of the ripples near the eye, how far they bend what is seen through the face.
const SEEN_RIPPLED: f32 = 0.2;
// Texels of the frame to the looks round what the face mirrors.
const ROUND: f32 = 2.5;
// How far over the face what is drawn there is looked for, metres.
const ABOVE: f32 = 4.0;
// Of the light on it what foam lets down at its thinnest, and how its thickness stops that.
const FOAM_LETS: f32 = 1.0;
const FOAM_STOPS: f32 = 30.0;
// How much of the sun goes on through it the way it went.
const FOAM_GLOWS: f32 = 1.6;
// Of the sun on it, what strays into her shadow from the lit foam and bubbles round it.
const FOAM_STRAYS: f32 = 0.3;
// How much its thinnest hides, and how thick it lies where nothing is seen through it.
const FOAM_VEILS: f32 = 0.35;
const FOAM_WHOLE: f32 = 0.25;
// Of how hard its bubbles tear it, what its edge is torn by.
const FOAM_HOLDS: f32 = 0.4;
// How much its bubbles part that light.
const FOAM_BUBBLED: f32 = 3.2;
// How far its heaps hang under the face, metres, and how many looks find where one is struck.
const FOAM_HANGS: f32 = 0.025;
const HANG_LOOKS: u32 = 5u;
// How far its bubbles shape its heaps.
const HEAPS_BUBBLED: f32 = 0.2;
// The day on a heap's side, and how much its belly loses of what comes down through it.
const FOAM_SIDES: f32 = 0.13;
const FOAM_BELLY: f32 = 0.45;
// How far within its edge its rim goes.
const RIM_WIDE: f32 = 0.16;
// How deep the look dips into a heap, of `FOAM_HANGS`, before it is whole.
const TIP_WIDE: f32 = 0.35;
// The water in it takes the red first.
const FOAM_HUE: vec3<f32> = vec3<f32>(0.80, 0.98, 1.0);
// Of the light the water sends up, what it sends down again.
const FOAM_SENDS: f32 = 0.35;
// Metres either side of where the face should cut the near plane that the cut is looked for.
const CUT_WITHIN: f32 = 0.04;
const CUT_LOOKS: u32 = 10u;
const LAPS_OVER: f32 = 0.0004;
// How high it laps up the glass over the cut, and half its line's width there, metres.
const LAPS: f32 = 0.0026;
const LINE: f32 = 0.001;
const LINE_DARK: f32 = 0.55;
const LINE_BENDS: f32 = 0.0015;
// The bubbles she beats down: how far off they are looked for, what a metre of them hides.
const CLOUD_FAR: f32 = 5.0;
const CLOUD_STEPS: u32 = 12u;
const CLOUD_HIDES: f32 = 3.0;
const CLOUD_LIGHT: f32 = 0.32;
// How far under the face it is looked for, metres, and what is left to see past where it is shut.
const CLOUD_DEEP: f32 = 2.2;
const CLOUD_SHUT: f32 = 0.02;
// How far its bubbles part it, and metres a side of their picture there.
const CLOUD_GRAIN: f32 = 0.7;
const CLOUD_GRAIN_TILE: f32 = 1.1;
// How far that picture tears its billows, metres for a whole slope of it, and how those lie.
const CLOUD_TEARS: f32 = 0.45;
const TILTED: mat3x3<f32> = mat3x3<f32>(0.0, 0.8, 0.6, -0.8, 0.36, -0.48, -0.6, -0.48, 0.64);
// How far up what shades it is looked for, metres, how much that does, and the sun's share in it.
const CLOUD_UP: f32 = 0.2;
const CLOUD_SHADES: f32 = 1.6;
const CLOUD_SUN: f32 = 0.6;
// Its single bubbles: at how many depths, how far apart for each metre off, how fast up (m/s).
const RISEN: u32 = 11u;
const RISEN_APART: f32 = 0.022;
const RISEN_SPEED: f32 = 0.22;
// The share of places that hold one where the water is beaten white, and their light.
const RISEN_MOST: f32 = 0.95;
const RISEN_LIGHT: f32 = 0.9;
// Half across, metres, the least and the widest; the sun in one; how far those by the eye blur.
const RISEN_WIDE: vec2<f32> = vec2<f32>(0.0006, 0.0035);
const RISEN_GLINT: f32 = 2.0;
const RISEN_BLURS: f32 = 0.004;
// Those that rub along what stands in it: how far down (m), what they hide, how far off (m).
const RUB_DEEP: f32 = 0.6;
const RUB_HIDES: f32 = 0.7;
const RUB_NEAR: vec2<f32> = vec2<f32>(1.6, 3.5);
// How much smaller their picture is than the cloud's, and its second reading than that.
const RUB_FINER: f32 = 1.7;
const RUB_SECOND: f32 = 3.3;

struct Sea {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) round: vec3<f32>,
    @location(2) @interpolate(flat) face: vec3<f32>,
    // The sun's light under the face, before pre-exposure, and the sky's.
    @location(3) @interpolate(flat) sun: vec3<f32>,
    @location(4) @interpolate(flat) day: vec3<f32>,
    // How far off the cut lies at eight places along it, metres, and whether they go down the screen.
    @location(5) @interpolate(flat) cut_a: vec4<f32>,
    @location(6) @interpolate(flat) cut_b: vec4<f32>,
    @location(7) @interpolate(flat) upright: u32,
};

fn mip(foot: f32, c: u32) -> f32 {
    return clamp(log2(max(foot, 1e-6) / sea_contact.cascades[c].y), 0.0, CONTACT_LAST_MIP);
}

fn lying(water: vec2<f32>, c: u32) -> vec2<f32> {
    return water * sea_contact.cascades[c].x + CONTACT_HALF_TEXEL;
}

// The waves' slope over a place in the water, and how far they squeeze it there: a crest's sign.
fn leaning(water: vec2<f32>, foot: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let d = textureSampleLevel(leans, contact_sampler, lying(water, c), i32(c), mip(foot, c));
        sum += vec3<f32>(d.xy, -d.z - d.w);
    }
    return sum;
}

// The ripples' slopes on two sheets turned from each other, `small` times finer.
fn crossed_leans(water: vec2<f32>, small: f32, foot: f32) -> vec2<f32> {
    let p = water * small;
    let turned = vec2<f32>(p.x * CROSSED.x - p.y * CROSSED.y, p.x * CROSSED.y + p.y * CROSSED.x);
    let lod = mip(foot * small, 2u);
    let one = textureSampleLevel(leans, contact_sampler, lying(p, 2u), 2, lod).xy;
    let other = textureSampleLevel(leans, contact_sampler, lying(turned, 2u), 2, lod).xy;
    let back = vec2<f32>(other.x * CROSSED.x + other.y * CROSSED.y, other.y * CROSSED.x - other.x * CROSSED.y);
    return (one + back) * 0.7071068;
}

// The ripples finer than the cascades have, as `ocean.wgsl` draws them near the eye.
fn fine_leans(water: vec2<f32>, foot: f32) -> vec2<f32> {
    return (crossed_leans(water, FINE_SMALL.x, foot) + 0.8 * crossed_leans(water.yx, FINE_SMALL.y, foot).yx) * FINE_LEANS;
}

// How much of the light on water turned `cos_in` from its look is thrown back into it.
fn thrown_back(cos_in: f32) -> f32 {
    let k = 1.0 - IOR * IOR * (1.0 - cos_in * cos_in);
    if (k <= 0.0) { return 1.0; }
    let cos_out = sqrt(k);
    let s = (IOR * cos_in - cos_out) / (IOR * cos_in + cos_out);
    let p = (IOR * cos_out - cos_in) / (IOR * cos_out + cos_in);
    return 0.5 * (s * s + p * p);
}

// Its mean over `soft` either way: past the edge what goes out grows as a root, else smoothly.
fn thrown_back_over(cos_in: f32, soft: f32) -> f32 {
    let past = max(vec2<f32>(cos_in - soft, cos_in + soft) - WINDOW_EDGE, vec2<f32>(0.0));
    let mid = max(0.5 * (past.x + past.y), 1e-5);
    let grows = (1.0 - thrown_back(min(WINDOW_EDGE + mid, 1.0))) / sqrt(mid);
    return 1.0 - saturate(grows * (past.y * sqrt(past.y) - past.x * sqrt(past.x)) / (3.0 * soft));
}

// Toward the sun, as the water bends it.
fn sun_in_water() -> vec3<f32> {
    let l = g.sun_dir.xyz;
    let aside = l.xz / IOR;
    return vec3<f32>(aside.x, sqrt(max(1.0 - dot(aside, aside), 0.0)), aside.y);
}

fn sea_at(uv: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(with_sea));
    return textureLoad(with_sea, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0);
}

fn drawn_at(uv: vec2<f32>, step: vec2<f32>) -> vec3<f32> {
    let on = uv + step;
    let at = select(uv - step, on, sea_at(on) > depth_at(on));
    return world_at(at, sea_at(at));
}

// Whether the glass is in the sea there, by what is drawn past it.
fn drowned(uv: vec2<f32>) -> bool {
    let dir = normalize(world_at(uv, 0.5) - under.eye.xyz);
    let sea = sea_at(uv);
    let solid = depth_at(uv);
    if (sea > solid) {
        // By the drawn triangle itself: near level its slope reckoned took the one side for the other.
        let pixel = 1.0 / vec2<f32>(textureDimensions(with_sea));
        let p = world_at(uv, sea);
        let n = cross(drawn_at(uv, vec2<f32>(pixel.x, 0.0)) - p, drawn_at(uv, vec2<f32>(0.0, pixel.y)) - p);
        return dot(n, dir) * n.y > 0.0;
    }
    if (solid > 0.0) {
        let p = world_at(uv, solid);
        return p.y < drawn_high(p.xz);
    }
    return dir.y < 0.0;
}

// Metres the cut lies off where it is reckoned, `along` the screen; y 0 where nothing tells.
fn cut_at(along: f32, upright: bool, zero: f32, grown: vec2<f32>) -> vec2<f32> {
    let main = select(grown.xy, grown.yx, upright);
    let there = -(zero + main.x * along) / main.y;
    // What of it is on the screen.
    let one = (0.002 - there) * main.y;
    let two = (0.998 - there) * main.y;
    let least = max(-CUT_WITHIN, min(one, two));
    let most = min(CUT_WITHIN, max(one, two));
    if (least >= most) { return vec2<f32>(0.0); }
    var low = least;
    var high = most;
    var seen = 0.0;
    for (var k = 0u; k < CUT_LOOKS; k = k + 1u) {
        let mid = 0.5 * (low + high);
        let across = there + mid / main.y;
        let uv = select(vec2<f32>(along, across), vec2<f32>(across, along), upright);
        // By a wall alone, where no sea is drawn before it, a close look cannot tell.
        seen = max(seen * 0.6, f32(sea_at(uv) > depth_at(uv)));
        if (drowned(uv)) { low = mid; } else { high = mid; }
    }
    return vec2<f32>(0.5 * (low + high) + LAPS_OVER, f32(low > least && high < most && seen > 0.2));
}

fn cut_of(i: Sea, k: i32) -> f32 {
    var a = i.cut_a;
    var b = i.cut_b;
    let at = u32(clamp(k, 0, 7));
    return select(a[at % 4u], b[at % 4u], at > 3u);
}

// Curved through its eight places: joined straight, the line had corners.
fn cut_off(i: Sea, along: f32) -> f32 {
    let at = clamp(along * 8.0 - 0.5, 0.0, 7.0);
    let k = min(i32(at), 6);
    let f = at - f32(k);
    let a = cut_of(i, k - 1);
    let b = cut_of(i, k);
    let c = cut_of(i, k + 1);
    let d = cut_of(i, k + 2);
    return b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)));
}

// The line on the glass `along` it: metres it has climbed, half its width, and how it glints.
fn glass_line(along: f32, t: f32) -> vec3<f32> {
    let slow = noise(vec2<f32>(along * 5.0 + t * 0.9, t * 0.7));
    let quick = noise(vec2<f32>(along * 14.0 - t * 1.3, t * 1.6 + 5.0));
    let fine = noise(vec2<f32>(along * 41.0 + t * 0.6, t * 2.1 + 9.0));
    let wide = noise(vec2<f32>(along * 9.0 - t * 0.8, t * 0.5 + 3.0));
    let glints = noise(vec2<f32>(along * 23.0 + t, t * 1.4));
    return vec3<f32>(LAPS * (1.1 * slow * slow + 0.35 * quick + 0.12 * fine), LINE * (0.5 + 1.1 * wide), smoothstep(0.45, 0.8, glints));
}

// Thin and dark where the glass bends the light away, with a broken bright thread on its lip.
fn sea_lined(clear: vec4<f32>, seen: vec3<f32>, over: f32, line: vec3<f32>, round: vec3<f32>) -> vec4<f32> {
    let at = over / line.y;
    let c = mix(seen, clear.rgb, smoothstep(-0.35, 0.35, at));
    let dark = exp(-(at + 0.3) * (at + 0.3) * 4.0);
    let lip = exp(-(at - 0.55) * (at - 0.55) * 12.0) * line.z;
    return vec4<f32>(c * (1.0 - LINE_DARK * dark) + round * 1.3 * lip, clear.a);
}

fn solid_noise(p: vec3<f32>) -> f32 {
    let k = floor(p.z);
    let f = p.z - k;
    let turn = vec2<f32>(37.0, 17.0);
    return mix(value_noise(p.xy + k * turn), value_noise(p.xy + (k + 1.0) * turn), f * f * (3.0 - 2.0 * f));
}

// Single bubbles on their way up out of what she beats down, and what is left to see past them.
fn bubbles_risen(i: Sea, eye: vec3<f32>, dir: vec3<f32>, path: f32, t: f32) -> vec4<f32> {
    var light = vec3<f32>(0.0);
    var clear = 1.0;
    let l = sun_in_water();
    for (var k = 0u; k < RISEN; k = k + 1u) {
        let d = 0.35 * pow(1.26, f32(k));
        if (d > path) { break; }
        let p = eye + dir * d;
        let water = p.xz - sea_contact.stream.xy;
        let wide = RISEN_APART * max(d, 1.2);
        let on = vec3<f32>(water.x, p.y - RISEN_SPEED * t, water.y) / wide;
        let cell = floor(on);
        let seed = cell.xy + cell.z * vec2<f32>(37.0, 17.0) + f32(k) * 5.3;
        let here = rnd(seed + 1.3);
        if (here > RISEN_MOST) { continue; }
        let at = 0.5 + 0.18 * sin(vec3<f32>(rnd(seed), rnd(seed + 3.7), rnd(seed + 9.2)) * 6.28 + t * vec3<f32>(2.1, 0.7, 1.7));
        let off = (on - cell - at) * wide;
        let size = mix(RISEN_WIDE.x, RISEN_WIDE.y, pow(rnd(seed + 5.1), 4.0));
        let soft = d * g.screen.w * 0.8 + RISEN_BLURS * max(0.9 - d, 0.0);
        let past = dot(off, dir);
        let side = off - dir * past;
        let aside = length(side);
        // Gone before the look leaves its cell: cut by that, they were squares.
        let whole = 1.0 - smoothstep(0.12, 0.2, abs(past) / wide);
        if (aside > size + soft || whole <= 0.0) { continue; }
        // By how white it is beaten there, and not far under that.
        let deep = max(i.face.x + dot(i.face.yz, p.xz - eye.xz) - p.y, 0.0);
        let white = max(wakes_at(water, 0.3).w, way_wash(p.xz, 0.3).foam);
        // In swarms: as many everywhere, they were specks on the glass.
        let swarm = smoothstep(0.35, 0.7, solid_noise(vec3<f32>(water, p.y - RISEN_SPEED * t) * 2.3));
        if (here > RISEN_MOST * swarm * smoothstep(0.15, 0.7, white) * exp(-deep / (0.1 + 0.6 * white))) { continue; }
        // A mirror by its rim, of the sky above and the dark below: lit all round, it was a ring.
        let out_by = min(aside / size, 0.985);
        let n = side * (out_by / max(aside, 1e-5)) - dir * sqrt(1.0 - out_by * out_by);
        let thrown = reflect(dir, n);
        let mirrors = mix(0.06, 1.0, smoothstep(0.6, 0.78, out_by));
        let sun = i.sun * (RISEN_GLINT * pow(max(dot(thrown, l), 0.0), 24.0));
        let sharp = (i.day * smoothstep(0.35, 0.9, thrown.y) + sun) * mirrors;
        let sent = mix(sharp, i.day * 0.4 + i.sun * 0.06, soft / (size + soft));
        let covers = whole * (1.0 - smoothstep(size - soft, size + soft, aside)) * min(1.5 * size / soft, 1.0)
            * mix(1.0, 0.4, smoothstep(0.7, 0.35, d));
        light += sent * exp(-DOWN * deep * 2.0 - SEEN * d) * (covers * clear);
        clear *= 1.0 - 0.6 * mirrors * covers;
    }
    return vec4<f32>(light * (RISEN_LIGHT * pre_exposure()), clear);
}

// The bubbles' picture on three planes at once, by how square on each is looked at.
fn cloud_grain(at: vec3<f32>, facing: vec3<f32>, lod: f32) -> vec4<f32> {
    let p = at / CLOUD_GRAIN_TILE;
    var sum = vec4<f32>(0.0);
    if (facing.x > 0.03) { sum += facing.x * textureSampleLevel(under_froth, foam_sampler, p.zy, lod); }
    if (facing.y > 0.03) { sum += facing.y * textureSampleLevel(under_froth, foam_sampler, p.xz, lod); }
    if (facing.z > 0.03) { sum += facing.z * textureSampleLevel(under_froth, foam_sampler, p.xy, lod); }
    return sum / dot(facing * step(vec3<f32>(0.03), facing), vec3<f32>(1.0));
}

// The light off what stands at `at`, `s` metres off, with the bubbles that rub along her plates.
fn bubbles_rub(i: Sea, light: vec3<f32>, at: vec3<f32>, dir: vec3<f32>, s: f32) -> vec3<f32> {
    if (s > RUB_NEAR.y || !hull_given()) { return light; }
    let q = hull_local(at);
    let off_her = abs(q.z) - hull_section(q.x).x;
    let deep = drawn_high(at.xz) - at.y;
    if (off_her > 0.25 || deep > RUB_DEEP || deep < -0.1) { return light; }
    let water = at.xz - sea_contact.stream.xy;
    let white = max(wakes_at(water, 0.15).w, way_wash(at.xz, 0.15).foam);
    if (white < 0.05) { return light; }
    let n = hull_out(q);
    let on = vec3<f32>(dot(n.xz, vec2<f32>(0.8, 0.6)), n.y, dot(n.xz, vec2<f32>(-0.6, 0.8)));
    let facing = pow(abs(on), vec3<f32>(4.0)) / dot(pow(abs(on), vec3<f32>(4.0)), vec3<f32>(1.0));
    let p = RUB_FINER * vec3<f32>(dot(water, vec2<f32>(0.8, 0.6)), at.y, dot(water, vec2<f32>(-0.6, 0.8)));
    let pixel = s * g.screen.w * 1.4 / max(abs(dot(n, dir)), 0.15);
    let lod = log2(max(RUB_FINER * pixel * 1024.0 / CLOUD_GRAIN_TILE, 1.0));
    let one = cloud_grain(p, facing, lod);
    let small = cloud_grain(p * RUB_SECOND + 0.37, facing, lod + log2(RUB_SECOND));
    let billow = solid_noise(TILTED * p * 1.7) * 0.5 + 0.3 * one.x + 0.2 * small.x;
    let least = mix(0.0, 0.75, sqrt(clamp(deep / (RUB_DEEP * white), 0.0, 1.0)));
    let near = 1.0 - smoothstep(RUB_NEAR.x, RUB_NEAR.y, s);
    let hers = near * smoothstep(0.05, 0.35, white) * (1.0 - smoothstep(0.1, 0.25, off_her));
    let covers = hers * smoothstep(least - 0.1, least + 0.45, billow);
    let sun = i.sun * (CLOUD_SUN * 0.25 * sun_by_her(at - dir * 0.05));
    let heaps = mix(0.35, 1.0, one.y) * mix(0.6, 1.3, small.y);
    let lit = (i.day + sun) * FOAM_HUE * (heaps * CLOUD_LIGHT * pre_exposure());
    return mix(light, lit * exp(-DOWN * max(deep, 0.0) * 2.0), RUB_HIDES * covers);
}

// What the bubbles she beats down send along a look, and how much of what is past them they hide.
fn bubbles_seen(i: Sea, eye: vec3<f32>, dir: vec3<f32>, path: f32, roof: f32, first: f32, t: f32) -> vec4<f32> {
    let most = min(path, CLOUD_FAR);
    var clear = 1.0;
    var light = vec3<f32>(0.0);
    var last = 0.0;
    let ahead = pow(abs(vec3<f32>(dot(dir.xz, vec2<f32>(0.8, 0.6)), dir.y, dot(dir.xz, vec2<f32>(-0.6, 0.8)))), vec3<f32>(4.0));
    // Under the face its sheets lie flat, as it does: by the look alone, they were rays.
    let facing = mix(ahead / dot(ahead, vec3<f32>(1.0)), vec3<f32>(0.0, 1.0, 0.0), roof);
    let long = inverseSqrt(mix(1.0, max(abs(dir.y), 0.05), roof));
    let past = CLOUD_SUN * (0.25 + pow(max(dot(dir, sun_in_water()), 0.0), 4.0));
    for (var k = 0u; k < CLOUD_STEPS; k = k + 1u) {
        // Nearly in sheets: looked for anywhere along the way, they were a blur.
        let s = most * pow((f32(k) + mix(0.5, first, 0.08)) / f32(CLOUD_STEPS), 1.4);
        let p = eye + dir * s;
        let level = i.face.x + dot(i.face.yz, p.xz - eye.xz);
        let deep = max(mix(level, sea_contact.sea.x, smoothstep(0.8, 4.0, s)) - p.y, 0.0);
        if (clear < CLOUD_SHUT) { break; }
        let water = p.xz - sea_contact.stream.xy;
        var white = 0.0;
        if (deep < CLOUD_DEEP) { white = max(wakes_at(water, 0.15).w, way_wash(p.xz, 0.15).foam); }
        // As thick as a whole billow would be there: where that is not seen, nothing is looked up.
        let whole = white * smoothstep(0.1, 0.5, white) * exp(-deep / max(0.47 * white, 1e-3)) * smoothstep(0.25, 0.9, s);
        if (whole * (s - last) > 0.0015) {
            // They billow down and rise again as they go by with the water.
            let at = vec3<f32>(dot(water, vec2<f32>(0.8, 0.6)), p.y - 0.09 * t, dot(water, vec2<f32>(-0.6, 0.8)));
            // Torn by its bubbles' picture, and off the noise's own lattice: on that it was bricks.
            let grain = cloud_grain(at, facing, log2(max(s * long * g.screen.w * 1.4 * 1024.0 / CLOUD_GRAIN_TILE, 1.0)));
            let torn = TILTED * (at + CLOUD_TEARS * (grain.zwy - vec3<f32>(0.5, 0.5, 0.555)));
            let fine = solid_noise(torn * 9.0 + 9.0) * 0.42 + 0.07;
            let plume = smoothstep(0.45, 0.66, solid_noise(torn * 2.7) * 0.44 + fine);
            let goes = white * (0.05 + 0.42 * plume);
            // None against the eye: there they are single, and as a cloud they were fog.
            let thick = white * smoothstep(0.1, 0.5, white) * exp(-deep / goes) * (0.08 + plume) * smoothstep(0.25, 0.9, s)
                * (1.0 - CLOUD_GRAIN + 2.0 * CLOUD_GRAIN * grain.x);
            let kept = exp(-CLOUD_HIDES * thick * (s - last));
            if (kept < 0.995) {
                // What lies over it shades it: each billow is bright on top and dark under.
                let heaped = solid_noise((torn + TILTED * vec3<f32>(0.0, CLOUD_UP, 0.0)) * 2.7) * 0.44 + fine;
                let shade = exp(-CLOUD_SHADES * white * smoothstep(0.47, 0.64, heaped) * smoothstep(0.0, CLOUD_UP, deep));
                let falls = i.day * mix(0.35, 1.0, shade) + i.sun * (past * sun_by_her(p) * shade);
                light += falls * exp(-DOWN * deep * 2.0 - SEEN * s) * (clear * (1.0 - kept));
            }
            clear *= kept;
        }
        last = s;
    }
    return vec4<f32>(light * CLOUD_LIGHT * pre_exposure(), clear);
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Sea {
    let eye = under.eye.xyz;
    let here = drawn_high(eye.xz);
    let east = drawn_high(eye.xz + vec2<f32>(0.2, 0.0));
    let south = drawn_high(eye.xz + vec2<f32>(0.0, 0.2));
    let base = covering(vi, vec3<f32>(here, (east - here) / 0.2, (south - here) / 0.2));
    var o: Sea;
    o.clip = base.clip;
    o.uv = base.uv;
    o.round = base.round;
    o.face = base.face;
    let zero = over_plane(vec2<f32>(0.0), o.face);
    let grown = vec2<f32>(over_plane(vec2<f32>(1.0, 0.0), o.face), over_plane(vec2<f32>(0.0, 1.0), o.face)) - zero;
    let upright = abs(grown.x) > abs(grown.y);
    o.upright = u32(upright);
    var cuts: array<vec2<f32>, 8>;
    // Told places: how many, and the sums of a line through them.
    var told = vec4<f32>(0.0);
    var both = 0.0;
    for (var k = 0u; k < 8u; k = k + 1u) {
        let along = (f32(k) + 0.5) / 8.0;
        cuts[k] = cut_at(along, upright, zero, grown);
        told += cuts[k].y * vec4<f32>(1.0, along, cuts[k].x, along * along);
        both += cuts[k].y * along * cuts[k].x;
    }
    let mean = told.xyz / max(told.x, 1.0);
    let spread = told.w - told.x * mean.y * mean.y;
    let climbs = select(0.0, (both - told.x * mean.y * mean.z) / max(spread, 1e-6), spread > 0.02);
    for (var k = 0u; k < 8u; k = k + 1u) {
        let filled = mean.z + climbs * ((f32(k) + 0.5) / 8.0 - mean.y);
        let cut = mix(filled, cuts[k].x, cuts[k].y);
        if (k < 4u) { o.cut_a[k] = cut; } else { o.cut_b[k - 4u] = cut; }
    }
    let l = sun_in_water();
    o.sun = g.sun_color.rgb * smoothstep(-0.02, 0.04, g.sun_dir.y) * (1.0 - thrown_back(l.y)) * cloud_sun_shadow(eye);
    o.day = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)) * 0.93 + o.sun * max(g.sun_dir.y, 0.0) * 0.5;
    let lift = mix(NIGHT_LIFT, 1.0, smoothstep(NIGHT_LUX.x, NIGHT_LUX.y, o.day.g));
    o.sun *= lift;
    o.day *= lift;
    return o;
}

// How the sun's light is gathered or spread by the waves it came in by, about 1 on average.
fn gathered(p: vec3<f32>, l: vec3<f32>, sunk: f32, along: vec2<f32>) -> f32 {
    let water = p.xz + l.xz * (sunk / l.y) - sea_contact.stream.xy;
    // In two halves of the sea one look stands for, as long as they lie: at one place of it, grain.
    let foot = 0.10 + 0.05 * sunk;
    let goes = length(along);
    let way = select(vec2<f32>(1.0, 0.0), along / max(goes, 1e-4), goes > 1e-4);
    let on = way * clamp(0.5 * goes, foot, FOAM_LONGEST * foot);
    let aside = vec2<f32>(-way.y, way.x) * foot;
    var crest = vec2<f32>(0.0);
    for (var c = 1u; c < 3u; c = c + 1u) {
        let wide = sea_contact.cascades[c].x;
        let one = textureSampleGrad(leans, foam_sampler, lying(water - 0.25 * along, c), i32(c), on * wide, aside * wide);
        let other = textureSampleGrad(leans, foam_sampler, lying(water + 0.25 * along, c), i32(c), on * wide, aside * wide);
        crest -= vec2<f32>(one.z + one.w, other.z + other.w);
    }
    // In places they stand thick, in others there are none; and they lose their edges going down.
    let thick = 1.7 * noise(water * 0.16) * noise(water * 0.41 + 7.0) + 0.25;
    let light = exp(clamp(SHAFT_GATHERS * thick * exp(-0.07 * sunk) * crest, vec2<f32>(-2.5), vec2<f32>(2.4)));
    return 0.5 * (light.x + light.y);
}

fn sun_phase(cos_t: f32) -> f32 {
    return 0.6 * cloud_hg(cos_t, 0.8) + 0.5 * cloud_hg(cos_t, 0.15);
}

fn in_the_sea(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(p.x - sea_contact.stream.x, p.y, p.z - sea_contact.stream.y);
}

// How thick the water is with what sends the light on, about 1: it drifts by in clouds.
fn murk(p: vec3<f32>) -> f32 {
    return 1.0 + MURK_VARIES * (solid_noise(TILTED * in_the_sea(p) * 0.6) - 0.5);
}

// The light off what hangs in the water: flakes of all sizes, most at the edge of sight, in swarms.
fn snow(i: Sea, eye: vec3<f32>, dir: vec3<f32>, path: f32, t: f32) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let l = sun_in_water();
    let toward = 0.4 + 0.7 * sun_phase(dot(dir, l));
    let going = vec3<f32>(sea_contact.stream.z, 0.0, sea_contact.stream.w) * (0.5 * SNOW_SHUTTER);
    let across = going - dir * dot(going, dir);
    let goes_by = length(across);
    let by = across / max(goes_by, 1e-6);
    for (var k = 0u; k < SNOW; k = k + 1u) {
        let d = 0.26 * pow(1.36, f32(k));
        if (d > path) { break; }
        let p = eye + dir * d;
        let wide = SNOW_APART * max(d, 0.5);
        let water = in_the_sea(p) + vec3<f32>(0.0, SNOW_SINKS * t, 0.0);
        let cell = floor(water / wide);
        let here = rnd(cell.xy + cell.z * vec2<f32>(37.0, 17.0) + f32(k) * 7.9);
        if (here > SNOW_MOST) { continue; }
        // All its chances from the one: a hash for each costs more.
        let turn = fract(here * vec3<f32>(91.7, 373.1, 1511.3)) * 6.2832;
        let off = water - (cell + 0.5 + 0.2 * sin(turn + t * 0.4)) * wide;
        let past = dot(off, dir);
        // Gone before the look leaves its cell: cut by that, they were squares.
        let whole = 1.0 - smoothstep(0.14, 0.24, abs(past) / wide);
        if (whole <= 0.0) { continue; }
        // Longer one way than the others, each its own, and round where it is out of focus.
        let long = sin(turn.zxy);
        var side = off - dir * past;
        // Drawn out as it goes by, as a lens sees it, and the fainter for it: whole, it left ghosts.
        let drawn = min(goes_by, 0.25 * wide);
        side -= by * clamp(dot(side, by), -drawn, drawn);
        let size = mix(SNOW_WIDE.x, SNOW_WIDE.y, pow(fract(here * 727.9), 10.0));
        let soft = d * g.screen.w * 0.8 + SNOW_BLURS * max(1.0 - d / SNOW_SHARP, 0.0);
        let aside = length(side - long * (dot(side, long) * 0.33 * size / (size + soft)));
        if (aside > size + soft) { continue; }
        let swarm = smoothstep(0.3, 0.75, solid_noise(water * 1.1));
        // Few by the eye: thick there, they were snow falling before it.
        if (here > SNOW_MOST * (0.15 + 0.85 * swarm) * smoothstep(-0.3, 1.4, d)) { continue; }
        // As much light in all, however wide it is blurred.
        let covers = whole * (1.0 - smoothstep(max(size - soft, 0.0), size + soft, aside)) * min(size * size / (soft * soft), 1.0)
            * ((size + soft) / (size + soft + goes_by));
        let deep = max(i.face.x - p.y, 0.0);
        let sun = i.sun * exp(-DOWN * (deep / l.y)) * (gathered(p, l, deep, vec2<f32>(0.0)) * sun_by_her(p) * toward);
        light += (i.day * exp(-DOWN * deep) * 0.3 + sun) * exp(-SEEN * d) * covers;
    }
    return light * SNOW_SENDS;
}

// What `s` metres of water send along a look from `sunk` metres down, of the sky's light alone.
fn day_sent(day: vec3<f32>, dir: vec3<f32>, sunk: f32, s: f32) -> vec3<f32> {
    let up = 0.5 + 0.5 * dir.y;
    let lost = max(SEEN - DOWN * dir.y, vec3<f32>(0.02));
    return day * SENT * exp(-DOWN * sunk) * (1.0 - exp(-lost * s)) / lost * mix(0.03, 0.30, up * up);
}

// And of the sun's, with no shafts in it.
fn sun_sent(sun: vec3<f32>, l: vec3<f32>, dir: vec3<f32>, sunk: f32, s: f32) -> vec3<f32> {
    let lost = max(SEEN - DOWN * (dir.y / l.y), vec3<f32>(0.02));
    return sun * SENT * exp(-DOWN * (sunk / l.y)) * (1.0 - exp(-lost * s)) / lost * sun_phase(dot(dir, l));
}

// Metres along the look to the sea's face as drawn, her waves on it; 1e9 where it meets none.
fn to_waves(uv: vec2<f32>, eye: vec3<f32>, dir: vec3<f32>, solid: f32, over_eye: f32) -> f32 {
    let z = sea_at(uv);
    if (z > solid) {
        let p = world_at(uv, z);
        // Her bilge water, drawn a little past her plating, is no face of the sea's.
        if (abs(p.y - sea_height_at(p.xz, 0.5)) < FACE_WITHIN) { return distance(p, eye); }
    }
    // The near plane cuts it where the eye is all but in it.
    if (over_eye < NEAR_FACE && dir.y > 0.0) { return over_eye / dir.y; }
    return 1e9;
}

fn leant(lean: vec2<f32>, squeeze: f32) -> vec3<f32> {
    return normalize(vec3<f32>(-lean.x / squeeze, 1.0, -lean.y / squeeze));
}

// The way a look goes on over the face; past the window's edge, along it.
fn gets_out(dir: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let cos_in = max(dot(dir, n), 0.0);
    let k = max(1.0 - IOR * IOR * (1.0 - cos_in * cos_in), 0.0);
    return normalize(dir * IOR + n * (sqrt(k) - IOR * cos_in));
}

// What stands in the water round there, and its share; the sky and the sea before a thing do not.
fn solid_round(uv: vec2<f32>, about: vec3<f32>) -> vec4<f32> {
    let texel = ROUND / vec2<f32>(textureDimensions(scene));
    var sum = vec4<f32>(0.0);
    var share = 0.0;
    for (var k = 0u; k < 4u; k = k + 1u) {
        let p = uv + (vec2<f32>(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0) * texel;
        let solid = depth_at(p);
        if (solid <= 0.0 || sea_at(p) > solid) { continue; }
        // The brighter the less: the foam on her plates, thinner here than a pixel, was rows of dots.
        let c = textureSampleLevel(scene, samp, p, 0.0).rgb;
        sum += vec4<f32>(c, 1.0) / (1.0 + dot(c, c) / max(dot(about, about), 1e-9));
        share += 0.25;
    }
    return vec4<f32>(sum.rgb / max(sum.a, 1e-4), share);
}

// How much of the sun she lets by to there; all of it past her shadows' maps.
fn sun_by_her(p: vec3<f32>) -> f32 {
    let view_z = -(g.view * vec4<f32>(p, 1.0)).z;
    if (view_z <= 0.0 || view_z >= g.cascade_splits[3]) { return 1.0; }
    return sun_tap(p, cascade_at(view_z));
}

// The share of the sun's light along a look down from the face that she lets by.
fn lit_along(i: Sea, at: vec3<f32>, down: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    let lost = max(SEEN - DOWN * (down.y / l.y), vec3<f32>(0.02));
    let first = dither(i.clip.xy + 5.588238 * f32(u32(g.camera_pos.w * 60.0) % 64u));
    var lit = vec3<f32>(0.0);
    var left = vec3<f32>(1.0);
    var last = 0.0;
    var was = 1.0;
    for (var k = 0u; k < LIT_LOOKS; k = k + 1u) {
        // As far apart as what is left of the green falls by equal parts.
        let s = min(-log(1.0 - (f32(k) + first) / f32(LIT_LOOKS)) / lost.g, FARTHEST);
        let sun = sun_by_her(at + down * s);
        if (k > 0u && abs(sun - was) > 0.05) {
            // Her shadow's edge itself: by the looks alone it was a weave of dots.
            var near = last;
            var far = s;
            for (var h = 0u; h < LIT_HALVES; h = h + 1u) {
                let mid = 0.5 * (near + far);
                if (abs(sun_by_her(at + down * mid) - was) < 0.5 * abs(sun - was)) { near = mid; } else { far = mid; }
            }
            let on = exp(-lost * mix(near, far, first));
            lit += was * (left - on);
            left = on;
        }
        was = sun;
        last = s;
    }
    return lit + was * left;
}

// How far the water of the face that rests there has moved since the frame before, in the picture.
fn face_moved(uv: vec2<f32>, at: vec3<f32>, rest: vec2<f32>) -> vec2<f32> {
    var was = at - vec3<f32>(under.went.x, 0.0, under.went.z) - waves_move(rest, DRAWN_FOOT);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let cas = sea_contact.cascades[c];
        let lod = clamp(log2(DRAWN_FOOT / cas.y), 0.0, CONTACT_LAST_MIP);
        was += textureSampleLevel(waves_were, contact_sampler, rest * cas.x + vec2<f32>(CONTACT_HALF_TEXEL), i32(c), lod).xyz;
    }
    // Her wash goes with her, and the water through it.
    was.y += wakes_at(rest - under.went.xz, DRAWN_FOOT).x - wakes_at(rest, DRAWN_FOOT).x;
    let b = under.prev_view_proj * vec4<f32>(was, 1.0);
    return b.xy / b.w * vec2<f32>(0.5, -0.5) + 0.5 - uv;
}

// The waves from below: the sky through them within the window, the water mirrored beside it.
fn waves_under(i: Sea, eye: vec3<f32>, dir: vec3<f32>, s: f32, rest: vec2<f32>, pixel: f32) -> vec3<f32> {
    let at = eye + dir * s;
    let foot = pixel / max(abs(dir.y), 0.06);
    let wake = wakes_at(rest, foot);
    let near = 1.0 - smoothstep(RIPPLES_NEAR.x, RIPPLES_NEAR.y, foot);
    let waves = leaning(rest, max(2.0 * foot, mix(0.03, 0.01, near))) + vec3<f32>(wake.yz, 0.0);
    var fine = vec2<f32>(0.0);
    if (near > 0.0) { fine = fine_leans(rest, foot) * near; }
    let squeeze = max(1.0 - 0.5 * waves.z, 0.35);
    let n = leant(waves.xy + fine, squeeze);
    // What is drawn is seen by the waves, hardly by the ripples: by those her side was crumbs.
    let calm = leant(waves.xy + SEEN_RIPPLED * fine, squeeze);
    let cos_in = max(dot(dir, n), 0.0);
    // Over the ripples too fine to draw: by one lean alone the window's edge was cut out of paper.
    let soft = min(mix(WINDOW_SOFT, WINDOW_BROKEN, near) + 0.9 * foot, 0.2);
    let back = thrown_back_over(cos_in, soft);

    var through = vec3<f32>(0.0);
    if (back < 0.995) {
        let out = gets_out(dir, n);
        let sky_way = normalize(vec3<f32>(out.x, max(out.y, 0.03), out.z));
        through = sky_with_clouds_rough(sky_way, 0.05 + soft);
        let wide = 0.045 + 0.5 * min(foot, 0.15);
        let off = distance(out, g.sun_dir.xyz);
        through += i.sun * exp(-off * off / (2.0 * wide * wide)) / (6.2832 * wide * wide);
        through *= pre_exposure();
        let seen = seen_at(at + gets_out(dir, calm) * ABOVE);
        let uv = folded(seen.xy);
        let there = depth_at(uv);
        if (there > 0.0 && seen.z > 0.0) {
            let p = world_at(uv, there);
            let over = smoothstep(0.0, 0.3, p.y - at.y) * step(s, distance(p, eye)) * seen.z;
            through = mix(through, textureSampleLevel(scene, samp, uv, 0.0).rgb, over);
        }
    }

    let down = reflect(dir, n);
    let l = sun_in_water();
    let calm_down = reflect(dir, calm);
    let sunny = sun_sent(i.sun, l, down, 0.0, FARTHEST) * lit_along(i, at, calm_down, l);
    var below = (day_sent(i.day, down, 0.0, FARTHEST) + sunny) * pre_exposure();
    if (back > 0.05 && s < 14.0) {
        let on = mirrored(at, calm_down, eye);
        let deep = solid_round(on.xy, below);
        below = mix(below, deep.rgb, exp(-SEEN * on.z) * (on.w * deep.a));
    }
    let clear = mix(through, below, back);
    let white = max(wake.w, way_wash(rest + sea_contact.stream.xy, foot).foam);
    if (white < 0.02) { return clear; }
    let foam = foam_under(foam_rides(rest, g.camera_pos.w, 0.0), dir, cos_in, pixel, white);
    // Lit from over it: a film of bubbles glows, most of all toward the sun, and a heap is dark.
    let glow = i.sun * (l.y * (0.25 + FOAM_GLOWS * pow(max(dot(dir, l), 0.0), 6.0)) * mix(FOAM_STRAYS, 1.0, sun_by_her(at)));
    let lets = FOAM_LETS / (3.1416 * (1.0 + FOAM_STOPS * foam.thick * sqrt(foam.thick)));
    let hue = pow(FOAM_HUE, vec3<f32>(1.0 + 4.0 * foam.thick));
    var lit = (i.day + glow) * hue * (lets * foam.bubbles * (1.0 - FOAM_BELLY * foam.hangs * (1.0 - foam.front)));
    lit += i.day * FOAM_HUE * (FOAM_SIDES * foam.front * foam.bubbles);
    let sent = day_sent(i.day, vec3<f32>(0.0, -1.0, 0.0), 0.0, FARTHEST) * FOAM_SENDS;
    let hides = mix(FOAM_VEILS, 1.0, smoothstep(0.0, FOAM_WHOLE, foam.thick));
    return mix(clear, (lit + sent) * pre_exposure(), foam.covers * hides);
}

struct FoamUnder {
    covers: f32,
    thick: f32,
    bubbles: f32,
    // Of how far it may hang, how far under the face it is struck; how square its side is looked at.
    hangs: f32,
    front: f32,
};

// A place on the water, and a pixel's reach there along the look and across it.
struct Lying {
    at: vec2<f32>,
    on: vec2<f32>,
    aside: vec2<f32>,
};

fn lace_lying(s: Lying, turns: mat2x2<f32>, wide: f32) -> f32 {
    let m = turns * (1.0 / wide);
    return textureSampleGrad(under_lace, foam_sampler, m * s.at, m * s.on, m * s.aside).r;
}

fn froth_lying(s: Lying, turns: mat2x2<f32>, wide: f32) -> vec2<f32> {
    let m = turns * (1.0 / wide);
    return textureSampleGrad(under_froth, foam_sampler, m * s.at, m * s.on, m * s.aside).xy;
}

fn rafts_lying(s: Lying) -> f32 {
    let raft = lace_lying(s, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), FOAM_TILE);
    let fine = lace_lying(s, mat2x2<f32>(0.803, 0.596, -0.596, 0.803), FOAM_FINE_TILE);
    let grain = lace_lying(s, mat2x2<f32>(0.0, 1.0, 1.0, 0.0), FOAM_GRAIN_TILE);
    return 0.5 + 1.25 * (raft * 0.62 + fine * 0.30 + grain * 0.12 - 0.52);
}

// How far a heap hangs there, of `FOAM_HANGS`: round, as it is thick.
fn hangs_at(s: Lying, least: f32) -> f32 {
    let raft = lace_lying(s, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), FOAM_TILE);
    let fine = lace_lying(s, mat2x2<f32>(0.803, 0.596, -0.596, 0.803), FOAM_FINE_TILE);
    let bubbled = froth_lying(s, mat2x2<f32>(0.8, 0.6, -0.6, 0.8), FROTH_TILE * FROTH_SECOND).x - 0.5;
    let high = 0.5 + 1.25 * (raft * 0.62 + fine * 0.30 - 0.46) + HEAPS_BUBBLED * bubbled;
    let thick = clamp((high - least) * 1.5, 0.0, 1.0);
    return thick * (2.0 - thick);
}

// Its own picture from below, by the shape of a pixel that lies long: of noise alone it was a slab.
fn foam_under(water: vec2<f32>, dir: vec3<f32>, cos_in: f32, pixel: f32, white: f32) -> FoamUnder {
    let way = normalize(dir.xz + vec2<f32>(1e-5, 0.0));
    let on = way * (pixel / max(cos_in, 0.06));
    let aside = vec2<f32>(-way.y, way.x) * pixel;
    let least = 1.05 - 1.15 * white;
    var shape = Lying(water, on, aside);
    var out: FoamUnder;
    var tip = 1.0;
    // The look goes up through the heaps to the face: what it strikes first hides what is behind.
    let hung = 1.0 - smoothstep(FROTH_NEAR.x, FROTH_NEAR.y, pixel / sqrt(max(cos_in, 0.06)));
    if (hung > 0.0) {
        // Through level water: by the lean of each ripple it stalled, and its heaps were upright columns.
        let slants = dir.xz * (FOAM_HANGS * hung / max(dir.y, 0.25));
        // Its outline is where the look only brushes it: whole at once there, it was cut with a knife.
        var dips = -1.0;
        var missed = -1.0;
        for (var k = 0u; k <= HANG_LOOKS && dips < TIP_WIDE; k = k + 1u) {
            let under_face = 1.0 - f32(k) / f32(HANG_LOOKS);
            let struck = dips >= 0.0;
            let dip = hangs_at(Lying(water - slants * under_face, on, aside), least) - under_face;
            dips = max(dips, dip);
            if (dips < 0.0) { missed = dip; }
            if (!struck && dips >= 0.0) {
                // Halved twice, then along the line between the two: by steps its sides were terraces.
                var hit = under_face;
                var into = dip;
                var free = min(under_face + 1.0 / f32(HANG_LOOKS), 1.0);
                for (var j = 0u; j < 2u; j = j + 1u) {
                    let mid = 0.5 * (hit + free);
                    let by = hangs_at(Lying(water - slants * mid, on, aside), least) - mid;
                    if (by >= 0.0) { hit = mid; into = by; } else { free = mid; missed = by; }
                }
                hit = mix(hit, free, into / max(into - missed, 1e-4));
                out.hangs = hit * hung;
                let nearer = hangs_at(Lying(water - slants * (hit + 0.15), on, aside), least);
                out.front = smoothstep(-0.05, 0.45, hit - nearer) * hung;
                shape.at = water - slants * hit;
            }
        }
        tip = mix(1.0, saturate(dips / TIP_WIDE), smoothstep(0.0, 0.25, out.hangs));
    }
    var high = rafts_lying(shape);
    // Its bubbles go on down its side: one place of them read all the way, it was feathers.
    shape.at += way * (out.hangs * FOAM_HANGS);
    // Torn by its bubbles, as `froth_at` has it from above: by its rafts alone it was cloud.
    let one = froth_lying(shape, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), FROTH_TILE);
    let other = froth_lying(shape, mat2x2<f32>(0.8, 0.6, -0.6, 0.8), FROTH_TILE * FROTH_SECOND);
    let finer = froth_lying(shape, mat2x2<f32>(0.0, 1.0, 1.0, 0.0), FROTH_TILE * FROTH_THIRD) - vec2<f32>(0.5, 0.555);
    // By how long a pixel lies as well: seen along the face, edges this fine were crusts of pixels.
    let near = 1.0 - smoothstep(FROTH_NEAR.x, FROTH_NEAR.y, pixel / sqrt(max(cos_in, 0.06)));
    let close = 1.0 - smoothstep(FROTH_CLOSE.x, FROTH_CLOSE.y, pixel);
    let tears = near * FROTH_TEARS * (mix(one.x, other.x, FROTH_SHARES) - 0.5 + close * 0.16 * finer.x);
    // Less at its edge than within it: torn there as hard as from above, its web fell to crumbs.
    high += FOAM_HOLDS * tears;
    let edge = mix(0.12, FROTH_EDGE, near);
    // Its rim is single bubbles, fewer and fewer: one line all round, it was a coast on a map.
    let lone = smoothstep(0.35, 0.75, one.y * 0.6 + finer.y * close + other.y * 0.4);
    let rim = smoothstep(least - edge, least + RIM_WIDE, high);
    out.covers = mix(rim * lone, 1.0, smoothstep(0.35, 1.0, rim)) * step(1e-4, rim) * smoothstep(0.02, 0.12, white);
    out.covers *= smoothstep(0.2, 0.8, tip * 0.8 + lone * min(tip * 2.0, 0.4));
    let within = (1.0 - FOAM_HOLDS) * tears * smoothstep(0.0, 0.25, high - least);
    out.thick = max(high + within - least, 0.0);
    out.bubbles = clamp(1.0 + FOAM_BUBBLED * (one.y + 0.7 * other.y - 0.943 + close * finer.y), 0.15, 2.4);
    return out;
}

struct Seen {
    @location(0) color: vec4<f32>,
    // Was minus is, in UV; written over the scene's where its alpha is 1.
    @location(1) moved: vec4<f32>,
};

@fragment
fn fs(i: Sea) -> Seen {
    let t = under.scatter.w;
    let eye = under.eye.xyz;
    let clear = textureSampleLevel(scene, samp, i.uv, 0.0);
    let along = select(i.uv.x, i.uv.y, i.upright > 0u);
    let line = glass_line(along, t);
    let raised = over_plane(i.uv, i.face) - cut_off(i, along);
    let over = raised - line.x;
    if (over > 2.0 * line.y) { return Seen(clear, vec4<f32>(0.0)); }

    // Climbed over the cut, it shows what lies as far under it: over it the frame has the air.
    let zero = over_plane(vec2<f32>(0.0), i.face);
    let grown = vec2<f32>(over_plane(vec2<f32>(1.0, 0.0), i.face), over_plane(vec2<f32>(0.0, 1.0), i.face)) - zero;
    let sinks = 2.6 * max(raised, 0.0) + LINE_BENDS * smoothstep(-0.005, 0.0, raised);
    let bent = i.uv + swayed(i.uv, t) * SWAY - grown * (sinks / dot(grown, grown));
    let uv = clamp(bent, vec2<f32>(0.001), vec2<f32>(0.999));
    let dir = normalize(world_at(uv, 0.5) - eye);
    let z = depth_at(uv);
    var far = FARTHEST;
    if (z > 0.0) { far = min(distance(world_at(uv, z), eye), FARTHEST); }
    let sunk = max(i.face.x - eye.y, 0.0);
    let to_face = to_waves(uv, eye, dir, z, sunk);
    let path = min(far, to_face);
    let l = sun_in_water();
    let pixel = path * g.screen.w * 1.4;

    var light = vec3<f32>(0.0);
    var moved = vec4<f32>(0.0);
    if (to_face < far) {
        let at = eye + dir * to_face;
        let rest = rests(at.xz);
        light = waves_under(i, eye, dir, to_face, rest, pixel);
        // By the camera's alone, or the stream's too, TAA smeared and combed its foam.
        if (over < 0.0) { moved = vec4<f32>(face_moved(uv, at, rest), 0.0, 1.0); }
    } else if (z > 0.0 && far < FARTHEST) {
        light = textureLoad(scene, vec2<i32>(uv * vec2<f32>(textureDimensions(scene))), 0).rgb;
        let at = eye + dir * far;
        let deep = max(sea_height_at(at.xz, 0.5) - at.y, 0.0);
        let net = mix(1.0, gathered(at, l, deep, vec2<f32>(0.0)), smoothstep(0.0, 0.3, deep) * exp(-0.12 * deep));
        light *= exp(-DOWN * deep * 1.3) * mix(1.0, LIT_UNDER, smoothstep(0.0, 0.4, deep)) * net;
        light = bubbles_rub(i, light, at, dir, far);
    }
    var seen = light * exp(-SEEN * path);

    // The day in it, then the sun's shafts, which she stands in the way of.
    seen += day_sent(i.day, dir, sunk, path) * pre_exposure();
    // Looked at closer where more of it still reaches the eye.
    let whole = 1.0 - exp(-SHAFT_LOST * path);
    let first = dither(i.clip.xy + 5.588238 * f32(u32(t * 60.0) % 64u));
    var shafts = vec3<f32>(0.0);
    let each = whole / (SHAFT_LOST * f32(SHAFT_STEPS));
    // How far over the sea the rays it meets came in, a metre of the look.
    let crosses = dir.xz - l.xz * (dir.y / l.y);
    for (var k = 0u; k < SHAFT_STEPS; k = k + 1u) {
        let s = -log(1.0 - whole * (f32(k) + first) / f32(SHAFT_STEPS)) / SHAFT_LOST;
        let p = eye + dir * s;
        let deep = max(i.face.x - p.y, 0.0);
        let lit = gathered(p, l, deep, crosses * (each * exp(SHAFT_LOST * s))) * sun_by_her(p) * murk(p);
        shafts += lit * exp(-DOWN * (deep / l.y) - (SEEN - SHAFT_LOST) * s);
    }
    seen += i.sun * SENT * shafts * (each * sun_phase(dot(dir, l)) * pre_exposure());
    seen += snow(i, eye, dir, path, t) * pre_exposure();
    let roof = select(0.0, 1.0 - smoothstep(0.6, 1.0, to_face / CLOUD_FAR), to_face < far);
    let cloud = bubbles_seen(i, eye, dir, path, roof, first, t);
    let single = bubbles_risen(i, eye, dir, path, t);
    return Seen(sea_lined(clear, (seen * cloud.w + cloud.rgb) * single.w + single.rgb, over, line, i.round), moved);
}
