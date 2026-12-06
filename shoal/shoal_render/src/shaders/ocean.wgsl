// The open sea: a camera-centred polar grid displaced by Gerstner waves.
//
// Drawn as a filtered rough surface (after LEADR): a wave too fine for the pixel it falls in
// is left out of the normal, and the variance of its slopes goes into the roughness instead,
// widening the sun's lobe, spreading the sky's reflection and lowering the Fresnel of grazing
// views. Far off it is the same sea, its waves all in its roughness: none aliases into
// streaks, and none is lost.

struct Wave {
    dir_k: vec4<f32>,      // xy direction, z wavenumber k, w angular frequency omega
    amp_q_phase: vec4<f32>, // x amplitude, y steepness Q, z phase, w unused
};
// Foam lying on the sea: middle (xy = world xz), along (zw, unit); size across/along (xy),
// surface and deep foam strength (zw).
struct FoamPatchU {
    middle_along: vec4<f32>,
    size_strength: vec4<f32>,
};
// A box of her hull the sea is held off in: world to its frame, and its half-extents (xyz).
struct DryHoldU {
    to_local: mat4x4<f32>,
    half: vec4<f32>,
};
struct Ocean {
    waves: array<Wave, 12>,
    deep: vec4<f32>,        // rgb deep water colour, w = wave count
    shallow: vec4<f32>,     // rgb scatter colour, w = foam amount
    params: vec4<f32>,      // x sea level, y fade start (m), z fade end (m), w roughness
    patches: array<FoamPatchU, 32>,
    patch_count: vec4<f32>, // x how many
    holds: array<DryHoldU, 16>,
    hold_count: vec4<f32>,  // x how many; none: her inside holds the sea off wherever nearest
};

// Whether the sea's surface at `p` lies in her dry hull, where her inside may hold it off.
fn held_dry(p: vec3<f32>) -> bool {
    let n = u32(ocean.hold_count.x);
    if (n == 0u) { return true; }
    for (var k = 0u; k < n; k = k + 1u) {
        let q = (ocean.holds[k].to_local * vec4<f32>(p, 1.0)).xyz;
        if (all(abs(q) <= ocean.holds[k].half.xyz)) { return true; }
    }
    return false;
}
@group(1) @binding(0) var<uniform> ocean: Ocean;
// 1 where the nearest surface is her inside (LAYER_NO_SEA): the sea is not drawn there.
@group(1) @binding(1) var sea_mask: texture_2d<f32>;
// The depth prepass's depth, copied before the sea is drawn: the opaque surface behind it.
@group(1) @binding(2) var scene_depth: texture_depth_2d;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Where this water rests, before the waves carry it round their orbits: the waves'
    // phases and the foam are taken there, so the foam rides the water.
    @location(1) rest: vec2<f32>,
};

struct WaveSample { pos: vec3<f32>, normal: vec3<f32>, fold: f32, lost_slope: f32 };

// A wave is drawn while a pixel (or grid cell) spans less than a tenth of its wavelength, and
// gone by a quarter: past that it would alias.
fn wave_lod(span: f32) -> f32 {
    return 1.0 - smoothstep(0.1, 0.25, span);
}

// The waves at rest position `xz`, where a pixel (or grid cell) reaches `foot` metres on the
// water at most. That is its longest way, which at a grazing view runs away from the eye: a
// wave running across the view is filtered as much as one running along it, else its
// crests, unfiltered, would draw the sun's and the sky's glitter out into long streaks
// towards the horizon. What is faded out, by that or by `fade`, leaves its slopes' variance in
// `lost_slope`.
fn sample_waves(xz: vec2<f32>, t: f32, fade: f32, foot: f32) -> WaveSample {
    var p = vec3<f32>(xz.x, ocean.params.x, xz.y);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    var fold = 0.0;
    var lost = 0.0;
    let count = u32(ocean.deep.w);
    for (var i = 0u; i < count; i = i + 1u) {
        let w = ocean.waves[i];
        let d = w.dir_k.xy;
        let k = w.dir_k.z;
        let om = w.dir_k.w;
        let lod = fade * wave_lod(foot * k / 6.2831);
        let a = w.amp_q_phase.x * lod;
        let ka = k * w.amp_q_phase.x;
        lost += (1.0 - lod * lod) * ka * ka * 0.5;
        let q = w.amp_q_phase.y;
        let th = k * dot(d, xz) - om * t + w.amp_q_phase.z;
        let c = cos(th);
        let s = sin(th);
        p.x += q * a * d.x * c;
        p.z += q * a * d.y * c;
        p.y += a * s;
        n.x -= d.x * k * a * c;
        n.z -= d.y * k * a * c;
        n.y -= q * k * a * s;
        fold += q * k * a * s;
    }
    var o: WaveSample;
    o.pos = p;
    o.normal = normalize(n);
    o.fold = fold;
    o.lost_slope = lost;
    return o;
}

