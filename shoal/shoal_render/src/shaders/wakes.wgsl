// The sea disturbed near the eye (ADR 0167): deep-water waves, foam and drift on a moving window.

#import sea_contact

const WAKE_SIZE: i32 = 640;
const WAKE_TEXEL: f32 = 0.1;
const WAKE_STIRS: u32 = 48u;
// Tessendorf's iWave (2004): the vertical derivative as a sum over this many texels each way.
const REACH: i32 = 6;
const GROUP: i32 = 16;
const TILE: i32 = 28;
const TILE_ALL: u32 = 784u;
const GRAVITY: f32 = 9.81;
// Per second: how fast the open sea swallows a ripple, and the window's rim its waves.
const CALMS: f32 = 0.22;
const RIM_CALMS: f32 = 9.0;
const RIM: f32 = 36.0;
// A ripple a few texels long is smoothed out rather than rung.
const SMOOTHS: f32 = 0.06;
const HIGHEST: f32 = 0.55;
// White water heaped between these heights (m) is half air: it falls in on itself, this a second.
const HEAP_LOW: f32 = 0.06;
const HEAP_HIGH: f32 = 0.25;
const HEAP_FALLS: f32 = 22.0;
// So does a peak, by how far (m) it stands over the water round it, and whitens (a second).
const PEAK_STANDS: f32 = 0.07;
const PEAK_FALLS: f32 = 0.17;
const PEAK_FOAM: f32 = 5.0;

// Share of the sea's own chop her side throws back, and how deep in her it is driven (m).
const THROWN_BACK: f32 = 0.75;
const WALL: f32 = 1.2;
// Foam at her side: made where the water runs up and down her faster than this (m/s).
const SLAPS: f32 = 0.22;
const SLAP_FOAM: f32 = 1.6;
const PUSH_FOAM: f32 = 2.2;
const PUSH_FULL: f32 = 0.06;
const BOW_HEAPS: f32 = 2.6;
// Metres off her side its farthest tongues are made.
const SIDE_REACH: f32 = 8.5;
// Seconds white water lasts, and the lace it leaves.
const FOAM_WHITE: f32 = 2.6;
const FOAM_LACE: f32 = 11.0;
// Share of a body's own way that heaps the water before it.
const PUSHES: f32 = 1.1;
// A wave steeper than this breaks.
const BREAKS: f32 = 0.42;
// And falls in by this share a step, whole at twice as steep; past 0.5 it would ring.
const BREAKS_FALLS: f32 = 0.25;
// Foam from each metre it falls.
const FALLS_FOAM: f32 = 3.0;
const FLOW_LASTS: f32 = 2.2;

struct Stir {
    // x, z (m), radius (m), how fast it drives the face down (m/s).
    at: vec4<f32>,
    // Its way over the sea (m/s), then the foam it makes (a second).
    going: vec4<f32>,
};
struct Wakes {
    // The window's low corner in texels, then how far it went since the last step.
    window: vec4<i32>,
    // x seconds a step, y the share of the last step shown, z how many stirs, w 0 from rest.
    step: vec4<f32>,
    // xy how the foam drifts (m/s).
    drift: vec4<f32>,
    stirs: array<Stir, WAKE_STIRS>,
    // By the larger and the smaller offset: a (a + 1) / 2 + b.
    kernel: array<vec4<f32>, 7>,
};
@group(0) @binding(0) var<uniform> wakes: Wakes;
// Height, the height a step ago, the water's drift x and z.
@group(0) @binding(1) var<storage, read> was: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> next: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> foam_was: array<f32>;
@group(0) @binding(4) var<storage, read_write> foam_next: array<f32>;
// Height, its slopes, foam.
@group(0) @binding(5) var face_out: texture_storage_2d<rgba16float, write>;

fn held(p: vec2<i32>) -> bool {
    return all(p >= vec2<i32>(0)) && all(p < vec2<i32>(WAKE_SIZE)) && wakes.step.w > 0.5;
}

fn was_at(p: vec2<i32>) -> vec4<f32> {
    if (!held(p)) { return vec4<f32>(0.0); }
    return was[p.y * WAKE_SIZE + p.x];
}

