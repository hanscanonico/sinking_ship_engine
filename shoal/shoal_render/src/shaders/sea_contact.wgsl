// Where the sea meets her (ADR 0048, sea_contact.rs): the live sea's height anywhere, from the
// FFT cascades the sea itself is drawn from (ADR 0033); her hull's plan at the waterline
// (half-breadth, sheer and keel at stations along her); how she moves through the water; and
// where the sea has stood on her over the last minutes. Appended to pbr.wgsl (her plating wet
// over the live sea, drying where the sea has left her) and to ocean.wgsl (the foam round her).

struct SeaContact {
    // x the sea's mean level, y 1 while the sea is drawn, z its significant height (m),
    // w 1 while a hull is given.
    sea: vec4<f32>,
    // Per cascade: x 1 / its patch (m), y its texel (m).
    cascades: array<vec4<f32>, 3>,
    // The world to her ship space: x along her, y up, z across.
    to_hull: mat4x4<f32>,
    // x her aft end, y her fore end (ship x), z 1 / the span her motion is taken over (s),
    // w how many of `past` are given.
    ends: vec4<f32>,
    // At HULL_STATIONS stations evenly from aft to fore, four a vec4: her half-breadth at her
    // waterline, her sheer and her keel (ship y).
    breadth: array<vec4<f32>, 8>,
    sheer: array<vec4<f32>, 8>,
    keel: array<vec4<f32>, 8>,
    // A world point of hers now to where it was `1 / ends.z` seconds ago.
    moved: mat4x4<f32>,
    // Per age (youngest first): the world height a point of hers now stood at so long ago, as
    // a row (dot with the point, 1); and the ages, seconds, four a vec4.
    past_y: array<vec4<f32>, 8>,
    past_age: array<vec4<f32>, 2>,
};
@group(0) @binding(34) var<uniform> sea_contact: SeaContact;
// The sea's displacement cascades (ocean_sim.wgsl's, every mip): sideways x, height, sideways z.
@group(0) @binding(35) var contact_waves: texture_2d_array<f32>;
// Linear, repeating: the cascades tile.
@group(0) @binding(36) var contact_sampler: sampler;

const HULL_STATIONS: u32 = 32u;
const CONTACT_LAST_MIP: f32 = 8.0;
// A cascade's texel `i` holds the sea `i` texels from the origin (ocean.wgsl's cascade_uv).
const CONTACT_HALF_TEXEL: f32 = 0.001953125;

// Her plating is wet this far over the sea's face where it laps her (Unity's HullWetness
// REACH) ...
const WET_REACH: f32 = 0.6;
// ... and up to so much of the sea's significant height more where its waves run up her.
const WET_RUN_UP: f32 = 0.5;
// The top of the wet band wanders along her, so much of its height (streaks run down her).
const WET_RAGGED: f32 = 0.45;
// Plating the sea has left dries over so many seconds (Unity's DRY_SECONDS).
const WET_DRY_SECONDS: f32 = 150.0;

fn sea_drawn() -> bool {
    return sea_contact.sea.y > 0.5;
}

fn hull_given() -> bool {
    return sea_contact.sea.w > 0.5;
}

// The live sea's height at world `xz`, each cascade read at the mip whose texel is `foot`
// metres wide: the water there came from a step back along the waves' sideways shift.
fn sea_height_at(xz: vec2<f32>, foot: f32) -> f32 {
    var shift = vec2<f32>(0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let cas = sea_contact.cascades[c];
        let lod = clamp(log2(max(foot, 1e-6) / cas.y), 0.0, CONTACT_LAST_MIP);
        let d = textureSampleLevel(contact_waves, contact_sampler, xz * cas.x + vec2<f32>(CONTACT_HALF_TEXEL), i32(c), lod);
        shift += d.xz;
    }
    var h = 0.0;
    let back = xz - shift;
    for (var c = 0u; c < 3u; c = c + 1u) {
        let cas = sea_contact.cascades[c];
        let lod = clamp(log2(max(foot, 1e-6) / cas.y), 0.0, CONTACT_LAST_MIP);
        h += textureSampleLevel(contact_waves, contact_sampler, back * cas.x + vec2<f32>(CONTACT_HALF_TEXEL), i32(c), lod).y;
    }
    return sea_contact.sea.x + h;
}

