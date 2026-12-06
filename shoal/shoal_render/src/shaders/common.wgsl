// Shared by every Shoal shader: frame globals and the analytic sky.

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz, w = time in seconds
    sun_dir: vec4<f32>,         // xyz towards the sun, w = sun angular radius (rad)
    sun_color: vec4<f32>,       // rgb radiance scale of the sun, w = 1 (0 while capturing a room probe)
    sky_params: vec4<f32>,      // x = turbidity-ish haze, y = sky intensity, z = ground albedo, w = how much sky reaches LAYER_INSIDE
    fog: vec4<f32>,             // x = density, y = height falloff, z = fog base height, w = max opacity
    sh: array<vec4<f32>, 9>,    // diffuse irradiance as 9 RGB spherical-harmonic coefficients
    cascade_vp: array<mat4x4<f32>, 4>,
    cascade_splits: vec4<f32>,  // view-space far distance of each cascade
    shadow_params: vec4<f32>,   // x = 1/shadow map size, y = normal bias (m), z = cascade count, w = debug
    screen: vec4<f32>,          // x = width, y = height, z = 1/width, w = 1/height
    clouds: vec4<f32>,          // x = cover (0 none, 1 overcast), y = optical thickness of the thickest, z = layer height (m), w = wind (m/s)
    clock: vec4<f32>,           // x = seconds of the match shown (its ticks' clock, not the wall's)
};

@group(0) @binding(0) var<uniform> g: Globals;
// [linear pre-exposure, EV100, -, -] (ADR 0002), written by automatic exposure on the GPU.
@group(0) @binding(6) var<storage, read> exposure_state: array<f32, 4>;

// What every pass writing the HDR target multiplies its luminance by.
fn pre_exposure() -> f32 {
    // A room probe stores absolute luminance; the frame that samples it pre-exposes it.
    return select(exposure_state[0], 1.0, capturing());
}

// Whether this pass captures a room probe rather than drawing a frame.
fn capturing() -> bool {
    return g.sun_color.w < 0.5;
}

// What an HDR writer outputs: pre-exposed and kept inside half-float range (a sun disc
// caught in a probe would otherwise overflow it).
fn hdr_out(c: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(min(c * pre_exposure(), vec3<f32>(60000.0)), 1.0);
}

const PI: f32 = 3.14159265359;

// A cheap, smooth physically-flavoured sky: Rayleigh-ish blue gradient, Mie glow
// around the sun, warm horizon at low sun, darker ground hemisphere.
fn sky_radiance(dir_in: vec3<f32>) -> vec3<f32> {
    let dir = normalize(dir_in);
    let sun = normalize(g.sun_dir.xyz);
    let haze = g.sky_params.x;
    let intensity = g.sky_params.y;
    let sun_h = sun.y;
    let up = max(dir.y, 0.0);
    let cos_t = dot(dir, sun);

    // Day-to-dusk palette driven by the sun's height.
    let day = smoothstep(-0.05, 0.35, sun_h);
    let zenith = mix(vec3<f32>(0.05, 0.07, 0.16), vec3<f32>(0.16, 0.34, 0.75), day);
    let horizon = mix(vec3<f32>(0.85, 0.42, 0.22), vec3<f32>(0.62, 0.74, 0.88), day);
    let horizon_mix = pow(1.0 - up, 4.0 + 4.0 * (1.0 - haze));
    var col = mix(zenith, horizon, horizon_mix);

    // Rayleigh phase brightening opposite and towards the sun.
    let rayleigh = 0.75 * (1.0 + cos_t * cos_t);
    col = col * (0.6 + 0.4 * rayleigh);

    // Mie forward scattering glow (Henyey-Greenstein).
    let gm = 0.76;
    let mie = (1.0 - gm * gm) / pow(1.0 + gm * gm - 2.0 * gm * cos_t, 1.5) / (4.0 * PI);
    let sun_tint = mix(vec3<f32>(1.0, 0.55, 0.3), vec3<f32>(1.0, 0.95, 0.88), day);
    col = col + sun_tint * mie * (0.15 + haze * 0.5);

    // Below the horizon: the sea/ground reflects a dim version of the sky.
    if (dir.y < 0.0) {
        let below = mix(horizon, zenith, 0.5) * g.sky_params.z;
        col = mix(col, below, smoothstep(0.0, 0.08, -dir.y));
    }
    // Night floor so nothing is pitch black.
    col = col * max(smoothstep(-0.25, 0.1, sun_h), 0.04);
    return col * intensity;
}

