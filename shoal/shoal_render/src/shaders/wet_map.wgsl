// What indoor water has wet (ADR 0159, wet_map.rs): floors and walls near the eye.

#import common

const WET_LAYERS: u32 = 4u;
const WATER_RINGS: u32 = 48u;
const WATER_BODIES: u32 = 8u;
const WET_SIZE: vec2<f32> = vec2<f32>(224.0, 128.0);

struct WetMap {
    to_local: mat4x4<f32>,
    // x how many layers, y 1 / a texel (m), z the height byte's start under the floor, w its range.
    scale: vec4<f32>,
    // xy the low corner (x, z), z the floor, w the top.
    layers: array<vec4<f32>, WET_LAYERS>,
    // Two a ring: xyz where, w seconds since; then x how hard, 0 past the last.
    rings: array<vec4<f32>, WATER_RINGS>,
    // xyz the feet of others in the water, w 0 past the last.
    bodies: array<vec4<f32>, WATER_BODIES>,
};
@group(0) @binding(16) var wet_texels: texture_2d_array<f32>;
@group(0) @binding(29) var<uniform> wet_map: WetMap;

// Metres off a wall its wetness is read at: its own room's, never the next one's.
const WET_OFF_WALL: f32 = 0.16;
// Metres a wall's tide line wanders by, and its runs' breadth.
const WET_LINE_RAGGED: f32 = 0.07;
// Metres over the mark that the water laps and splashes.
const WET_LAPPED: f32 = 0.06;
const WET_RUNS: f32 = 0.06;
// Metres over that line drops are flung, and under it a wall is soaked through.
const WET_FLUNG: f32 = 0.22;
const WET_SOAKS: f32 = 0.35;
const WET_FADES: f32 = 0.2;
// How wet a floor is before water stands on it.
const WET_STANDS: f32 = 0.55;
// Metres a floor is read aside by, so its edge does not show the map's columns.
const WET_STRAYS: f32 = 0.34;

// A ring's way out (m/s), metres between its crests, the breadth of its train, its steepest slope.
const RING_FAST: f32 = 0.62;
const RING_CRESTS: f32 = 0.15;
const RING_TRAIN: f32 = 0.16;
const RING_STEEP: f32 = 0.5;
const RING_DIES: f32 = 1.3;

// The slope that whatever touched the water gives it here, x and z; `foot` metres a pixel.
fn water_rings(world: vec3<f32>, foot: f32) -> vec2<f32> {
    var slope = vec2<f32>(0.0);
    let seen = 1.0 - smoothstep(0.25 * RING_CRESTS, 0.7 * RING_CRESTS, foot);
    if (seen <= 0.0) { return slope; }
    for (var k = 0u; k < WATER_RINGS; k = k + 2u) {
        let hard = wet_map.rings[k + 1u].x;
        if (hard <= 0.0) { break; }
        let ring = wet_map.rings[k];
        let off = world - ring.xyz;
        let far = length(off.xz);
        let train = RING_TRAIN * (1.0 + 0.8 * ring.w);
        let from_crest = far - RING_FAST * ring.w;
        if (abs(from_crest) > 2.5 * train || abs(off.y) > 0.5) { continue; }
        let reach = from_crest / train;
        let wave = cos(from_crest * 6.2831853 / RING_CRESTS) * exp(-reach * reach);
        let left = hard * exp(-RING_DIES * ring.w) / sqrt(1.0 + 2.5 * far);
        slope += off.xz / max(far, 1e-3) * (wave * left * smoothstep(0.0, 0.08, far));
    }
    return slope * (RING_STEEP * seen);
}

// Metres of foam a hard touch beats up round itself, how hard it must be, how soon it is gone.
const CHURN_WIDE: f32 = 0.4;
const CHURN_FROM: f32 = 0.28;
const CHURN_DIES: f32 = 0.65;

// Foam beaten up by a landing or a stroke, 0 to 1; a drip or a body that only stands beats none.
fn water_churn(world: vec3<f32>) -> f32 {
    var churn = 0.0;
    for (var k = 0u; k < WATER_RINGS; k = k + 2u) {
        let hard = wet_map.rings[k + 1u].x;
        if (hard <= 0.0) { break; }
        let ring = wet_map.rings[k];
        let off = world - ring.xyz;
        if (hard < CHURN_FROM || abs(off.y) > 0.5) { continue; }
        let wide = CHURN_WIDE * (0.8 + 0.7 * hard) * (0.8 + 0.35 * ring.w);
        let beaten = saturate(0.3 + 2.2 * (hard - CHURN_FROM)) * exp(-CHURN_DIES * ring.w);
        churn = max(churn, beaten * (1.0 - smoothstep(0.25 * wide, wide, length(off.xz))));
    }
    return churn;
}