// A world point in her ship space.
fn hull_local(p: vec3<f32>) -> vec3<f32> {
    return (sea_contact.to_hull * vec4<f32>(p, 1.0)).xyz;
}

// A direction of her ship space in the world (her frame's turn undone: its transpose).
fn hull_to_world_dir(d: vec3<f32>) -> vec3<f32> {
    return (vec4<f32>(d, 0.0) * sea_contact.to_hull).xyz;
}

// Her section at ship x: half-breadth at her waterline, sheer and keel, between the stations
// about it.
fn hull_section(x: f32) -> vec3<f32> {
    let ends = sea_contact.ends;
    let s = clamp((x - ends.x) / max(ends.y - ends.x, 1e-3), 0.0, 1.0) * f32(HULL_STATIONS - 1u);
    let i = min(u32(floor(s)), HULL_STATIONS - 2u);
    let j = i + 1u;
    let f = s - f32(i);
    let a = vec3<f32>(
        sea_contact.breadth[i / 4u][i % 4u],
        sea_contact.sheer[i / 4u][i % 4u],
        sea_contact.keel[i / 4u][i % 4u],
    );
    let b = vec3<f32>(
        sea_contact.breadth[j / 4u][j % 4u],
        sea_contact.sheer[j / 4u][j % 4u],
        sea_contact.keel[j / 4u][j % 4u],
    );
    return mix(a, b, f);
}

// How fast a point of hers (world) moves, m/s.
fn hull_velocity(p: vec3<f32>) -> vec3<f32> {
    let was = (sea_contact.moved * vec4<f32>(p, 1.0)).xyz;
    return (p - was) * sea_contact.ends.z;
}

// A fixed hash of an integer, 0…1.
fn contact_hash(n: i32) -> f32 {
    var h = bitcast<u32>(n) * 0x9e3779b9u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32((h ^ (h >> 16u)) >> 8u) * (1.0 / 16777216.0);
}

// Smooth value noise along a line, 0…1, a unit a cell.
fn contact_noise(x: f32) -> f32 {
    let c = i32(floor(x));
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(contact_hash(c), contact_hash(c + 1), u);
}

// How wet a point of her plating is (0…1): within `reach` (WET_REACH, as her draw item has it)
// and a share of the waves' height over the live sea here, its top edge ragged along her; and
// where the sea has stood on her over the last WET_DRY_SECONDS, drying since (her past, given
// by the client off her schedule). `live` reads the cascades (not in the depth prepass, which
// runs before they are summed: there the mean sea stands for them). `foot` is a pixel's reach.
fn sea_wetness(p: vec3<f32>, reach: f32, foot: f32, live: bool) -> f32 {
    let level = sea_contact.sea.x;
    let run_up = WET_RUN_UP * sea_contact.sea.z;
    var along = p.x + p.z;
    if (hull_given()) {
        along = hull_local(p).x;
    }
    // Streaks a metre or two and a third of a metre apart, each settling to its mean as a
    // pixel grows toward it (no shimmer far off).
    let coarse = mix(0.5, contact_noise(along * 0.6), 1.0 - smoothstep(0.3, 1.2, foot));
    let fine = mix(0.5, contact_noise(along * 2.3 + 13.0), 1.0 - smoothstep(0.08, 0.3, foot));
    let rag = coarse * 0.6 + fine * 0.4;
    let top = (reach + run_up) * (1.0 - WET_RAGGED + 2.0 * WET_RAGGED * rag);
    var surface = level;
    if (live && sea_drawn() && p.y < level + 2.0 * sea_contact.sea.z + top + 1.0) {
        surface = sea_height_at(p.xz, foot);
    }
    var wet = 1.0 - smoothstep(0.5 * top, top, p.y - surface);
    // Her past: the most recent moment the sea stood within reach of this point of hers,
    // between the two ages about it, and how far it has dried since.
    let count = u32(sea_contact.ends.w);
    var h_was = p.y - level - reach;
    if (h_was <= 0.0) {
        wet = 1.0;
    } else if (count > 0u) {
        var age_was = 0.0;
        for (var k = 0u; k < count; k = k + 1u) {
            let h = dot(sea_contact.past_y[k], vec4<f32>(p, 1.0)) - level - reach;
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