fn sun_disk(dir: vec3<f32>) -> vec3<f32> {
    let sun = normalize(g.sun_dir.xyz);
    let cos_t = dot(normalize(dir), sun);
    let r = g.sun_dir.w;
    let edge = smoothstep(cos(r * 1.2), cos(r), cos_t);
    return g.sun_color.rgb * edge * 40.0;
}

// The cloud layer: fair-weather cumulus and stratocumulus on a flat layer `g.clouds.z` metres
// up. One ray-plane hit per pixel; its density a value-noise fbm cut by the cover; lit by the
// sun through what lies toward it (Beer for the single scattering, a diffuse transmission for
// the multiple, a powder term) and by the sky above it. A function of the match clock only, so
// a shot is the same at the same moment. `sky_radiance` stays cloudless: the fog's inscatter
// and the SH irradiance see the clear sky (a cloud's mean light is about the sky's it hides).

// The width of the layer's largest octave, metres.
const CLOUD_SCALE: f32 = 1700.0;
// How far off the layer has faded to 1/e into the horizon's haze, metres.
const CLOUD_HAZE: f32 = 24000.0;
// How deep the layer is, metres: how far across it the sun's light comes in from the side.
const CLOUD_DEPTH: f32 = 350.0;
// The way the wind carries the layer (and across it, the way its small octaves boil).
const CLOUD_WIND: vec2<f32> = vec2<f32>(0.83, 0.56);