// Metres round a body it lies within, swimming too, and over its feet from which it is no floor.
const BODY_WIDE: vec2<f32> = vec2<f32>(0.8, 1.2);
const BODY_OFF_FLOOR: vec2<f32> = vec2<f32>(0.05, 0.25);
const BODY_HIGH: f32 = 2.1;

// Whether a body about `world` is one of those in the water; the seat looked out of never is.
fn water_body_near(world: vec3<f32>, reach: f32) -> bool {
    for (var k = 0u; k < WATER_BODIES; k = k + 1u) {
        let feet = wet_map.bodies[k];
        if (feet.w <= 0.0) { break; }
        if (distance(world.xz, feet.xz) < reach) { return true; }
    }
    return false;
}

// Whether what stands at `world` is somebody in the water, 0 to 1.
fn water_body(world: vec3<f32>) -> f32 {
    var there = 0.0;
    for (var k = 0u; k < WATER_BODIES; k = k + 1u) {
        let feet = wet_map.bodies[k];
        if (feet.w <= 0.0) { break; }
        let off = world - feet.xyz;
        if (off.y > BODY_HIGH) { continue; }
        there = max(there, (1.0 - smoothstep(BODY_WIDE.x, BODY_WIDE.y, length(off.xz))) * smoothstep(BODY_OFF_FLOOR.x, BODY_OFF_FLOOR.y, off.y));
    }
    return there;
}

// Texels a floor is read round by: a column is wet or dry, and an edge aslant of them is all steps.
const WET_ROUND: f32 = 0.8;

fn wet_held(uv: vec2<f32>, layer: u32, level: bool, clamped: sampler) -> vec2<f32> {
    if (!level) { return textureSampleLevel(wet_texels, clamped, uv, i32(layer), 0.0).xy; }
    let o = WET_ROUND / WET_SIZE;
    var held = textureSampleLevel(wet_texels, clamped, uv + o * vec2<f32>(0.92, 0.38), i32(layer), 0.0).xy;
    held += textureSampleLevel(wet_texels, clamped, uv + o * vec2<f32>(-0.38, 0.92), i32(layer), 0.0).xy;
    held += textureSampleLevel(wet_texels, clamped, uv + o * vec2<f32>(-0.92, -0.38), i32(layer), 0.0).xy;
    held += textureSampleLevel(wet_texels, clamped, uv + o * vec2<f32>(0.38, -0.92), i32(layer), 0.0).xy;
    return held * 0.25;
}

struct Soaked {
    // 1 soaked through, 0 dry.
    wet: f32,
    // 1 where a film of water stands on it and levels it.
    film: f32,
    // How far its colour goes toward its square.
    dark: f32,
    // 1 where water stands deep over it: it has no face to the air to mirror by.
    drowned: f32,
    // How the water running down a wall leans its face along it, a slope.
    sheds: f32,
};

// Threads of clear water down a wall: m/s they run at, their breadth and length (m), their relief.
const SHEDS_RUN: f32 = 0.45;
const SHEDS_WIDE: f32 = 0.03;
const SHEDS_LONG: f32 = 0.34;
const SHEDS_HIGH: f32 = 0.005;

fn shed_at(along: f32, down: f32) -> f32 {
    let bent = along + 0.02 * cloud_noise(vec2<f32>(along * 5.0, down * 3.0));
    let thread = smoothstep(0.5, 0.85, cloud_noise(vec2<f32>(bent / SHEDS_WIDE, down / SHEDS_LONG)));
    return SHEDS_HIGH * thread;
}

// How damp it is where water stands now; metres under a mark that slaps leave 0.42 over the water.
const DROWNED_NOW: vec2<f32> = vec2<f32>(0.975, 0.994);
const DROWNED_UNDER: vec2<f32> = vec2<f32>(0.42, 0.57);

