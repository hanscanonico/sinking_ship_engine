// The view with the eye in her water (ADR 0161): murk, caustics, the face from below, its line.

#import under_view

// How light in the murk the view's own light leaves it, and the metres the murk closes over.
const MURK_GAIN: f32 = 3.4;
// The cosine past which the world over the face is seen through it, and the turn's softness.
const WINDOW: f32 = 0.661;
const WINDOW_SOFT: f32 = 0.06;
// The ripples on the face: their length (m) and slope.
const RIPPLE: f32 = 0.55;
const RIPPLE_SLOPE: f32 = 0.08;
// Caustics: a net this wide (m), this strong, gone at this depth (m).
const NET: f32 = 0.42;
const NET_LIGHT: f32 = 2.2;
// Metres more than a thing is sunk that its light has come through the water, aslant.
const ASLANT: f32 = 0.35;
const NET_DEPTH: f32 = 3.0;
const MOTES: u32 = 5u;
const MOTE_LIGHT: f32 = 0.35;
// Silt: shares of the sway and of the net it leaves; its flakes' depths, light, and drift (m/s).
const SILT_SWAY: f32 = 0.12;
const SILT_NET: f32 = 0.2;
const FLAKES: u32 = 7u;
const FLAKE_LIGHT: f32 = 0.55;
const FLAKE_DRIFT: vec3<f32> = vec3<f32>(0.035, -0.012, 0.02);
// The light a lamp in the view gives the murk about it: rings of taps, screen heights out.
const HALO_RINGS: u32 = 5u;
const HALO_TAPS: u32 = 12u;
const HALO_REACH: f32 = 0.42;
const HALO_LIGHT: f32 = 0.5;
// Metres between the light's threads on the underside, and how bright they are.
const SHIMMER: f32 = 0.55;
const SHIMMER_LIGHT: f32 = 0.26;
// How much brighter they are toward the light straight over the eye.
const SHIMMER_OVER: f32 = 4.0;
const FACE_LAPS: f32 = 0.012;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    return covering(vi, vec3<f32>(under.absorb.w, under.waves.xy));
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

// Flakes of paint and dust, none round, each turning: brightest flat on, all but gone edge on.
fn flakes(eye: vec3<f32>, dir: vec3<f32>, path: f32, t: f32) -> f32 {
    var lit = 0.0;
    for (var k = 0u; k < FLAKES; k = k + 1u) {
        let d = 0.30 * pow(1.42, f32(k));
        let wide = 0.11 * d;
        let p = (eye + dir * d + FLAKE_DRIFT * t) / wide + f32(k) * vec3<f32>(3.1, 7.7, 1.9);
        let cell = floor(p);
        let seed = cell.xy + cell.z * vec2<f32>(37.0, 17.0) + f32(k) * 11.0;
        let turn = t * (0.4 + 0.9 * rnd(seed + 6.6)) + 6.28 * rnd(seed + 2.2);
        let at = 0.5 + 0.26 * sin(vec3<f32>(rnd(seed), rnd(seed + 3.7), rnd(seed + 9.2)) * 6.28 + t * 0.35);
        let off = (p - cell) - at;
        let flat_off = off - dir * dot(off, dir);
        let long = normalize(vec3<f32>(rnd(seed + 4.1), rnd(seed + 8.3), rnd(seed + 1.7)) - 0.5);
        let along = dot(flat_off, long);
        let aside = length(vec2<f32>(along, length(flat_off - long * along) * 1.9));
        let size = mix(0.012, 0.055, pow(rnd(seed + 5.1), 3.0));
        let shines = 0.25 + 0.75 * abs(sin(turn));
        lit += (1.0 - smoothstep(size * 0.45, size, aside)) * shines * step(0.30, rnd(seed + 1.3))
            * step(d, path) * exp(-0.45 * d);
    }
    return lit;
}