// A hash of a lattice point to [0, 1): integer only, the same on every GPU.
fn cloud_hash(i: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(i.x) * 0x8da6b343u) ^ (bitcast<u32>(i.y) * 0xd8163841u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

// Value noise in [0, 1], quintic between lattice points (no creases on the cloud's slopes).
fn cloud_noise(p: vec2<f32>) -> f32 {
    let fl = floor(p);
    let i = vec2<i32>(fl);
    let f = p - fl;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = cloud_hash(i);
    let b = cloud_hash(i + vec2<i32>(1, 0));
    let c = cloud_hash(i + vec2<i32>(0, 1));
    let d = cloud_hash(i + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// `octaves` of value noise, each half the last and turned, in [0, 1]. `foot` is a pixel's
// footprint in the noise's units: an octave finer than a couple of pixels gives its mean
// instead of aliasing at grazing angles. `boil` shifts each smaller octave a little further.
fn cloud_fbm(p_in: vec2<f32>, octaves: u32, foot: f32, boil: vec2<f32>) -> f32 {
    // Twice the size and turned 37 degrees, so no two octaves share a lattice.
    let turn = mat2x2<f32>(1.6, 1.2, -1.2, 1.6);
    var p = p_in;
    var amp = 0.5;
    var freq = 1.0;
    var sum = 0.0;
    var total = 0.0;
    for (var o = 0u; o < octaves; o = o + 1u) {
        let keep = 1.0 - smoothstep(0.25, 0.5, foot * freq);
        if (keep > 0.0) {
            sum += amp * mix(0.5, cloud_noise(p), keep);
        } else {
            sum += amp * 0.5;
        }
        total += amp;
        p = turn * p + boil;
        freq *= 2.0;
        amp *= 0.5;
    }
    return sum / total;
}

// How dense the layer is at a point of it (world xz), 0 clear to 1 its thickest; `foot` the
// footprint (m) the density is averaged over.
fn cloud_density(xz: vec2<f32>, octaves: u32, foot: f32) -> f32 {
    let t = g.camera_pos.w;
    let p = (xz - CLOUD_WIND * (g.clouds.w * t)) / CLOUD_SCALE;
    let boil = vec2<f32>(-CLOUD_WIND.y, CLOUD_WIND.x) * (t * 0.002);
    var n = cloud_fbm(p, octaves, foot / CLOUD_SCALE, boil);
    // Fields of cloud and clear lanes between them, some ten kilometres across.
    n += (cloud_noise(p * 0.17 + vec2<f32>(5.3, 1.7)) - 0.5) * 0.16;
    // The noise spreads about 0.14 round 0.5: this cut leaves about `cover` of the sky under
    // cloud (a little more under its thin edges, a little less under its thick), soft over
    // about one spread.
    let cut = 0.5 + (0.5 - g.clouds.x) * 0.36;
    return smoothstep(cut - 0.02, cut + 0.16, n);
}

// Henyey-Greenstein phase, per steradian, for an asymmetry `k`.
fn cloud_hg(cos_t: f32, k: f32) -> f32 {
    let k2 = k * k;
    return (1.0 - k2) / (4.0 * PI * pow(max(1.0 + k2 - 2.0 * k * cos_t, 1e-4), 1.5));
}

// The angle one pixel spans, radians (the 70 degree lens the game sees through).
fn cloud_pixel() -> f32 {
    return 1.4 * g.screen.w;
}

// The cloud layer seen from the eye along `dir`: rgb the light it sends to the eye, a how much
// of the sky behind shows through. `blur` is the angle a pixel spans, radians.
fn cloud_layer(dir_in: vec3<f32>, blur: f32) -> vec4<f32> {
    let clear = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let dir = normalize(dir_in);
    let rise = g.clouds.z - g.camera_pos.y;
    // Nothing below the horizon, and nothing seen from above the layer.
    if (g.clouds.x <= 0.0 || dir.y < 0.01 || rise <= 0.0) { return clear; }
    let dist = rise / dir.y;
    // Far off, the layer fades into the horizon's haze before its clouds shrink under a pixel.
    let fade = exp(-dist / CLOUD_HAZE) * smoothstep(0.01, 0.07, dir.y);
    if (fade < 0.004) { return clear; }
    let hit = g.camera_pos.xz + dir.xz * dist;
    // A grazing look stretches the pixel along the layer.
    let d = cloud_density(hit, 5u, dist * blur / sqrt(dir.y));
    if (d <= 0.0) { return clear; }

    let sun = normalize(g.sun_dir.xyz);
    let thick = g.clouds.y;
    // What lies between this patch and the sun: itself, and the layer toward the sun (the low
    // sun comes in from the side, so the sides facing it are lit and the far sides are not).
    let across = sun.xz / max(sun.y, 0.12) * CLOUD_DEPTH;
    let d1 = cloud_density(hit + across * 0.5, 3u, 150.0);
    let d2 = cloud_density(hit + across, 3u, 300.0);
    let tau_sun = thick * (0.4 * d + 0.35 * d1 + 0.25 * d2);
    // The eye looks into its base: a third of the column, more at a slant.
    let tau_view = thick * d * 0.3 * min(1.0 / dir.y, 3.0);
    let alpha = (1.0 - exp(-tau_view)) * fade;

    let cos_t = dot(dir, sun);
    // Single scattering, mostly forward: the silver lining of thin cloud round the sun.
    let phase = 0.75 * cloud_hg(cos_t, 0.65) + 0.25 * cloud_hg(cos_t, -0.2);
    let single = phase * exp(-tau_sun);
    // Multiple scattering: a cloud passes on much more of the sun than Beer says, diffusely,
    // less as it thickens; the powder term darkens its thin edges seen away from the sun.
    let powder = mix(1.0 - exp(-2.0 * tau_view), 1.0, 0.5 + 0.5 * cos_t);
    let multi = (0.7 * max(sun.y, 0.0) + 0.08) / PI / (1.0 + 0.15 * tau_sun) * powder;
    // The sky above lights its underside, less where it is thickest, and whiter for the cloud.
    var sky = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)) / PI;
    sky = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.4) * mix(1.0, 0.45, d);
    let light = g.sun_color.rgb * (single + multi) * 0.9 + sky;
    return vec4<f32>(light * alpha, 1.0 - alpha);
}