fn foam_at(p: vec2<i32>) -> f32 {
    if (!held(p)) { return 0.0; }
    return foam_was[p.y * WAKE_SIZE + p.x];
}

// Where the water resting at `rest` stands now, and its height without the long swell's.
fn riding(rest: vec2<f32>) -> vec3<f32> {
    var out = vec3<f32>(rest, 0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let uv = rest * sea_contact.cascades[c].x + vec2<f32>(CONTACT_HALF_TEXEL);
        let d = textureSampleLevel(contact_waves, contact_sampler, uv, i32(c), select(0.0, 1.0, c == 2u));
        out += vec3<f32>(d.x, d.z, d.y * select(0.45, 1.0, c > 0u));
    }
    return out;
}

// How far out from her lines (under 0 within), and the way out of her, over the sea.
fn off_hull(p: vec2<f32>) -> vec3<f32> {
    let level = sea_contact.sea.x;
    let q = hull_local(vec3<f32>(p.x, level, p.y));
    let ends = sea_contact.ends;
    let section = hull_section(q.x);
    // Closed over her deck, or under her keel, she stands in no water's way.
    if (q.y > section.y || q.y < section.z) { return vec3<f32>(1e3, 0.0, 0.0); }
    let dx = max(ends.x - q.x, q.x - ends.y);
    let dz = abs(q.z) - section.x;
    let e = max(vec2<f32>(dx, dz), vec2<f32>(0.0));
    let d = length(e) + min(max(dx, dz), 0.0);
    let way = vec2<f32>(select(-1.0, 1.0, q.x * 2.0 > ends.x + ends.y), select(-1.0, 1.0, q.z >= 0.0));
    var out = vec3<f32>(0.0, 0.0, way.y);
    if (dx > dz) { out = vec3<f32>(way.x, 0.0, 0.0); }
    let w = hull_to_world_dir(out).xz;
    return vec3<f32>(d, w / max(length(w), 1e-4));
}

// What comes over from water `up` metres higher, `far` texels off: as much as that one loses.
fn spills(up: f32, far: f32) -> f32 {
    return up * smoothstep(BREAKS, 2.0 * BREAKS, abs(up) / (far * WAKE_TEXEL));
}

var<workgroup> tile: array<vec2<f32>, TILE_ALL>;

