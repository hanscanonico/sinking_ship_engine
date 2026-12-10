// The atmosphere's tables, the sky's irradiance and the aerial perspective (ADR 0035), after
// Hillaire (2020). Kilometres, in the planet's frame (its centre under the eye); the sky tables
// hold light over `air.sun.w` (sky_scale), so half floats hold noon and deep twilight alike.

#import common

@group(0) @binding(29) var air_multi: texture_2d<f32>;
@group(1) @binding(0) var air_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(1) var air_out3: texture_storage_3d<rgba16float, write>;
@group(1) @binding(2) var<storage, read_write> air_sh_out: array<vec4<f32>, 9>;
@group(1) @binding(3) var air_depth: texture_depth_2d;

// Steps along a ray: the transmittance table's, a direction of the multiple scattering's, the
// sky view's, and the aerial perspective's within a slice.
const T_STEPS: i32 = 40;
const MS_STEPS: i32 = 20;
const SKY_STEPS: i32 = 32;
const AERIAL_STEPS: i32 = 2;

// What the air holds at a height: its scattering (Rayleigh's and Mie's apart, for their phases)
// and its extinction, per km.
struct Medium {
    rayleigh: vec3<f32>,
    mie: f32,
    scattering: vec3<f32>,
    extinction: vec3<f32>,
};

fn medium_at(height: f32) -> Medium {
    let h = max(height, 0.0);
    let rayleigh = exp(-h / air.rayleigh.w);
    let mie = exp(-h / air.mie.z);
    let ozone = max(0.0, 1.0 - abs(h - air.ozone.w) / air.planet.z);
    var m: Medium;
    m.rayleigh = air.rayleigh.rgb * rayleigh;
    m.mie = air.mie.x * mie;
    m.scattering = m.rayleigh + vec3<f32>(m.mie);
    m.extinction = m.scattering + vec3<f32>(air.mie.y * mie) + air.ozone.rgb * ozone;
    return m;
}

fn rayleigh_phase(c: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + c * c);
}

// Cornette and Shanks' phase for the aerosols.
fn mie_phase(c: f32) -> f32 {
    let k = air.mie.w;
    let k2 = k * k;
    return 3.0 / (8.0 * PI) * (1.0 - k2) * (1.0 + c * c)
        / ((2.0 + k2) * pow(max(1.0 + k2 - 2.0 * k * c, 1e-4), 1.5));
}

// The multiple-scattering table at radius `r` with the sun at cosine `mu_s` to the zenith.
fn multi_at(r: f32, mu_s: f32) -> vec3<f32> {
    let u = clamp(mu_s * 0.5 + 0.5, 0.0, 1.0);
    let v = clamp((r - air.planet.x) / (air.planet.y - air.planet.x), 0.0, 1.0);
    let uv = vec2<f32>(air_unit_to_texel(u, AIR_MULTI_SIZE), air_unit_to_texel(v, AIR_MULTI_SIZE));
    return textureSampleLevel(air_multi, air_sampler, uv, 0.0).rgb;
}

// The share of the sun's light that reaches `p` (planet frame): none in the planet's shadow.
fn sun_seen_at(p: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let r = length(p);
    let mu = dot(p, sun) / r;
    if (air_ground_hit(r, mu) >= 0.0) { return vec3<f32>(0.0); }
    return air_t(r, mu);
}

// Where a ray from `r` at `mu` ends: the ground it meets, else where it leaves the air.
fn ray_end(r: f32, mu: f32) -> f32 {
    let ground = air_ground_hit(r, mu);
    if (ground >= 0.0) { return ground; }
    return max(air_sphere_far(r, mu, air.planet.y), 0.0);
}

// The light gathered along a ray and its transmittance so far.
struct Gathered {
    light: vec3<f32>,
    through: vec3<f32>,
};

// The light scattered toward the eye along `dir` from `origin` between `t0` and `t1` (km) over
// `so_far`: single scattering past the planet's shadow and the multiple-scattering table, each
// step integrated over its own extinction (Hillaire's). `crowd` crowds steps toward `t0`.
fn gather(origin: vec3<f32>, dir: vec3<f32>, sun: vec3<f32>, t0: f32, t1: f32, steps: i32, crowd: bool, so_far: Gathered) -> Gathered {
    var out = so_far;
    let light_in = air.sun.rgb / air.sun.w;
    let cos_t = dot(dir, sun);
    let phase_r = rayleigh_phase(cos_t);
    let phase_m = mie_phase(cos_t);
    for (var i = 0; i < steps; i = i + 1) {
        var a = f32(i) / f32(steps);
        var b = f32(i + 1) / f32(steps);
        if (crowd) {
            a = a * a;
            b = b * b;
        }
        let ta = mix(t0, t1, a);
        let tb = mix(t0, t1, b);
        let p = origin + dir * (0.5 * (ta + tb));
        let pr = length(p);
        let m = medium_at(pr - air.planet.x);
        let mu_s = dot(p, sun) / pr;
        let single = sun_seen_at(p, sun) * (m.rayleigh * phase_r + vec3<f32>(m.mie * phase_m));
        let s = light_in * (single + multi_at(pr, mu_s) * m.scattering);
        let ext = max(m.extinction, vec3<f32>(1e-9));
        let step_t = exp(-m.extinction * (tb - ta));
        out.light += out.through * (s - s * step_t) / ext;
        out.through *= step_t;
    }
    return out;
}