@vertex
fn vs(@location(0) local: vec2<f32>) -> VsOut {
    let cam = g.camera_pos.xyz;
    // Snap the grid's centre to 1 m so far vertices do not swim as the camera moves.
    let centre = floor(cam.xz);
    let xz = centre + local;
    let dist = length(local);
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, dist);
    // The polar grid's cells grow about 3.5% of their distance.
    let w = sample_waves(xz, g.camera_pos.w, fade, 0.04 * dist + 0.1);
    var o: VsOut;
    o.world = w.pos;
    o.rest = xz;
    o.clip = g.view_proj * vec4<f32>(w.pos, 1.0);
    return o;
}

// Fine capillary ripples: small waves in scattered directions, normal detail only, each of
// slope RIPPLE_SLOPE (k times its amplitude), their wavelengths 0.35 to 1.27 m.
const RIPPLES: u32 = 10u;
const RIPPLE_SLOPE: f32 = 0.05;
// A pixel this wide on the water holds every ripple: they are all roughness there.
const RIPPLES_GONE: f32 = 0.32;

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // How far a pixel reaches on the water, its longest way: taken while every pixel of the
    // quad is still running.
    let foot = max(length(dpdx(i.rest)), length(dpdy(i.rest)));
    // Not over her inside. A room probe's capture is not masked (its mask is not bound
    // here): a probe below her waterline mirrors the sea's surface across the room.
    // Not where the sea in front of her inside lies outside her (`held_dry`): a deckhouse gone
    // under is under the sea.
    if (!capturing() && textureLoad(sea_mask, vec2<i32>(i.clip.xy), 0).r > 0.5 && held_dry(i.world)) {
        discard;
    }
    let t = g.camera_pos.w;
    let to_eye = g.camera_pos.xyz - i.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, length(i.world.xz - g.camera_pos.xz));
    let ws = sample_waves(i.rest, t, fade, foot);

    // What stands in the sea behind this pixel (her hull, a swimmer, the berg), as metres of
    // water the view crosses before it; nothing (far) where only the sky is behind. A probe's
    // capture has none: the copy is the frame's.
    var behind = 1e4;
    if (!capturing()) {
        let z = textureLoad(scene_depth, vec2<i32>(i.clip.xy), 0);
        if (z > 0.0) {
            let ndc = vec2<f32>(i.clip.x * g.screen.z * 2.0 - 1.0, 1.0 - i.clip.y * g.screen.w * 2.0);
            let h = g.inv_view_proj * vec4<f32>(ndc, z, 1.0);
            behind = max(distance(g.camera_pos.xyz, h.xyz / h.w) - dist, 0.0);
        }
    }
    // Hugging it: a band of foam within a metre or so, its reach breathing with the swell,
    // and choppier water a few metres out where the sea slaps against it.
    let breath = 1.0 + 0.3 * sin(t * 1.7 + dot(i.rest, vec2<f32>(0.9, 0.6)));
    let hug = 1.0 - smoothstep(0.35 * breath, 1.5 * breath, behind);
    let near = 1.0 - smoothstep(1.0, 5.0, behind);

    // The capillary ripples, each too fine for the pixel giving its slopes to the roughness;
    // once a pixel holds them all the loop is skipped.
    var n = ws.normal;
    var lost = ws.lost_slope;
    let chop = 1.0 + 1.5 * near;
    let ripple_var = RIPPLE_SLOPE * RIPPLE_SLOPE * 0.5 * chop * chop;
    if (foot < RIPPLES_GONE) {
        var slope = vec2<f32>(0.0);
        for (var j = 0u; j < RIPPLES; j = j + 1u) {
            let fj = f32(j);
            let ang = fj * 2.39996 + 0.7;            // golden angle: no two share a direction
            let d = vec2<f32>(cos(ang), sin(ang));
            let k = 6.2831 / (0.35 + 0.92 * fract(fj * 0.618));
            let om = sqrt(9.81 * k);
            let lod = wave_lod(foot * k / 6.2831);
            slope += d * (RIPPLE_SLOPE * chop * lod * cos(k * dot(d, i.rest) - om * t + fj * 1.3));
            lost += (1.0 - lod * lod) * ripple_var;
        }
        n = normalize(n - vec3<f32>(slope.x, 0.0, slope.y));
    } else {
        lost += f32(RIPPLES) * ripple_var;
    }
    // Its roughness: its own, and every slope too fine to draw (GGX alpha squared taken as the
    // variance of the slopes, as for Beckmann).
    let alpha2 = ocean.params.w * ocean.params.w + lost;
    let alpha = sqrt(alpha2);

    let l = normalize(g.sun_dir.xyz);
    let nv = max(dot(n, v), 1e-3);
    let nl = max(dot(n, l), 0.0);
    // The sky in it. A ray reflected under the horizon meets the next wave and sees the sky
    // over it (mirrored). The slopes too fine to draw spread the reflected rays about alpha
    // wide, and those under the horizon are shadowed by the waves: the rest lean that much
    // off it, so the bright band low in the sky is averaged with the sky above instead of
    // glaring. The facets seen face the eye by as much, which takes the edge off grazing
    // views' Fresnel; a rough surface's tops out lower too (Lagarde's rough Schlick, F0 0.02).
    var r = reflect(-v, n);
    r.y = sqrt(r.y * r.y + 0.25 * alpha2);
    let nv_seen = min(sqrt(nv * nv + 0.25 * alpha2), 1.0);
    let fresnel = 0.02 + (max(1.0 - alpha, 0.02) - 0.02) * pow(1.0 - nv_seen, 5.0);
    let reflection = sky_with_clouds_rough(normalize(r), alpha);

    // Light leaving the water from under its surface: the deep colour lit by the sky and the
    // sun, turning towards the scatter colour as the view grazes (its light comes from nearer
    // the surface, through more of the water's fine matter) and over anything a metre or two
    // behind the sea, which throws the light back.
    let sun_up = max(l.y, 0.0);
    let sky_irr = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0));
    let turbid = 0.2 * (1.0 - nv) * (1.0 - nv) + 0.3 * exp(-behind / 3.0);
    let tint = mix(ocean.deep.rgb, ocean.shallow.rgb * 0.3, turbid);
    let body_sun = tint * g.sun_color.rgb * (sun_up * 0.47 / PI);
    var body = tint * sky_irr / PI + body_sun;
    // The sun through the thin top of a wave: looking towards it, a crest standing over the
    // mean level glows in the scatter colour (forward scattering), the more the higher it
    // stands over the swell's height. It leaves by the share the reflection does not take.
    let height = i.world.y - ocean.params.x;
    let crest = smoothstep(0.2, 1.4, height / max(ocean.waves[0].amp_q_phase.x, 0.05));
    let forward = pow(max(dot(v, -l), 0.0), 4.0) * smoothstep(0.0, 0.1, l.y);
    body += ocean.shallow.rgb * g.sun_color.rgb * (forward * crest * 0.1);

    // The sun's glitter: GGX over the same roughness, with Smith's height-correlated masking.
    let hv = normalize(v + l);
    let nh = max(dot(n, hv), 0.0);
    let dd = nh * nh * (alpha2 - 1.0) + 1.0;
    let ggx = alpha2 / (PI * dd * dd);
    let vis = 0.5 / (nl * sqrt(nv * nv * (1.0 - alpha2) + alpha2) + nv * sqrt(nl * nl * (1.0 - alpha2) + alpha2) + 1e-5);
    let f_sun = 0.02 + 0.98 * pow(1.0 - max(dot(v, hv), 0.0), 5.0);
    let spec = g.sun_color.rgb * ggx * vis * f_sun * nl;

    var col = mix(body, reflection, fresnel) + spec;
    // In a cloud's shadow the sun's share of the sea dims: its glitter, and its light in the water
    // (the body's all but its ambient).
    let shade = 1.0 - cloud_sun_shadow(i.world);
    col -= (spec + body_sun * (1.0 - fresnel)) * shade;

    // Foam lying on the sea in patches: pale water under it, and its surface foam.
    let lying = patch_foam(i.rest);
    // Foam where the waves fold over their crests, freshest at the top: not every crest, only
    // those in a gust's patch (some tens of metres, drifting downwind), so whitecaps come in
    // scattered clumps instead of a line along every wave.
    let wind = ocean.waves[0].dir_k.xy;
    let gust = smoothstep(0.5, 0.8, value_noise((i.rest - wind * (3.0 * t)) * 0.025));
    let breaking = smoothstep(0.25, 0.5, ws.fold) * gust * ocean.shallow.w;
    let pale = ocean.shallow.rgb * (sky_irr / PI + g.sun_color.rgb * sun_up * 0.3) * 2.0 + body * 0.5;
    col = mix(col, pale, max(lying.y, breaking * 0.5) * 0.6);
    // The foam itself, white and matte, where any of them lies, and hugging what stands in the
    // sea.
    let cover = max(max(breaking, lying.x), hug);
    if (cover > 0.002) {
        let foam = foam_at(i.rest, t, cover, foot);
        col = mix(col, 0.85 * (sky_irr + g.sun_color.rgb * nl) / PI, foam);
    }

    col = apply_fog(col, i.world);
    return hdr_out(col);
}