// `geo` its face's normal in the world, `foot` metres a pixel.
fn soaked_at(world: vec3<f32>, geo: vec3<f32>, foot: f32, clamped: sampler) -> Soaked {
    var out = Soaked(0.0, 0.0, 0.0, 0.0, 0.0);
    let count = u32(wet_map.scale.x);
    if (count == 0u) { return out; }
    let p = (wet_map.to_local * vec4<f32>(world, 1.0)).xyz;
    let n = (wet_map.to_local * vec4<f32>(geo, 0.0)).xyz;
    // Slow enough that its slope stays under 1: a steeper one folds the edge into teeth.
    let strays = vec2<f32>(cloud_noise(p.xz * 1.3), cloud_noise(p.zx * 1.1 + 19.3)) + 0.12 * vec2<f32>(cloud_noise(p.xz * 5.0 + 3.1), cloud_noise(p.zx * 4.3));
    let aside = (strays - 0.56) * (WET_STRAYS * smoothstep(0.75, 0.95, n.y));
    for (var k = 0u; k < count; k = k + 1u) {
        let layer = wet_map.layers[k];
        if (p.y < layer.z - wet_map.scale.z || p.y >= layer.w) { continue; }
        let uv = (p.xz + n.xz * WET_OFF_WALL + aside - layer.xy) * wet_map.scale.y / WET_SIZE;
        if (any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) { continue; }
        let held = wet_held(uv, k, n.y > 0.9, clamped);
        if (held.y <= 0.004) { continue; }
        let mark = layer.z - wet_map.scale.z + held.x * wet_map.scale.w;
        let along = p.x * (1.0 - abs(n.x)) + p.z * (1.0 - abs(n.z));
        let calm = clamp(foot / WET_RUNS, 0.0, 1.0);
        let coarse = cloud_noise(vec2<f32>(along * 2.1, p.y * 0.7));
        let runs = mix(cloud_noise(vec2<f32>(along / WET_RUNS, p.y * 1.3)), 0.5, calm);
        // Long laps, a few splashed peaks, and runs only in places: one size of bump is a frill.
        let laps = cloud_noise(vec2<f32>(along * 0.55 + 11.3, 2.7));
        let peak = smoothstep(0.55, 0.95, cloud_noise(vec2<f32>(along * 3.7 + 5.1, 8.3)));
        let some = 0.3 + 0.9 * smoothstep(0.35, 0.75, cloud_noise(vec2<f32>(along * 1.3 + 31.9, 4.4)));
        let line = mark + WET_LAPPED + WET_LINE_RAGGED * (1.5 * laps + 0.5 * coarse + 1.2 * peak * coarse + 0.8 * some * (runs - 0.5) - 1.15);
        let soft = mix(0.5, 1.6, laps);
        let level = smoothstep(0.75, 0.95, n.y);
        // Spots flung over the line, thickest just over it.
        let flung = (1.0 - level) * (1.0 - calm) * (1.0 - smoothstep(0.0, WET_FLUNG, p.y - line)) * smoothstep(0.3, 0.7, cloud_noise(vec2<f32>(along * 1.9 + 3.3, 6.1)));
        let spots = 0.5 * smoothstep(0.7 - 0.12 * flung, 0.95 - 0.12 * flung, cloud_noise(vec2<f32>(along, 0.6 * p.y) * 190.0)) * flung;
        // A wall's top is only splashed: with a sharp edge there it is a shadow.
        let fades = mix(WET_FADES, 0.06, level);
        let under = max(1.0 - smoothstep(line - fades * soft, line + 0.03 * soft, p.y), 0.8 * spots);
        if (under <= 0.0) { continue; }
        // A floor dries in patches, a wall evenly but for its runs.
        let patches = 0.65 * cloud_noise(p.xz * 1.3) + 0.35 * mix(cloud_noise(p.xz * 6.1 + 7.7), 0.5, calm);
        // Drained to streaks at its top, and soaked through by the water: one tint is a shadow.
        let streak = mix(cloud_noise(vec2<f32>(along / 0.034 + 17.0, p.y * 1.7)), 0.5, clamp(foot / 0.034, 0.0, 1.0));
        let soaks = smoothstep(0.0, WET_SOAKS, line - p.y);
        let wall = saturate(held.y * 1.6) * mix(0.35 + 0.75 * mix(runs, streak, 0.5), 1.0, soaks);
        let floor_ = smoothstep(patches - 0.35, patches + 0.4, held.y * 1.25);
        out.wet = max(out.wet, under * mix(wall, floor_, level));
        let stands = smoothstep(WET_STANDS, WET_STANDS + 0.2, held.y * 0.75 + 0.5 * (1.0 - patches) - 0.12);
        out.film = max(out.film, under * level * stands);
        let deep = smoothstep(DROWNED_UNDER.x, DROWNED_UNDER.y, mark - p.y);
        let now = smoothstep(DROWNED_NOW.x, DROWNED_NOW.y, held.y);
        out.drowned = max(out.drowned, now * deep);
        // Down flat walls only: over a rail's round each thread is a bright dash.
        let shed = now * under * (1.0 - smoothstep(0.04, 0.2, abs(n.y))) * (1.0 - clamp(foot / (0.4 * SHEDS_WIDE), 0.0, 1.0));
        if (shed > 0.0) {
            // A door stands open at any angle: measured along her, its threads are a comb.
            let by_it = dot(p.xz, vec2<f32>(-n.z, n.x)) / max(length(n.xz), 1e-3);
            let down = p.y + g.clock.x * SHEDS_RUN;
            out.sheds = shed * (shed_at(by_it + 0.003, down) - shed_at(by_it - 0.003, down)) / 0.006;
        }
    }
    return out;
}