// The transmittance table: a texel a ray (r, mu) by Bruneton's mapping, its optical depth to the
// top of the air added up in steps crowded toward its start.
@compute @workgroup_size(8, 8, 1)
fn transmittance(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(air_out);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let x_mu = clamp(air_texel_to_unit(uv.x, f32(size.x)), 0.0, 1.0);
    let x_r = clamp(air_texel_to_unit(uv.y, f32(size.y)), 0.0, 1.0);
    let bottom = air.planet.x;
    let top = air.planet.y;
    let h = sqrt(top * top - bottom * bottom);
    let rho = h * x_r;
    let r = sqrt(rho * rho + bottom * bottom);
    let d_min = top - r;
    let d_max = rho + h;
    let d = d_min + x_mu * (d_max - d_min);
    var mu = 1.0;
    if (d > 0.0) { mu = clamp((h * h - rho * rho - d * d) / (2.0 * r * d), -1.0, 1.0); }
    let far = max(air_sphere_far(r, mu, top), 0.0);
    var depth = vec3<f32>(0.0);
    for (var i = 0; i < T_STEPS; i = i + 1) {
        let a = f32(i) / f32(T_STEPS);
        let b = f32(i + 1) / f32(T_STEPS);
        let ta = a * a * far;
        let tb = b * b * far;
        let t = 0.5 * (ta + tb);
        let height = sqrt(r * r + t * t + 2.0 * r * mu * t) - bottom;
        depth += medium_at(height).extinction * (tb - ta);
    }
    textureStore(air_out, vec2<i32>(id.xy), vec4<f32>(exp(-depth), 1.0));
}

var<workgroup> ms_light: array<vec3<f32>, 64>;
var<workgroup> ms_transfer: array<vec3<f32>, 64>;

// The multiple-scattering table (Hillaire's section 5.5): a workgroup a texel (sun cosine,
// height), a thread one of 64 directions; their mean of the once-scattered light and the share
// passed on, summed as a geometric series, is what every further order adds.
@compute @workgroup_size(64, 1, 1)
fn multi_scattering(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let size = textureDimensions(air_out);
    let uv = (vec2<f32>(wg.xy) + 0.5) / vec2<f32>(size);
    let mu_s = clamp(air_texel_to_unit(uv.x, f32(size.x)), 0.0, 1.0) * 2.0 - 1.0;
    let height = clamp(air_texel_to_unit(uv.y, f32(size.y)), 0.0, 1.0);
    let r = air.planet.x + max(height * (air.planet.y - air.planet.x), 0.001);
    let sun = vec3<f32>(sqrt(max(1.0 - mu_s * mu_s, 0.0)), mu_s, 0.0);
    // Direction `li`: eight bands of equal area by eight round.
    let cos_t = 1.0 - 2.0 * (f32(li / 8u) + 0.5) / 8.0;
    let phi = 2.0 * PI * (f32(li % 8u) + 0.5) / 8.0;
    let sin_t = sqrt(max(1.0 - cos_t * cos_t, 0.0));
    let dir = vec3<f32>(sin_t * cos(phi), cos_t, sin_t * sin(phi));
    let origin = vec3<f32>(0.0, r, 0.0);
    let ground = air_ground_hit(r, dir.y);
    let far = ray_end(r, dir.y);
    let dt = far / f32(MS_STEPS);
    var light = vec3<f32>(0.0);
    var transfer = vec3<f32>(0.0);
    var through = vec3<f32>(1.0);
    for (var i = 0; i < MS_STEPS; i = i + 1) {
        let p = origin + dir * ((f32(i) + 0.5) * dt);
        let m = medium_at(length(p) - air.planet.x);
        let ext = max(m.extinction, vec3<f32>(1e-9));
        let step_t = exp(-m.extinction * dt);
        let s = sun_seen_at(p, sun) * m.scattering / (4.0 * PI);
        light += through * (s - s * step_t) / ext;
        transfer += through * (m.scattering - m.scattering * step_t) / ext;
        through *= step_t;
    }
    if (ground >= 0.0) {
        let pg = origin + dir * ground;
        let n = normalize(pg);
        light += through * sun_seen_at(n * air.planet.x, sun) * (air.planet.w / PI) * max(dot(n, sun), 0.0);
    }
    // An even phase over the sphere: each direction a 64th of the mean.
    ms_light[li] = light / 64.0;
    ms_transfer[li] = transfer / 64.0;
    workgroupBarrier();
    if (li == 0u) {
        var l = vec3<f32>(0.0);
        var f = vec3<f32>(0.0);
        for (var k = 0u; k < 64u; k = k + 1u) {
            l += ms_light[k];
            f += ms_transfer[k];
        }
        let psi = l / (vec3<f32>(1.0) - min(f, vec3<f32>(0.99)));
        textureStore(air_out, vec2<i32>(wg.xy), vec4<f32>(psi, 1.0));
    }
}

