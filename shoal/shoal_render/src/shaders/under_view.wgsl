// Shared by the views with the eye in water: the frame seen again, its motes, what a face mirrors.

struct Under {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    // rgb lost a metre, w the world height of the face over the eye; the sea's mean level.
    absorb: vec4<f32>,
    // rgb what the water sends back of its light, w seconds.
    scatter: vec4<f32>,
    // Of her water inside: xy its face's lean, z silt.
    waves: vec4<f32>,
};
@group(1) @binding(0) var<uniform> under: Under;
@group(1) @binding(1) var scene: texture_2d<f32>;
@group(1) @binding(2) var depth: texture_depth_2d;
@group(1) @binding(3) var samp: sampler;

const MOTES: u32 = 5u;
// How far the swell of the water bends the view, in shares of the screen.
const SWAY: f32 = 0.0035;
// The meniscus on the glass of the eye, metres at the near plane.
const MENISCUS: f32 = 0.003;
const MENISCUS_DARK: f32 = 0.5;
const LAP: f32 = 0.0035;
// The march along the underside's mirror: steps, the first's metres, each by how much longer.
const MIRROR_STEPS: u32 = 20u;
const MIRROR_FIRST: f32 = 0.08;
const MIRROR_ON: f32 = 1.25;
// Metres the eye's own arms reach: the screen has but one side of them, so they are not mirrored.
const ARMS: f32 = 1.1;
const HANDS: f32 = 0.72;
const HANDS_WIDE: f32 = 0.32;
const HANDS_HIGH: f32 = 0.55;
// How far what a ray hid by the arms meets is believed: mostly it went on into the murk.
const HIDDEN_KEPT: f32 = 0.25;
// Share of the screen a look fades into the murk over, where it leaves at its foot or head.
const FADES: f32 = 0.35;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The light about the eye: the mean of the view.
    @location(1) @interpolate(flat) round: vec3<f32>,
    // The face over the eye: its height, its slope along x and z.
    @location(2) @interpolate(flat) face: vec3<f32>,
};

fn covering(vi: u32, face: vec3<f32>) -> Out {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: Out;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 64u; k = k + 1u) {
        let at = (vec2<f32>(f32(k % 8u), f32(k / 8u)) + 0.5) / 8.0;
        let c = textureSampleLevel(scene, samp, at, 0.0).rgb;
        // A lamp in the view does not light the murk by itself.
        sum += c / (1.0 + 0.5 * max(c.r, max(c.g, c.b)));
    }
    o.round = sum / 64.0;
    o.face = face;
    return o;
}

fn rnd(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.11369));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * (r.x + 0.37));
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(rnd(i), rnd(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(rnd(i + vec2<f32>(0.0, 1.0)), rnd(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y);
}

// What hangs in the water: specks at MOTES depths, one to a cell, each adrift in its own.
fn motes(eye: vec3<f32>, dir: vec3<f32>, path: f32, t: f32) -> f32 {
    var lit = 0.0;
    for (var k = 0u; k < MOTES; k = k + 1u) {
        let d = 0.45 * pow(1.55, f32(k));
        let wide = 0.16 * d;
        let p = (eye + dir * d) / wide + vec3<f32>(0.0, t * 0.04, 0.0);
        let cell = floor(p);
        let seed = cell.xy + cell.z * vec2<f32>(37.0, 17.0);
        let at = 0.5 + 0.3 * sin(vec3<f32>(rnd(seed), rnd(seed + 3.7), rnd(seed + 9.2)) * 6.28 + t * 0.5);
        let off = (p - cell) - at;
        let aside = length(off - dir * dot(off, dir));
        let size = mix(0.008, 0.03, rnd(seed + 5.1));
        lit += (1.0 - smoothstep(size * 0.3, size, aside)) * step(0.45, rnd(seed + 1.3)) * step(d, path) * exp(-0.35 * d);
    }
    return lit;
}

// Metres the glass of the eye, its near plane, stands over the face there.
fn over_plane(uv: vec2<f32>, face: vec3<f32>) -> f32 {
    let glass = world_at(uv, 1.0);
    return glass.y - face.x - dot(face.yz, glass.xz - under.eye.xz);
}

// The same of a face that laps across it.
fn over_face(uv: vec2<f32>, face: vec3<f32>, t: f32) -> f32 {
    let glass = world_at(uv, 1.0);
    let lap = LAP * (noise(glass.xz * 60.0 + t * 1.7) + noise(glass.zx * 23.0 - t * 1.1) - 1.0);
    return over_plane(uv, face) - lap;
}

// How far the line of the water is on it, 0 to 1.
fn on_line(over: f32) -> f32 {
    return smoothstep(-MENISCUS, 0.0, over) * (1.0 - smoothstep(0.0, MENISCUS, over));
}

fn swayed(uv: vec2<f32>, t: f32) -> vec2<f32> {
    return vec2<f32>(
        sin(uv.y * 11.0 + t * 1.3) + 0.6 * sin(uv.y * 23.0 - t * 2.1),
        sin(uv.x * 9.0 - t * 1.1) + 0.6 * sin(uv.x * 19.0 + t * 1.7));
}

// Its line bends the light about it up its own curve: dark under, a bright thread on its lip.
fn lined(clear: vec4<f32>, seen: vec3<f32>, over: f32, round: vec3<f32>) -> vec4<f32> {
    let wet = smoothstep(0.0, -MENISCUS, over);
    let c = mix(clear.rgb, seen, max(wet, on_line(over) * 0.8));
    let curve = smoothstep(-3.0 * MENISCUS, -0.5 * MENISCUS, over) * (1.0 - smoothstep(-0.5 * MENISCUS, 0.2 * MENISCUS, over));
    let lip = smoothstep(0.0, 0.5 * MENISCUS, over) * (1.0 - smoothstep(0.5 * MENISCUS, MENISCUS, over));
    return vec4<f32>(c * (1.0 - MENISCUS_DARK * curve) + round * 0.9 * lip, clear.a);
}

fn world_at(uv: vec2<f32>, z: f32) -> vec3<f32> {
    let h = under.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
    return h.xyz / h.w;
}

fn depth_at(uv: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth));
    return textureLoad(depth, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0);
}