// How strong the lying foam is at a point of the sea: surface (x) and deep (y).
fn patch_foam(p: vec2<f32>) -> vec2<f32> {
    var out = vec2<f32>(0.0);
    let count = u32(ocean.patch_count.x);
    for (var k = 0u; k < count; k = k + 1u) {
        let f = ocean.patches[k];
        let along = f.middle_along.zw;
        let across = vec2<f32>(-along.y, along.x);
        let d = p - f.middle_along.xy;
        let local = abs(vec2<f32>(dot(d, across), dot(d, along)));
        let half = f.size_strength.xy * 0.5;
        // Ragged edges: the fade, two fifths of the way in, wanders with the water.
        let edge = max(half * 0.4, vec2<f32>(0.05));
        let rag = 0.5 + 0.5 * sin(dot(p, vec2<f32>(0.71, 1.13)) + 1.7 * sin(dot(p, vec2<f32>(-0.37, 0.53))));
        let reach = half * (0.85 + 0.15 * rag);
        let inside = (1.0 - smoothstep(reach.x - edge.x, reach.x, local.x))
            * (1.0 - smoothstep(reach.y - edge.y, reach.y, local.y));
        out = max(out, f.size_strength.zw * inside);
    }
    return out;
}

// A fixed hash of a lattice point: the same sea every run.
fn foam_hash(c: vec2<i32>) -> u32 {
    var h = bitcast<u32>(c.x) * 0x8da6b343u + bitcast<u32>(c.y) * 0xd8163841u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn foam_hash01(c: vec2<i32>) -> f32 {
    return f32(foam_hash(c) >> 8u) * (1.0 / 16777216.0);
}

// Smooth value noise, 0…1, one lattice cell a unit.
fn value_noise(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = foam_hash01(c);
    let b = foam_hash01(c + vec2<i32>(1, 0));
    let e = foam_hash01(c + vec2<i32>(0, 1));
    let h = foam_hash01(c + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(e, h, u.x), u.y);
}

// The holes burst bubbles leave in foam at `p` (a bubble to each unit cell, somewhere in it):
// 1 in a hole, 0 between. They grow with `age` (0…1).
fn bubble_holes(p: vec2<f32>, age: f32) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    var hole = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let h = foam_hash(c + vec2<i32>(x, y));
            let at = vec2<f32>(f32(x), f32(y)) + 0.1
                + 0.8 * vec2<f32>(f32(h & 0xffu), f32((h >> 8u) & 0xffu)) / 255.0;
            let size = (0.12 + 0.3 * age) * (0.4 + 0.6 * f32(h >> 24u) / 255.0);
            hole = max(hole, 1.0 - smoothstep(size * 0.6, size, length(f - at)));
        }
    }
    return hole;
}