// The sky-view table: a texel a look from the eye (Hillaire's mapping, common.wgsl's
// air_sky_uv), the sun at its height in the plane x-y, the light gathered along the look to the
// sea or to space.
@compute @workgroup_size(8, 8, 1)
fn sky_view(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(air_out);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let u = clamp(air_texel_to_unit(uv.x, f32(size.x)), 0.0, 1.0);
    let v = clamp(air_texel_to_unit(uv.y, f32(size.y)), 0.0, 1.0);
    let r = air_eye_r();
    let v_horizon = sqrt(max(r * r - air.planet.x * air.planet.x, 0.0));
    let beta = acos(clamp(v_horizon / r, -1.0, 1.0));
    let zenith_horizon = PI - beta;
    var zenith: f32;
    if (v < 0.5) {
        let c = 1.0 - 2.0 * v;
        zenith = zenith_horizon * (1.0 - c * c);
    } else {
        let c = 2.0 * v - 1.0;
        zenith = zenith_horizon + beta * c * c;
    }
    let light_view_cos = -(u * u * 2.0 - 1.0);
    let sin_z = sin(zenith);
    let dir = vec3<f32>(
        sin_z * light_view_cos,
        cos(zenith),
        sin_z * sqrt(max(1.0 - light_view_cos * light_view_cos, 0.0)),
    );
    let s = normalize(air.sun_dir.xyz);
    let sun = vec3<f32>(sqrt(max(1.0 - s.y * s.y, 0.0)), s.y, 0.0);
    var none: Gathered;
    none.light = vec3<f32>(0.0);
    none.through = vec3<f32>(1.0);
    let seen = gather(vec3<f32>(0.0, r, 0.0), dir, sun, 0.0, ray_end(r, dir.y), SKY_STEPS, true, none);
    textureStore(air_out, vec2<i32>(id.xy), vec4<f32>(seen.light, 1.0));
}

// The clouds' view (ADR 0078): a texel a look through the screen at its place, the clouds
// walked along it (`cloud_volume`); their light over `air.sun.w`, as the sky tables hold theirs.
@compute @workgroup_size(8, 8, 1)
fn clouds(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(air_out);
    if (id.x >= size.x || id.y >= size.y) { return; }
    // The screen's pixels that read this texel, filtered: its own and half its neighbours'. No
    // walk where the prepass drew over them all (reverse-Z: the sky is depth 0); at most six a
    // side are looked at, so on a screen much larger than the view a lone pixel may be missed.
    let screen = vec2<f32>(textureDimensions(air_depth));
    let scale = screen / vec2<f32>(size);
    let first = vec2<i32>(floor((vec2<f32>(id.xy) - 0.5) * scale));
    let last = vec2<i32>(ceil((vec2<f32>(id.xy) + 1.5) * scale));
    let gap = max(vec2<i32>(1), (last - first + 5) / 6);
    var open = false;
    for (var y = first.y; y < last.y; y += gap.y) {
        for (var x = first.x; x < last.x; x += gap.x) {
            let p = clamp(vec2<i32>(x, y), vec2<i32>(0), vec2<i32>(screen) - 1);
            open = open || textureLoad(air_depth, p, 0) <= 0.0;
        }
    }
    var seen = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (open) {
        let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
        let far = g.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1e-6, 1.0);
        let dir = normalize(far.xyz / far.w - g.camera_pos.xyz);
        // The angle a texel spans, as `cloud_pixel` a pixel's.
        seen = cloud_volume(dir, 1.4 / f32(size.y), vec2<f32>(id.xy));
    }
    textureStore(air_out, vec2<i32>(id.xy), vec4<f32>(seen.rgb / air.sun.w, seen.a));
}