// xy where a world point is on the screen, z 0 where it is off it.
fn seen_at(p: vec3<f32>) -> vec3<f32> {
    let c = under.view_proj * vec4<f32>(p, 1.0);
    if (c.w <= 1e-3) { return vec3<f32>(0.5, 0.5, 0.0); }
    let uv = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
    let edge = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    return vec3<f32>(uv, smoothstep(0.0, 0.08, edge));
}

// Past the screen's edge the view folds back: held there, its last row is drawn out in streaks.
fn folded(uv: vec2<f32>) -> vec2<f32> {
    return clamp(1.0 - abs(1.0 - abs(uv)), vec2<f32>(0.002), vec2<f32>(0.998));
}

// What the face's underside mirrors: where on the screen, z metres on, w how far to believe it.
fn mirrored(foot: vec3<f32>, dir: vec3<f32>, eye: vec3<f32>) -> vec4<f32> {
    var hidden = vec4<f32>(0.5, 0.5, 0.0, 0.0);
    var last = 0.0;
    var s = MIRROR_FIRST;
    for (var k = 0u; k < MIRROR_STEPS; k = k + 1u) {
        let out = seen_at(foot + dir * s).z <= 0.0;
        let struck = met(foot + dir * s, eye, s - last);
        // It went in behind the hand: where is not on the screen, only the hand's own edge is.
        if (hidden.w > 0.0 && !out && behind(foot + dir * s, eye) > 0.0) { return hidden; }
        if (out || struck) {
            var near = last;
            var far = s;
            for (var h = 0u; h < 6u; h = h + 1u) {
                let mid = 0.5 * (near + far);
                let p = foot + dir * mid;
                let past = select(behind(p, eye) > 0.0, seen_at(p).z <= 0.0, out);
                if (past) { far = mid; } else { near = mid; }
            }
            // Out at a side the view's edge is drawn on; out at its foot or its head, the murk.
            let uv = seen_at(foot + dir * near).xy;
            return vec4<f32>(folded(uv), far, smoothstep(0.0, FADES, min(uv.y, 1.0 - uv.y)));
        }
        let at = seen_at(foot + dir * s).xy;
        if (hidden.w <= 0.0 && handled(at)) {
            // Behind a hand, the upright that stands over it, met where it goes on down.
            let side = vec2<f32>(at.x, HANDS_HIGH - 0.02);
            let there = world_at(side, max(depth_at(side), 1e-6));
            let next = side + vec2<f32>(0.01, 0.0);
            let along = world_at(next, max(depth_at(next), 1e-6)) - there;
            let out_of = normalize(vec3<f32>(-along.z, 0.0, along.x) + vec3<f32>(1e-6, 0.0, 0.0));
            let on = dot(there - foot, out_of) / (dot(dir, out_of) + 1e-5);
            let far = select(on, 30.0, on <= 0.0);
            hidden = vec4<f32>(side, max(far, s), HIDDEN_KEPT * smoothstep(0.0, FADES, 1.0 - at.y));
        }
        last = s;
        s *= MIRROR_ON;
    }
    return hidden;
}

// Whether the screen shows the eye's own arms there.
fn handled(uv: vec2<f32>) -> bool {
    if (uv.y <= HANDS_HIGH || abs(uv.x - 0.5) >= HANDS_WIDE) { return false; }
    let z = depth_at(uv);
    return z > 0.0 && distance(world_at(uv, z), under.eye.xyz) < HANDS;
}

// A wall seen aslant lies far before a point a step behind it.
fn met(p: vec3<f32>, eye: vec3<f32>, step: f32) -> bool {
    let gap = behind(p, eye);
    return gap > 0.0 && gap < 5.0 * step + 0.3;
}

// Metres a point lies behind what the screen shows there; below 0 before it, or behind the arms.
fn behind(p: vec3<f32>, eye: vec3<f32>) -> f32 {
    let on = seen_at(p);
    let z = depth_at(on.xy);
    if (on.z <= 0.0 || z <= 0.0) { return -1.0; }
    let there = distance(world_at(on.xy, z), eye);
    return select(distance(p, eye) - there, -1.0, handled(on.xy));
}