// How much foam shows at rest position `p` where `cover` (0…1) of it lies. Fresh foam (1)
// is a sheet; as it ages towards 0 it thins into patches and lace, its bubbles bursting into
// holes: its age is a threshold over a pattern of value noise drifting with the wind and
// churned by a slow warp. `foot` is a pixel's reach on the water: detail finer than that gives
// way to its mean, and the edges soften, so far foam is a smooth haze of the same cover.
fn foam_at(p: vec2<f32>, t: f32, cover: f32, foot: f32) -> f32 {
    let wind = ocean.waves[0].dir_k.xy;
    let q = p - wind * (0.4 * t);
    let swirl = value_noise(q * 0.23 + vec2<f32>(0.0, 0.05 * t)) * 6.2831;
    let r = q + vec2<f32>(cos(swirl), sin(swirl)) * 0.9;
    let coarse = wave_lod(foot * 0.8);
    let fine = wave_lod(foot * 2.7);
    var pattern = mix(0.5, value_noise(r * 0.8), coarse) * 0.62
        + mix(0.5, value_noise(r * 2.7 + vec2<f32>(17.3, 5.1)), fine) * 0.38;
    // Bubbles, about 25 cm apart: seen near only.
    let bubbly = wave_lod(foot * 4.0);
    if (bubbly > 0.0) {
        pattern -= bubble_holes(r * 4.0, 1.0 - cover) * 0.3 * bubbly;
    }
    let edge = 0.03 + 0.25 * (1.0 - fine);
    let threshold = 0.8 - 0.62 * cover;
    return smoothstep(threshold - edge, threshold + edge, pattern) * smoothstep(0.0, 0.1, cover);
}