// What a lamp in the view lends the murk before it: the bright of the view, gathered from about it.
fn halo(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    let shape = vec2<f32>(size.y / size.x, 1.0);
    let first = rnd(uv * size) * 6.28;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var ring = 0u; ring < HALO_RINGS; ring = ring + 1u) {
        let far = (f32(ring) + 0.35 + 0.5 * rnd(uv * size + f32(ring) * 7.0)) / f32(HALO_RINGS);
        for (var k = 0u; k < HALO_TAPS; k = k + 1u) {
            let turn = first + 6.28 * (f32(k) + 0.5 * f32(ring)) / f32(HALO_TAPS);
            let at = uv + vec2<f32>(cos(turn), sin(turn)) * shape * (far * far * HALO_REACH);
            let c = textureSampleLevel(scene, samp, clamp(at, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
            let by = 1.0 / (0.15 + far);
            // A lamp is a few texels: capped, one tap on it does not sparkle.
            sum += c / (1.0 + max(c.r, max(c.g, c.b)) * 0.12) * by;
            weight += by;
        }
    }
    return sum / weight;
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

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let t = under.scatter.w;
    let eye = under.eye.xyz;
    let face = i.face.x;
    let clear = textureSampleLevel(scene, samp, i.uv, 0.0);

    // The face laps across the eye: over its line the air, under it the water.
    let over = over_face(i.uv, i.face, t);
    if (over > MENISCUS) { return clear; }

    let silt = under.waves.z;
    let sway = swayed(i.uv, t) * (SWAY * mix(1.0, SILT_SWAY, silt));
    let uv = clamp(i.uv + sway + vec2<f32>(0.0, on_line(over) * 0.05), vec2<f32>(0.001), vec2<f32>(0.999));
    let dir = normalize(world_at(uv, 0.5) - eye);
    let z = depth_at(uv);
    var far = 60.0;
    if (z > 0.0) { far = distance(world_at(uv, z), eye); }
    var to_face = 1e9;
    if (dir.y > 1e-4) {
        to_face = max(face - eye.y, 0.0) / dir.y;
        if (to_face < 20.0) {
            // It laps the walls: a level face meets them in a ruled line.
            let met_at = (eye.xz + dir.xz * to_face) / RIPPLE;
            let lapped = noise(met_at * 1.6 + t * 0.5) + 0.5 * noise(met_at * 4.1 - t * 0.7) - 0.75;
            to_face = max(to_face + FACE_LAPS * lapped * min(to_face, 3.0) / max(dir.y, 0.12), 0.0);
        }
    }

    // Its light comes down through the face.
    let murk = i.round * under.scatter.rgb * (MURK_GAIN * mix(0.65, 1.9, smoothstep(-0.7, 0.45, dir.y)));
    var light = vec3<f32>(0.0);
    var path = min(far, to_face);
    if (to_face < far) {
        let at = eye + dir * to_face;
        let slope = ripple(at.xz, t) * (1.0 - smoothstep(6.0, 20.0, to_face));
        let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
        let through = smoothstep(WINDOW - WINDOW_SOFT, WINDOW + WINDOW_SOFT, dot(dir, n));
        let bent = seen_at(at + normalize(mix(dir, vec3<f32>(0.0, 1.0, 0.0), -0.25) + n * 0.1 - vec3<f32>(slope.x, 0.0, slope.y)) * 2.0);
        let shown = textureSampleLevel(scene, samp, folded(bent.xy), 0.0).rgb;
        // What stands before the face, a hand in the water, is not over it.
        let there = depth_at(folded(bent.xy));
        let before = there > 0.0 && distance(world_at(folded(bent.xy), there), eye) < max(to_face, ARMS);
        let above = mix(i.round, shown, select(mix(0.55, 1.0, bent.z), 0.0, before));
        let down = reflect(dir, n);
        let on = mirrored(at, down, eye);
        let deep = textureSampleLevel(scene, samp, on.xy, 0.0).rgb;
        let below = mix(murk, deep, exp(-under.absorb.rgb * on.z) * on.w);
        // Its ripples gather the room's light in threads along the underside.
        let threads = net(at.xz / SHIMMER + n.xz * 1.5, t) + 0.5 * net(at.zx / (2.7 * SHIMMER), t * 0.6);
        let shimmer = i.round * (SHIMMER_LIGHT * threads * exp(-0.18 * to_face) * (1.0 + SHIMMER_OVER * smoothstep(0.2, WINDOW, dot(dir, n))));
        light = mix(below + shimmer, above * 1.35, through);
    } else {
        // The texel whose depth was read: filtered, the light behind a body rims it.
        light = textureLoad(scene, vec2<i32>(uv * vec2<f32>(textureDimensions(scene))), 0).rgb;
        if (z > 0.0) {
            let at = eye + dir * far;
            let sunk = max(face - at.y, 0.0);
            let dapple = net(at.xz / NET + at.y * 0.6, t) * exp(-sunk / NET_DEPTH) * smoothstep(0.0, 0.1, sunk);
            light *= (1.0 + NET_LIGHT * mix(1.0, SILT_NET, silt) * (dapple - 0.2)) * exp(-under.absorb.rgb * (1.4 * sunk + ASLANT * smoothstep(0.0, 0.2, sunk)));
        }
    }
    let passed = exp(-under.absorb.rgb * path);
    var hangs = murk;
    if (silt > 0.0) {
        let lent = halo(uv);
        hangs = mix(murk, lent * under.scatter.rgb * (MURK_GAIN * HALO_LIGHT) + murk * 0.35, silt);
        // What hangs there is lit by what is about it.
        light += lent * (silt * FLAKE_LIGHT * flakes(eye, dir, path, t)) / max(passed, vec3<f32>(0.05));
    }
    var seen = light * passed + hangs * (1.0 - passed);
    // Shafts: the murk brighter toward the light over it.
    let shaft = net(dir.xz / max(abs(dir.y) + 0.35, 0.1) * 2.2, t * 0.7) * smoothstep(-0.2, 0.7, dir.y);
    seen += murk * shaft * (1.8 * (1.0 - silt)) * (1.0 - passed.g);
    seen += i.round * MOTE_LIGHT * motes(eye, dir, path, t);
    return lined(clear, seen, over, i.round);
}
