// Where the sea meets a hull (ADR 0048, sea_contact.rs): the live sea, wetness and foam.

struct SeaContact {
    // x mean level, y 1 while the sea is drawn, z significant height (m), w 1 while a hull given.
    sea: vec4<f32>,
    // How far its water has gone by (xy, m) and how fast it goes (zw, m/s), world x and z.
    stream: vec4<f32>,
    // x metres aft of a hull's stem that another water has its foam, y of its full way (`wash`).
    told: vec4<f32>,
    // Per cascade: x 1 / its patch (m), y its texel (m).
    cascades: array<vec4<f32>, 3>,
    // To the hull's space: x along it, y up, z across.
    to_hull: mat4x4<f32>,
    // x aft end, y fore end, z 1 / the span its motion is taken over (s), w how many `past`.
    ends: vec4<f32>,
    // At HULL_STATIONS stations from aft to fore, four a vec4.
    breadth: array<vec4<f32>, 8>,
    sheer: array<vec4<f32>, 8>,
    keel: array<vec4<f32>, 8>,
    // A world point of the hull now to where it was `1 / ends.z` seconds ago.
    moved: mat4x4<f32>,
    // Youngest first: the world height a hull point stood at then, as a row; the ages (s).
    past_y: array<vec4<f32>, 8>,
    past_age: array<vec4<f32>, 2>,
    // Her lights' share aft of each step along her, port side then starboard.
    lights: array<vec4<f32>, 256>,
};
@group(0) @binding(34) var<uniform> sea_contact: SeaContact;
// ocean_sim.wgsl's, every mip: sideways x, height, sideways z.
@group(0) @binding(35) var contact_waves: texture_2d_array<f32>;
// Repeating: the cascades tile.
@group(0) @binding(36) var contact_sampler: sampler;

const HULL_STATIONS: u32 = 32u;
const HULL_LIGHTS: u32 = 512u;
const CONTACT_LAST_MIP: f32 = 8.0;
// A cascade's texel `i` holds the sea `i` texels from the origin (ocean.wgsl's cascade_uv).
const CONTACT_HALF_TEXEL: f32 = 0.001953125;

// Share of the significant height more wet where waves run up her (Unity's HullWetness REACH).
const WET_RUN_UP: f32 = 0.5;
// The wet band's top wanders along her by so much of its height: streaks run down her.
const WET_RAGGED: f32 = 0.45;
// Unity's DRY_SECONDS.
const WET_DRY_SECONDS: f32 = 150.0;

fn sea_drawn() -> bool {
    return sea_contact.sea.y > 0.5;
}

fn hull_given() -> bool {
    return sea_contact.sea.w > 0.5;
}

// Mip by `foot` (m); the water there came from a step back along the waves' sideways shift.
fn sea_height_at(at: vec2<f32>, foot: f32) -> f32 {
    let xz = at - sea_contact.stream.xy;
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

// Share of a side's lights aft of `x`, port (`z` under 0) or starboard.
fn hull_lights_to(x: f32, z: f32) -> f32 {
    let ends = sea_contact.ends;
    let s = clamp((x - ends.x) / max(ends.y - ends.x, 1e-3), 0.0, 1.0) * f32(HULL_LIGHTS - 1u);
    let i = min(u32(floor(s)), HULL_LIGHTS - 2u);
    let k = i + select(0u, HULL_LIGHTS, z >= 0.0);
    let l = k + 1u;
    return mix(sea_contact.lights[k / 4u][k % 4u], sea_contact.lights[l / 4u][l % 4u], s - f32(i));
}

fn hull_local(p: vec3<f32>) -> vec3<f32> {
    return (sea_contact.to_hull * vec4<f32>(p, 1.0)).xyz;
}

// Its frame's turn undone: the transpose.
fn hull_to_world_dir(d: vec3<f32>) -> vec3<f32> {
    return (vec4<f32>(d, 0.0) * sea_contact.to_hull).xyz;
}

// Half-breadth at the waterline, sheer and keel.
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

// How far her wash has taken over from what a hull that lies still beats up.
fn under_way() -> f32 {
    return smoothstep(0.1, 0.35, sea_contact.told.y);
}

// How fast the water going by runs into her side there (m/s): her bow's flare, none amidships.
fn hull_meets(q: vec3<f32>) -> f32 {
    let going = sea_contact.stream.zw;
    if (dot(going, going) < 1e-4) { return 0.0; }
    let flare = (hull_section(q.x + 3.0).x - hull_section(q.x - 3.0).x) / 6.0;
    let out = normalize(vec3<f32>(-flare, 0.0, select(-1.0, 1.0, q.z >= 0.0)));
    return max(-dot(going, hull_to_world_dir(out).xz), 0.0);
}

// m/s.
fn hull_velocity(p: vec3<f32>) -> vec3<f32> {
    let was = (sea_contact.moved * vec4<f32>(p, 1.0)).xyz;
    return (p - was) * sea_contact.ends.z;
}

fn contact_hash(n: i32) -> f32 {
    var h = bitcast<u32>(n) * 0x9e3779b9u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32((h ^ (h >> 16u)) >> 8u) * (1.0 / 16777216.0);
}

fn contact_noise(x: f32) -> f32 {
    let c = i32(floor(x));
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(contact_hash(c), contact_hash(c + 1), u);
}

fn contact_noise2(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let row = c.y * 7919;
    let near = mix(contact_hash(c.x + row), contact_hash(c.x + 1 + row), u.x);
    let far = mix(contact_hash(c.x + row + 7919), contact_hash(c.x + 1 + row + 7919), u.x);
    return mix(near, far, u.y);
}

// `live` off in the depth prepass, which runs before the cascades: the mean sea there.
fn sea_wetness(p: vec3<f32>, reach: f32, foot: f32, live: bool) -> f32 {
    let level = sea_contact.sea.x;
    let run_up = WET_RUN_UP * sea_contact.sea.z;
    var along = p.x + p.z;
    if (hull_given()) {
        along = hull_local(p).x;
    }
    // Each streak settles to its mean as a pixel grows toward it: no shimmer far off.
    let coarse = mix(0.5, contact_noise(along * 0.6), 1.0 - smoothstep(0.3, 1.2, foot));
    let fine = mix(0.5, contact_noise(along * 2.3 + 13.0), 1.0 - smoothstep(0.08, 0.3, foot));
    let rag = coarse * 0.6 + fine * 0.4;
    let top = (reach + run_up) * (1.0 - WET_RAGGED + 2.0 * WET_RAGGED * rag);
    var surface = level;
    if (live && sea_drawn() && p.y < level + 2.0 * sea_contact.sea.z + top + 1.0) {
        surface = sea_height_at(p.xz, foot);
    }
    var wet = 1.0 - smoothstep(0.5 * top, top, p.y - surface);
    // The last moment the sea stood within reach of this point, and how far it has dried since.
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