// The real SH basis, bands 0 to 2, in the order sh_irradiance reads it.
fn sh_basis(n: vec3<f32>) -> array<f32, 9> {
    return array<f32, 9>(
        0.282095,
        0.488603 * n.y,
        0.488603 * n.z,
        0.488603 * n.x,
        1.092548 * n.x * n.y,
        1.092548 * n.y * n.z,
        0.315392 * (3.0 * n.z * n.z - 1.0),
        1.092548 * n.x * n.z,
        0.546274 * (n.x * n.x - n.y * n.y),
    );
}

// The cosine lobe's convolution per band: pi, 2 pi / 3, pi / 4.
fn sh_band(c: u32) -> f32 {
    if (c == 0u) { return PI; }
    if (c < 4u) { return 2.0 * PI / 3.0; }
    return PI / 4.0;
}

var<workgroup> sh_sums: array<vec4<f32>, 576>;
var<workgroup> sh_up: array<vec3<f32>, 64>;

// The sky's irradiance as nine cosine-convolved SH: 512 equal-area directions (16 by 32), 8 a
// thread, of the sky-view table and the night's glow; under the horizon the sea's diffuse light
// (`air_ground`), added once the sky's light on it is known.
@compute @workgroup_size(64, 1, 1)
fn sky_sh(@builtin(local_invocation_index) li: u32) {
    var acc: array<vec4<f32>, 9>;
    var up = vec3<f32>(0.0);
    for (var j = 0u; j < 8u; j = j + 1u) {
        let k = li * 8u + j;
        let z = 1.0 - 2.0 * (f32(k / 32u) + 0.5) / 16.0;
        let phi = 2.0 * PI * (f32(k % 32u) + 0.5) / 32.0;
        let rr = sqrt(max(1.0 - z * z, 0.0));
        let d = vec3<f32>(rr * cos(phi), z, rr * sin(phi));
        let l = air_sky(d) + air_night(d);
        let below = smoothstep(0.0, 0.08, -d.y);
        var basis = sh_basis(d);
        for (var c = 0u; c < 9u; c = c + 1u) {
            acc[c] += vec4<f32>(l * basis[c], below * basis[c]);
        }
        up += l * max(d.y, 0.0);
    }
    for (var c = 0u; c < 9u; c = c + 1u) {
        sh_sums[li * 9u + c] = acc[c];
    }
    sh_up[li] = up;
    workgroupBarrier();
    if (li == 0u) {
        let norm = 4.0 * PI / 512.0;
        var total: array<vec4<f32>, 9>;
        var e_up = vec3<f32>(0.0);
        for (var t = 0u; t < 64u; t = t + 1u) {
            e_up += sh_up[t];
            for (var c = 0u; c < 9u; c = c + 1u) {
                total[c] += sh_sums[t * 9u + c];
            }
        }
        let sun = max(normalize(g.sun_dir.xyz).y, 0.0);
        let ground = air.planet.w / PI * (g.sun_color.rgb * sun + e_up * norm);
        for (var c = 0u; c < 9u; c = c + 1u) {
            let coefficient = (total[c].rgb + ground * total[c].w) * (norm * sh_band(c) * air.eye.y);
            air_sh_out[c] = vec4<f32>(coefficient, 0.0);
        }
    }
}

// The aerial perspective: a thread a column of the frustum (its ray through the screen), its
// slices at view depths growing on the square to `air.volume.z`; each texel the light the air
// scatters toward the eye from the eye to the slice's far side, and its mean transmittance.
@compute @workgroup_size(8, 8, 1)
fn aerial(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(air_out3);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size.xy);
    let ray = air_froxel_ray(uv);
    let r = air_eye_r();
    let origin = vec3<f32>(0.0, r, 0.0);
    let sun = normalize(air.sun_dir.xyz);
    let end = ray_end(r, ray.y);
    var so_far: Gathered;
    so_far.light = vec3<f32>(0.0);
    so_far.through = vec3<f32>(1.0);
    var t0 = 0.0;
    let n = f32(size.z);
    for (var s = 0u; s < size.z; s = s + 1u) {
        let k = f32(s + 1u) / n;
        let t1 = min(air.volume.z * k * k * ray.w * 0.001, end);
        if (t1 > t0) {
            so_far = gather(origin, ray.xyz, sun, t0, t1, AERIAL_STEPS, false, so_far);
            t0 = t1;
        }
        let through = dot(so_far.through, vec3<f32>(1.0 / 3.0));
        textureStore(air_out3, vec3<u32>(id.xy, s), vec4<f32>(so_far.light, through));
    }
}