@compute @workgroup_size(16, 16, 1)
fn advance(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let shift = wakes.window.zw;
    let corner = vec2<i32>(group.xy) * GROUP - REACH + shift;
    for (var k = 0u; k < 4u; k = k + 1u) {
        let t = index + k * 256u;
        if (t < TILE_ALL) {
            tile[t] = was_at(corner + vec2<i32>(i32(t) % TILE, i32(t) / TILE)).xy;
        }
    }
    workgroupBarrier();

    let p = vec2<i32>(id.xy);
    let source = p + shift;
    let dt = wakes.step.x;
    let old = was_at(source);
    let mid = vec2<i32>(local.xy) + REACH;
    let c = mid.y * TILE + mid.x;
    var rise = 0.0;
    // Those of one weight added before it is taken: a third of what each on its own costs.
    for (var a = 0; a <= REACH; a = a + 1) {
        for (var b = 0; b <= a; b = b + 1) {
            var alike = tile[c + a * TILE + b].x;
            if (a > 0) {
                alike += tile[c - a * TILE - b].x + tile[c + b * TILE - a].x + tile[c - b * TILE + a].x;
            }
            if (b > 0 && b < a) {
                alike += tile[c + a * TILE - b].x + tile[c - a * TILE + b].x + tile[c + b * TILE + a].x + tile[c - b * TILE - a].x;
            }
            let at = a * (a + 1) / 2 + b;
            rise += wakes.kernel[at / 4][at % 4] * alike;
        }
    }
    let here = tile[c];
    let east = tile[mid.y * TILE + mid.x + 1];
    let west = tile[mid.y * TILE + mid.x - 1];
    let south = tile[(mid.y + 1) * TILE + mid.x];
    let north = tile[(mid.y - 1) * TILE + mid.x];
    let round = 0.25 * (east + west + south + north);
    let speed = here.x - here.y;
    let smoothed = speed + SMOOTHS * ((round.x - round.y) - speed);

    let edge = f32(min(min(p.x, p.y), min(WAKE_SIZE - 1 - p.x, WAKE_SIZE - 1 - p.y)));
    let heaped = smoothstep(HEAP_LOW, HEAP_HIGH, here.x) * smoothstep(0.2, 0.7, foam_at(source));
    // Over the mean of the water half a metre round it, by which a cone is told from a swell.
    let about = 0.125 * (tile[c + 5].x + tile[c - 5].x + tile[c + 5 * TILE].x + tile[c - 5 * TILE].x
        + tile[c + 4 * TILE + 4].x + tile[c + 4 * TILE - 4].x + tile[c - 4 * TILE + 4].x + tile[c - 4 * TILE - 4].x);
    let peaks = smoothstep(PEAK_STANDS, PEAK_FALLS, here.x - about) * step(sea_contact.told.z, 0.5);
    let calms = CALMS + RIM_CALMS * (1.0 - smoothstep(0.0, RIM, edge)) + HEAP_FALLS * max(heaped, peaks);
    var h = here.x + smoothed * exp(-calms * dt) - GRAVITY / WAKE_TEXEL * dt * dt * rise;
    h *= exp(-0.5 * calms * dt);

    let rest = (vec2<f32>(wakes.window.xy + p) + 0.5) * WAKE_TEXEL;
    let stood = riding(rest);
    var flow = old.zw * exp(-dt / FLOW_LASTS);
    var made = PEAK_FOAM * peaks;
    for (var k = 0u; k < u32(wakes.step.z); k = k + 1u) {
        let stir = wakes.stirs[k];
        let d = (stood.xy - stir.at.xy) / stir.at.z;
        let r2 = dot(d, d);
        if (r2 > 6.0) { continue; }
        let near = exp(-1.5 * r2);
        // Heaped before it and drawn down behind; a plunge's crater thrown up round it.
        h += dt * (dot(stir.going.xy, d) * PUSHES * near - stir.at.w * (1.0 - 1.5 * r2) * near);
        let away = d * (stir.at.w * 0.8);
        flow += (stir.going.xy * 0.7 + away - flow) * near * min(dt * 6.0, 1.0);
        // Ragged, so a body's foam is never a disc.
        let rag = 0.2 + 0.95 * contact_noise2(stood.xy * 3.3 + f32(k) * 7.0);
        made += stir.going.z * near * rag;
    }

    if (hull_given()) {
        let there = stood.xy + sea_contact.stream.xy;
        let hull = off_hull(there);
        let filmed = sea_contact.told.z > 0.5;
        if (hull.x < select(SIDE_REACH, 4.0, filmed)) {
            // Her side throws the sea's chop back: it stands twice as high against her.
            let within = smoothstep(0.0, -0.3, hull.x) * smoothstep(-2.0 * WALL, -WALL, hull.x);
            h = mix(h, stood.z * THROWN_BACK, within);
            h *= mix(1.0, 0.8, smoothstep(-WALL, -3.0 * WALL, hull.x));
            let at_her = vec3<f32>(there.x, sea_contact.sea.x, there.y);
            let v = hull_velocity(at_her);
            let meets = hull_meets(hull_local(at_her));
            let push = max(-v.y, 0.0) + 0.5 * max(v.y, 0.0) + max(dot(v.xz, hull.yz), 0.0) + meets;
            let churn = 1.0 - exp(-push / PUSH_FULL);
            let close = exp(-max(hull.x, 0.0) * 1.4) * step(-0.6, hull.x);
            let slap = max(abs(h - here.x) / dt - SLAPS, 0.0);
            let ragged = contact_noise2(stood.xy * 1.9);
            made += close * slap * SLAP_FOAM * (0.3 + 1.4 * ragged);
            // To a wandering line: cut at one distance with a sixth of it left, it ended ruled.
            let wanders = 0.65 * contact_noise2(stood.xy * 0.13 + 40.0) + 0.35 * contact_noise2(stood.xy * 0.41 + 11.0);
            let runs = mix(2.4, SIDE_REACH, smoothstep(0.28, 0.72, wanders));
            let ends = select(1.0 - smoothstep(0.65 * runs, runs, hull.x), 1.0, filmed);
            let wide = exp(-max(hull.x, 0.0) * mix(1.2, select(0.36, 0.45, filmed), churn)) * step(-0.6, hull.x) * ends;
            made += wide * churn * PUSH_FOAM * (0.4 + 1.2 * ragged);
            h += dt * push * close * (ragged - 0.5) * 3.0;
            // Under way, her bow heaps the sea up along her.
            h += dt * meets * close * BOW_HEAPS;
            flow += (hull.yz * (0.15 + 1.6 * churn) - flow) * wide * min(dt * 2.0, 1.0);
        }
    }
    h = clamp(h, -HIGHEST, HIGHEST);

    let lean = vec2<f32>(east.x - west.x, south.x - north.x) / (2.0 * WAKE_TEXEL);
    made += max(length(lean) - BREAKS, 0.0) * 3.0;
    // By each way down in turn: by the slope across it a peak is flat, and stood as a cone.
    var falls = 0.0;
    if (sea_contact.told.z < 0.5) {
        let near = spills(east.x - here.x, 1.0) + spills(west.x - here.x, 1.0) + spills(south.x - here.x, 1.0) + spills(north.x - here.x, 1.0);
        let wide = spills(tile[c + 5].x - here.x, 5.0) + spills(tile[c - 5].x - here.x, 5.0)
            + spills(tile[c + 5 * TILE].x - here.x, 5.0) + spills(tile[c - 5 * TILE].x - here.x, 5.0)
            + spills(tile[c + 4 * TILE + 4].x - here.x, 5.66) + spills(tile[c + 4 * TILE - 4].x - here.x, 5.66)
            + spills(tile[c - 4 * TILE + 4].x - here.x, 5.66) + spills(tile[c - 4 * TILE - 4].x - here.x, 5.66);
        falls = BREAKS_FALLS * (0.25 * near + 0.125 * wide);
        made += FALLS_FOAM * abs(falls) / dt;
    }

    // Foam carried on the drift, its white dying into lace that lasts.
    let back = vec2<f32>(source) - (flow + wakes.drift.xy) * dt / WAKE_TEXEL;
    let low = floor(back);
    let f = back - low;
    let i = vec2<i32>(low);
    let carried = mix(
        mix(foam_at(i), foam_at(i + vec2<i32>(1, 0)), f.x),
        mix(foam_at(i + vec2<i32>(0, 1)), foam_at(i + vec2<i32>(1, 1)), f.x),
        f.y);
    let lasts = mix(FOAM_LACE, FOAM_WHITE, smoothstep(0.15, 0.8, carried));
    var foam = carried * exp(-dt / lasts);
    foam += made * dt * (1.0 - foam);
    foam *= smoothstep(0.0, 4.0, edge);

    let at = p.y * WAKE_SIZE + p.x;
    next[at] = vec4<f32>(h + falls, here.x + falls, flow);
    foam_next[at] = clamp(foam, 0.0, 1.0);
}

fn shown(p: vec2<i32>) -> f32 {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(WAKE_SIZE - 1));
    let s = was[q.y * WAKE_SIZE + q.x];
    return mix(s.y, s.x, wakes.step.y);
}

// The state as drawn: between its last two steps, its rim faded out.
@compute @workgroup_size(8, 8, 1)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let edge = f32(min(min(p.x, p.y), min(WAKE_SIZE - 1 - p.x, WAKE_SIZE - 1 - p.y)));
    let fade = smoothstep(0.0, RIM, edge);
    let across = vec2<f32>(
        shown(p + vec2<i32>(1, 0)) - shown(p - vec2<i32>(1, 0)),
        shown(p + vec2<i32>(0, 1)) - shown(p - vec2<i32>(0, 1)),
    ) / (2.0 * WAKE_TEXEL);
    let foam = foam_was[p.y * WAKE_SIZE + p.x];
    textureStore(face_out, p, vec4<f32>(shown(p), across, foam) * fade);
}
