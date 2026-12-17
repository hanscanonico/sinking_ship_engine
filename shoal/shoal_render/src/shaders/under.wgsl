// The view with the eye in water (ADR 0161): murk, caustics, the face seen from below, its line.

struct Under {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    // w the near plane's distance.
    eye: vec4<f32>,
    // rgb lost a metre, w the world height of the face over the eye.
    absorb: vec4<f32>,
    // rgb what the water sends back of its light, w seconds.
    scatter: vec4<f32>,
    // w 1: the sea's waves stand on the face, xyz 1 / each cascade's patch (m); w 0: xy its lean.
    waves: vec4<f32>,
};
@group(0) @binding(0) var<uniform> under: Under;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var samp: sampler;
// ocean_sim.wgsl's: sideways x, height, sideways z.
@group(0) @binding(4) var cascades: texture_2d_array<f32>;
@group(0) @binding(5) var tiling: sampler;

// How light in the murk the view's own light leaves it, and the metres the murk closes over.
const MURK_GAIN: f32 = 1.8;
// How far the swell of the water bends the view, in shares of the screen.
const SWAY: f32 = 0.0035;
// The cosine past which the world over the face is seen through it, and the turn's softness.
const WINDOW: f32 = 0.661;
const WINDOW_SOFT: f32 = 0.06;
// The ripples on the face: their length (m) and slope.
const RIPPLE: f32 = 0.55;
const RIPPLE_SLOPE: f32 = 0.05;
// Caustics: a net this wide (m), this strong, gone at this depth (m).
const NET: f32 = 0.42;
const NET_LIGHT: f32 = 0.9;
const NET_DEPTH: f32 = 3.0;
// The meniscus on the glass of the eye, metres at the near plane.
const MENISCUS: f32 = 0.0022;
const LAP: f32 = 0.0035;
const MOTES: u32 = 5u;
const MOTE_LIGHT: f32 = 0.35;
const HALF_TEXEL: f32 = 0.001953125;
// Metres over which the slope of a wave across the eye is taken.
const ACROSS: f32 = 0.2;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The light about the eye: the mean of the view.
    @location(1) @interpolate(flat) round: vec3<f32>,
    // The face over the eye: its height, its slope along x and z.
    @location(2) @interpolate(flat) face: vec3<f32>,
};

