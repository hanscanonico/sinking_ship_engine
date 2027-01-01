// Where the sea meets a hull (ADR 0048, sea_contact.rs): the live sea, wetness and foam.

struct SeaContact {
    // x mean level, y 1 while the sea is drawn, z significant height (m), w 1 while a hull given.
    sea: vec4<f32>,
    // How far its water has gone by (xy, m) and how fast it goes (zw, m/s), world x and z.
    stream: vec4<f32>,
    // x m aft of a stem another water has its foam, y of full way, z 1 in a film, w eye's height (m).
    told: vec4<f32>,
    // xy the way the wind blows, zw where the eye is, world x and z.
    wind: vec4<f32>,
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
    // Her half breadth there at HULL_HEIGHTS heights, evenly from her keel to her sheer.
    sides: array<array<vec4<f32>, 8>, 32>,
    // A world point of the hull now to where it was `1 / ends.z` seconds ago.
    moved: mat4x4<f32>,
    // Youngest first: the world height a hull point stood at then, as a row; the ages (s).
    past_y: array<vec4<f32>, 8>,
    past_age: array<vec4<f32>, 2>,
    // Her lights' share aft of each step along her, port side then starboard.
    lights: array<vec4<f32>, 256>,
    // The wakes': xy its low corner (m), z 1 / its side, w 0 with none to 1 its foam gathered.
    window: vec4<f32>,
};
@group(0) @binding(34) var<uniform> sea_contact: SeaContact;
// ocean_sim.wgsl's, every mip: sideways x, height, sideways z.
@group(0) @binding(35) var contact_waves: texture_2d_array<f32>;
// Repeating: the cascades tile.
@group(0) @binding(36) var contact_sampler: sampler;

const HULL_STATIONS: u32 = 32u;
const HULL_HEIGHTS: u32 = 32u;
const HULL_LIGHTS: u32 = 512u;
const CONTACT_LAST_MIP: f32 = 8.0;
// A cascade's texel `i` holds the sea `i` texels from the origin (ocean.wgsl's cascade_uv).
const CONTACT_HALF_TEXEL: f32 = 0.001953125;

fn sea_drawn() -> bool {
    return sea_contact.sea.y > 0.5;
}

fn hull_given() -> bool {
    return sea_contact.sea.w > 0.5;
}

// How far the waves move the water resting there, y up; mip by `foot` (m).
fn waves_move(rest: vec2<f32>, foot: f32) -> vec3<f32> {
    var d = vec3<f32>(0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let cas = sea_contact.cascades[c];
        let lod = clamp(log2(max(foot, 1e-6) / cas.y), 0.0, CONTACT_LAST_MIP);
        d += textureSampleLevel(contact_waves, contact_sampler, rest * cas.x + vec2<f32>(CONTACT_HALF_TEXEL), i32(c), lod).xyz;
    }
    return d;
}

// The water there came from a step back along the waves' sideways shift.
fn sea_height_at(at: vec2<f32>, foot: f32) -> f32 {
    let xz = at - sea_contact.stream.xy;
    return sea_contact.sea.x + waves_move(xz - waves_move(xz, foot).xz, foot).y;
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

// Her widest half breadth over the waterline, her sheer and her keel.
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

// How far off her `q` lies by her lines, beside her or over her sheer; none within her.
fn off_her(q: vec3<f32>) -> f32 {
    let ends = sea_contact.ends;
    let x = clamp(q.x, ends.x, ends.y);
    let along = (x - ends.x) / max(ends.y - ends.x, 1e-3) * f32(HULL_STATIONS - 1u);
    let i = min(u32(along), HULL_STATIONS - 2u);
    let j = i + 1u;
    let section = hull_section(x);
    let up = saturate((q.y - section.z) / max(section.y - section.z, 1e-3)) * f32(HULL_HEIGHTS - 1u);
    let low = min(u32(up), HULL_HEIGHTS - 2u);
    let under = mix(sea_contact.sides[low][i / 4u][i % 4u], sea_contact.sides[low][j / 4u][j % 4u], along - f32(i));
    let over = mix(sea_contact.sides[low + 1u][i / 4u][i % 4u], sea_contact.sides[low + 1u][j / 4u][j % 4u], along - f32(i));
    let beside = max(abs(q.z) - mix(under, over, up - f32(low)), 0.0);
    return length(vec3<f32>(q.x - x, beside, max(q.y - section.y, 0.0)));
}

// How far her wash has taken over from what a hull that lies still beats up.
fn under_way() -> f32 {
    return smoothstep(0.1, 0.35, sea_contact.told.y);
}

// How fast the water going by runs into her side there (m/s): her bow's flare, none amidships.
fn hull_meets(q: vec3<f32>) -> f32 {
    let going = sea_contact.stream.zw;
    if (dot(going, going) < 1e-4) { return 0.0; }
    return max(-dot(going, hull_out(q).xz), 0.0);
}

// The way her side faces there, level, in the world.
fn hull_out(q: vec3<f32>) -> vec3<f32> {
    let flare = (hull_section(q.x + 3.0).x - hull_section(q.x - 3.0).x) / 6.0;
    return hull_to_world_dir(normalize(vec3<f32>(-flare, 0.0, select(-1.0, 1.0, q.z >= 0.0))));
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