// The sky behind everything with its clouds in front, for what sees the sky by reflection (the
// sea): its clouds a little blurred, as a rippled mirror shows them.
fn sky_with_clouds(dir: vec3<f32>) -> vec3<f32> {
    return sky_with_clouds_rough(dir, 0.0);
}

// The sky and its clouds as a rough mirror sees them: its slopes spread the reflected rays about
// `spread` radians, so the clouds in it are as blurred as that, not drawn sharp.
fn sky_with_clouds_rough(dir: vec3<f32>, spread: f32) -> vec3<f32> {
    let c = cloud_layer(dir, 3.0 * cloud_pixel() + spread);
    return sky_radiance(dir) * c.a + c.rgb;
}

// How much of the sun reaches `p` (world, under the layer) past the clouds: their shadow, large
// and soft, from the layer's coarse octaves where the ray to the sun crosses it.
fn cloud_sun_shadow(p: vec3<f32>) -> f32 {
    let sun = normalize(g.sun_dir.xyz);
    if (g.clouds.x <= 0.0 || sun.y <= 0.02) { return 1.0; }
    let hit = p.xz + sun.xz * ((g.clouds.z - p.y) / sun.y);
    let d = cloud_density(hit, 3u, 250.0);
    return 1.0 / (1.0 + 0.15 * g.clouds.y * d);
}

fn sh_irradiance(n: vec3<f32>) -> vec3<f32> {
    // Standard real SH basis (band 0..2), coefficients pre-convolved with the cosine lobe.
    let c = g.sh;
    var r = c[0].rgb * 0.282095;
    r += c[1].rgb * 0.488603 * n.y;
    r += c[2].rgb * 0.488603 * n.z;
    r += c[3].rgb * 0.488603 * n.x;
    r += c[4].rgb * 1.092548 * n.x * n.y;
    r += c[5].rgb * 1.092548 * n.y * n.z;
    r += c[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0);
    r += c[7].rgb * 1.092548 * n.x * n.z;
    r += c[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    return max(r, vec3<f32>(0.0));
}

// Exponential height fog, applied in HDR. Returns (inscatter colour, transmittance).
fn apply_fog(col: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return apply_fog_lit(col, world, 1.0);
}

// Height fog whose inscatter is the sky's light times `sky`: inside a ship (LAYER_INSIDE) the
// sky barely reaches the air of her rooms (Lighting::inside_sky), and neither does its glow in
// the haze, or a room's few metres of air would outshine her lamps.
fn apply_fog_lit(col: vec3<f32>, world: vec3<f32>, sky: f32) -> vec3<f32> {
    let fog = fog_lit(world, sky);
    return mix(col, fog.rgb, fog.a);
}

// The height fog between the eye and `world`, its inscatter the sky's light times `sky`: rgb
// the colour it lays over what is there, a how much of it (its opacity).
fn fog_lit(world: vec3<f32>, sky: f32) -> vec4<f32> {
    let cam = g.camera_pos.xyz;
    let d = world - cam;
    let dist = length(d);
    let density = g.fog.x;
    let falloff = max(g.fog.y, 1e-4);
    let h0 = cam.y - g.fog.z;
    let dy = d.y;
    var integral: f32;
    if (abs(dy) > 1e-3) {
        integral = density * exp(-falloff * h0) * (1.0 - exp(-falloff * dy)) / (falloff * dy) * dist;
    } else {
        integral = density * exp(-falloff * h0) * dist;
    }
    let opacity = min(1.0 - exp(-max(integral, 0.0)), g.fog.w);
    let view_dir = d / max(dist, 1e-4);
    let fog_col = sky_radiance(vec3<f32>(view_dir.x, max(view_dir.y, 0.02) * 0.3, view_dir.z)) * sky;
    return vec4<f32>(fog_col, opacity);
}