// As sea_contact.wgsl's `sea_height_at`, at the finest mip.
fn waves_at(xz: vec2<f32>) -> f32 {
    var shift = vec2<f32>(0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        shift += textureSampleLevel(cascades, tiling, xz * under.waves[c] + HALF_TEXEL, i32(c), 0.0).xz;
    }
    var h = 0.0;
    for (var c = 0u; c < 3u; c = c + 1u) {
        h += textureSampleLevel(cascades, tiling, (xz - shift) * under.waves[c] + HALF_TEXEL, i32(c), 0.0).y;
    }
    return h;
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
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
    o.face = vec3<f32>(under.absorb.w, under.waves.xy * (1.0 - under.waves.w));
    if (under.waves.w > 0.5) {
        let at = under.eye.xz;
        let here = waves_at(at);
        let east = waves_at(at + vec2<f32>(ACROSS, 0.0));
        let south = waves_at(at + vec2<f32>(0.0, ACROSS));
        o.face += vec3<f32>(here, (east - here) / ACROSS, (south - here) / ACROSS);
    }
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

// Bright where two drifting nets of threads cross.
fn net(p: vec2<f32>, t: f32) -> f32 {
    let warp = vec2<f32>(noise(p * 1.7 + t * 0.31), noise(p * 1.7 + vec2<f32>(5.2, 1.3) - t * 0.27));
    let a = noise(p + warp * 0.9 + vec2<f32>(t * 0.43, -t * 0.21));
    let b = noise(p * 1.31 - warp * 0.8 + vec2<f32>(-t * 0.33, t * 0.37) + 17.0);
    let threads = (1.0 - abs(2.0 * a - 1.0)) * (1.0 - abs(2.0 * b - 1.0));
    return pow(threads, 3.0) * 2.4;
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

fn ripple(p: vec2<f32>, t: f32) -> vec2<f32> {
    let e = 0.08;
    let q = p / RIPPLE;
    let drift = vec2<f32>(t * 0.5, t * 0.33);
    let at = noise(q + drift) + 0.5 * noise(q * 2.3 - drift * 1.4);
    let x = noise(q + drift + vec2<f32>(e, 0.0)) + 0.5 * noise((q + vec2<f32>(e, 0.0)) * 2.3 - drift * 1.4);
    let z = noise(q + drift + vec2<f32>(0.0, e)) + 0.5 * noise((q + vec2<f32>(0.0, e)) * 2.3 - drift * 1.4);
    return vec2<f32>(x - at, z - at) / e * RIPPLE_SLOPE;
}

// The sea's own slope, from the mips a pixel `foot` metres wide asks.
fn sea_slope(xz: vec2<f32>, foot: f32) -> vec2<f32> {
    let e = max(0.05, foot);
    var slope = vec2<f32>(0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let k = under.waves[c];
        let lod = clamp(log2(e * k * 256.0), 0.0, 8.0);
        let at = xz * k + HALF_TEXEL;
        let h = textureSampleLevel(cascades, tiling, at, i32(c), lod).y;
        let east = textureSampleLevel(cascades, tiling, at + vec2<f32>(e * k, 0.0), i32(c), lod).y;
        let south = textureSampleLevel(cascades, tiling, at + vec2<f32>(0.0, e * k), i32(c), lod).y;
        slope += vec2<f32>(east - h, south - h) / e;
    }
    return slope;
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

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let t = under.scatter.w;
    let eye = under.eye.xyz;
    let face = i.face.x;
    let clear = textureSampleLevel(scene, samp, i.uv, 0.0);
    let way = normalize(world_at(i.uv, 0.5) - eye);
    let glass = eye + way * under.eye.w;

    // The face laps across the eye: over its line the air, under it the water.
    let lap = LAP * (noise(glass.xz * 60.0 + t * 1.7) + noise(glass.zx * 23.0 - t * 1.1) - 1.0);
    let over = glass.y - face - dot(i.face.yz, glass.xz - eye.xz) - lap;
    if (over > MENISCUS) { return clear; }
    let line = smoothstep(-MENISCUS, 0.0, over) * (1.0 - smoothstep(0.0, MENISCUS, over));

    let sway = vec2<f32>(
        sin(i.uv.y * 11.0 + t * 1.3) + 0.6 * sin(i.uv.y * 23.0 - t * 2.1),
        sin(i.uv.x * 9.0 - t * 1.1) + 0.6 * sin(i.uv.x * 19.0 + t * 1.7)) * SWAY;
    let uv = clamp(i.uv + sway + vec2<f32>(0.0, line * 0.05), vec2<f32>(0.001), vec2<f32>(0.999));
    let dir = normalize(world_at(uv, 0.5) - eye);
    let z = depth_at(uv);
    var far = 60.0;
    if (z > 0.0) { far = distance(world_at(uv, z), eye); }
    var to_face = 1e9;
    if (dir.y > 1e-4) { to_face = max(face - eye.y, 0.0) / dir.y; }

    let murk = i.round * under.scatter.rgb * MURK_GAIN;
    var light = vec3<f32>(0.0);
    var path = min(far, to_face);
    if (to_face < far) {
        let at = eye + dir * to_face;
        var slope = vec2<f32>(0.0);
        if (under.waves.w > 0.5) {
            slope = sea_slope(at.xz, 0.004 * to_face / max(dir.y, 0.05)) * (1.0 - smoothstep(20.0, 60.0, to_face));
        } else {
            slope = ripple(at.xz, t) * (1.0 - smoothstep(6.0, 20.0, to_face));
        }
        let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
        let through = smoothstep(WINDOW - WINDOW_SOFT, WINDOW + WINDOW_SOFT, dot(dir, n));
        let bent = seen_at(at + normalize(mix(dir, vec3<f32>(0.0, 1.0, 0.0), -0.25) + n * 0.1 - vec3<f32>(slope.x, 0.0, slope.y)) * 2.0);
        let shown = textureSampleLevel(scene, samp, folded(bent.xy), 0.0).rgb;
        let above = mix(i.round, shown, mix(0.55, 1.0, bent.z));
        let down = reflect(dir, n);
        let met = seen_at(at + down * 1.5);
        let deep = textureSampleLevel(scene, samp, folded(met.xy), 0.0).rgb;
        let below = mix(murk * 1.2, deep * exp(-under.absorb.rgb * 1.5), mix(0.2, 0.7, met.z));
        light = mix(below, above * 1.15, through);
    } else {
        // The texel whose depth was read: filtered, the light behind a body rims it.
        light = textureLoad(scene, vec2<i32>(uv * vec2<f32>(textureDimensions(scene))), 0).rgb;
        if (z > 0.0) {
            let at = eye + dir * far;
            let sunk = max(face - at.y, 0.0);
            let dapple = net(at.xz / NET + at.y * 0.6, t) * exp(-sunk / NET_DEPTH) * smoothstep(0.0, 0.1, sunk);
            light *= 1.0 + NET_LIGHT * (dapple - 0.28);
        }
    }
    let passed = exp(-under.absorb.rgb * path);
    var seen = light * passed + murk * (1.0 - passed);
    // Shafts: the murk brighter toward the light over it.
    let shaft = net(dir.xz / max(abs(dir.y) + 0.35, 0.1) * 2.2, t * 0.7) * smoothstep(-0.2, 0.7, dir.y);
    seen += murk * shaft * 0.35 * (1.0 - passed.g);
    seen += i.round * MOTE_LIGHT * motes(eye, dir, path, t);
    let wet = smoothstep(0.0, -MENISCUS, over);
    let c = mix(clear.rgb, seen, max(wet, line * 0.8));
    return vec4<f32>(c * (1.0 + 0.25 * line), clear.a);
}
