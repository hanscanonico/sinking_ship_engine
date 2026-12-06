// The open sea: a camera-centred polar grid displaced by Gerstner waves.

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

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) foam: f32,
};

struct WaveSample { pos: vec3<f32>, normal: vec3<f32>, fold: f32, lost_slope: f32 };

// `foot` is the size of a pixel (or grid cell) on the sea in metres: waves shorter than a few
// of those are faded out instead of aliasing into moire.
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
        let lod = 1.0 - smoothstep(0.12, 0.3, foot * k / 6.2831);
        let a = w.amp_q_phase.x * fade * lod;
        let ka = k * w.amp_q_phase.x * fade;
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
    o.normal = w.normal;
    o.foam = w.fold;
    o.clip = g.view_proj * vec4<f32>(w.pos, 1.0);
    return o;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // Not over her inside. A room probe's capture is not masked (its mask is not bound
    // here): a probe below her waterline mirrors the sea's surface across the room.
    // Not where the sea in front of her inside lies outside her (`held_dry`): a deckhouse gone
    // under is under the sea.
    if (!capturing() && textureLoad(sea_mask, vec2<i32>(i.clip.xy), 0).r > 0.5 && held_dry(i.world)) {
        discard;
    }
    // Re-evaluate the normal per pixel near the camera for crisp ripples.
    let dist = distance(i.world.xz, g.camera_pos.xz);
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, dist);
    // Footprint of one pixel on the sea, grazing angles stretch it.
    let view_dir = normalize(i.world - g.camera_pos.xyz);
    let pixel = dist * g.screen.w * 1.4 / max(abs(view_dir.y), 0.08);
    let ws = sample_waves(i.world.xz, g.camera_pos.w, fade, pixel);
    var n = ws.normal;
    // Slope variance of the waves too small to draw, plus the ripples' (always unresolved far off).
    let unresolved = ws.lost_slope + 0.004 * smoothstep(20.0, 300.0, dist);
    // Fine capillary ripples: small waves in scattered directions, as normal detail only.
    let t = g.camera_pos.w;
    let rp = i.world.xz;
    var slope = vec2<f32>(0.0);
    for (var j = 0u; j < 10u; j = j + 1u) {
        let fj = f32(j);
        let ang = fj * 2.39996 + 0.7;            // golden angle: no two share a direction
        let d = vec2<f32>(cos(ang), sin(ang));
        let k = 6.2831 / (0.35 + 0.23 * fract(fj * 0.618) * 4.0);
        let om = sqrt(9.81 * k);
        let a = 0.012 / k * 6.0 * (1.0 - smoothstep(0.12, 0.3, pixel * k / 6.2831));
        slope += d * (k * a * cos(k * dot(d, rp) - om * t + fj * 1.3));
    }
    let detail = 1.0;
    n = normalize(n - vec3<f32>(slope.x, 0.0, slope.y) * detail);

    let v = normalize(g.camera_pos.xyz - i.world);
    let l = normalize(g.sun_dir.xyz);
    let nv = max(dot(n, v), 1e-3);
    // Water F0 = 0.02.
    let sigma = sqrt(unresolved);
    // A rough sea averages Fresnel over its slopes: grazing views lose the mirror.
    let fresnel = (0.02 + 0.98 * pow(1.0 - nv, 5.0)) / (1.0 + 6.0 * sigma);
    var r = reflect(-v, n);
    r.y = max(abs(r.y), mix(0.0, 0.35, clamp(sigma * 4.0, 0.0, 1.0)));
    let reflection = sky_with_clouds(normalize(r));

    // Body colour: deep water plus light scattered through wave crests facing the sun.
    let sun_up = max(l.y, 0.0);
    let ambient = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)) / PI;
    let height = max(i.world.y - ocean.params.x, 0.0);
    let sss = pow(max(dot(v, -l), 0.0), 4.0) * (0.4 + height) * 0.5;
    let body = ocean.deep.rgb * (ambient + g.sun_color.rgb * sun_up * 0.15)
        + ocean.shallow.rgb * g.sun_color.rgb * sss * 0.08;

    // Sun glitter: sharp GGX lobe.
    let h = normalize(v + l);
    let nh = max(dot(n, h), 0.0);
    let a = sqrt(ocean.params.w * ocean.params.w + unresolved);
    let a2 = a * a;
    let dd = nh * nh * (a2 - 1.0) + 1.0;
    let ggx = a2 / (PI * dd * dd);
    let nl = max(dot(n, l), 0.0);
    let spec = g.sun_color.rgb * ggx * fresnel * nl * 0.25;

    var col = mix(body, reflection, fresnel) + spec;
    // In a cloud's shadow the sun's share of the sea dims: its glitter, and its light in the water
    // (the body's all but its ambient).
    let shade = 1.0 - cloud_sun_shadow(i.world);
    col -= (spec + (body - ocean.deep.rgb * ambient) * (1.0 - fresnel)) * shade;

    // Foam lying on the sea in patches: pale water under it, and its surface foam.
    let lying = patch_foam(rp);
    col = mix(col, ocean.shallow.rgb * (ambient + g.sun_color.rgb * sun_up * 0.3) * 2.0 + body * 0.5, lying.y * 0.6);

    // Foam where waves fold over, and where it lies.
    let foam = max(smoothstep(0.55, 0.95, i.foam) * ocean.shallow.w, lying.x);
    let foam_noise = 0.5 + 0.5 * sin(dot(rp, vec2<f32>(1.37, 0.71)) + sin(dot(rp, vec2<f32>(-0.53, 1.91)) + t)) * cos(dot(rp, vec2<f32>(0.83, -1.29)) - t * 0.5);
    col = mix(col, (ambient + g.sun_color.rgb * nl) * 0.8, foam * foam_noise);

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
