// Shared by every Shoal shader: frame globals, the sky, its clouds and the air (ADR 0035).

#import sh

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz, w = time in seconds
    sun_dir: vec4<f32>,         // xyz towards the sun, w = sun angular radius (rad)
    sun_color: vec4<f32>,       // rgb sun radiance scale, w = 1 (0 while capturing a room probe)
    sky_params: vec4<f32>,      // x haze, y sky intensity, z ground albedo, w sky in LAYER_INSIDE
    fog: vec4<f32>,             // x density, y height falloff, z base height, w max opacity
    fill: vec4<f32>,            // rgb a film's light from all round, over the sky's (lux), w `Lighting::bounce`
    soft: vec4<f32>,            // rgb a film's on people alone (lux), w its share on what faces away
    soft_to: vec4<f32>,         // xyz to its middle, w its own cd/m2, as an eye's wet shows it
    cascade_vp: array<mat4x4<f32>, 4>,
    cascade_splits: vec4<f32>,  // view-space far distance of each cascade
    shadow_params: vec4<f32>,   // x 1 / map size, y normal bias (m), z cascade count, w debug
    screen: vec4<f32>,          // x = width, y = height, z = 1/width, w = 1/height
    clouds: vec4<f32>,          // x cover 0..1, y thickest optical depth, z height, w wind (m/s)
    clock: vec4<f32>,           // x = seconds of the match shown, z of them since last frame, w 1 by a film's key
};

@group(0) @binding(0) var<uniform> g: Globals;
// [linear pre-exposure, EV100, -, -], written by automatic exposure on the GPU (ADR 0002).
@group(0) @binding(6) var<storage, read> exposure_state: array<f32, 4>;

fn pre_exposure() -> f32 {
    // A room probe stores absolute luminance; the frame that samples it pre-exposes it.
    return select(exposure_state[0], 1.0, capturing());
}

// Capturing a room probe rather than drawing a frame.
fn capturing() -> bool {
    return g.sun_color.w < 0.5;
}

// Clamped to half-float range: a sun disc caught in a probe would overflow it.
fn hdr_out(c: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(min(c * pre_exposure(), vec3<f32>(60000.0)), 1.0);
}

const PI: f32 = 3.14159265359;

// The sun as foam sends it on, whitened so far when low and when high: by all its gold it was sand.
fn foam_sun(whitens: vec2<f32>) -> vec3<f32> {
    let sun = g.sun_color.rgb;
    let by = mix(whitens.x, whitens.y, smoothstep(0.15, 0.45, normalize(g.sun_dir.xyz).y));
    return mix(sun, vec3<f32>(dot(sun, vec3<f32>(0.2126, 0.7152, 0.0722))), by);
}

// The same every frame so a still view stays still unsmoothed; the passes' 4x4 denoise removes it.
fn bayer4(p: vec2<u32>) -> u32 {
    var m = array<u32, 16>(0u, 8u, 2u, 10u, 12u, 4u, 14u, 6u, 3u, 11u, 1u, 9u, 15u, 7u, 13u, 5u);
    return m[(p.y & 3u) * 4u + (p.x & 3u)];
}

// No sun disc or clouds: the sky-view table (ADR 0035), airglow, and the sea under the horizon.
fn sky_radiance(dir_in: vec3<f32>) -> vec3<f32> {
    let dir = normalize(dir_in);
    // The sky intensity scales the sky's own light; the sea's reads the SH, which holds it already.
    var col = (air_sky(dir) + air_night(dir)) * air.eye.y;
    let below = smoothstep(0.0, 0.08, -dir.y);
    if (below > 0.0) {
        col += air_ground() * below;
    }
    return col;
}

// Near the horizon (where the sky table steps) sky over and sea under mix, so a plate never flips.
fn sky_reflected(dir_in: vec3<f32>, wide: f32) -> vec3<f32> {
    let dir = normalize(dir_in);
    let flat = length(dir.xz);
    if (abs(dir.y) >= wide || flat < 1e-4) {
        return sky_radiance(dir);
    }
    let level = dir.xz * (sqrt(max(1.0 - wide * wide, 0.0)) / flat);
    let over = vec3<f32>(level.x, wide, level.y);
    let under = vec3<f32>(level.x, -wide, level.y);
    return mix(sky_radiance(under), sky_radiance(over), smoothstep(-wide, wide, dir.y));
}

// Kept within SUN_DISC_MOST pre-exposed: a bloom, not a half float's overflow.
fn sun_disk(dir: vec3<f32>) -> vec3<f32> {
    let sun = normalize(g.sun_dir.xyz);
    let cos_t = dot(normalize(dir), sun);
    let r = g.sun_dir.w;
    let edge = smoothstep(cos(r * 1.2), cos(r), cos_t);
    if (edge <= 0.0) { return vec3<f32>(0.0); }
    let x = min(sqrt(max(1.0 - cos_t * cos_t, 0.0)) / r, 1.0);
    let mu = sqrt(max(1.0 - x * x, 0.0));
    // Hillaire's limb darkening, scaled so the disc's mean is its light over its area.
    let limb = pow(vec3<f32>(max(mu, 1e-3)), SUN_LIMB) * (SUN_LIMB + 2.0) * 0.5;
    let l = air_sun_at(g.camera_pos.y) * limb * (edge / (PI * r * r));
    let most = SUN_DISC_MOST / max(pre_exposure(), 1e-20);
    return l * min(1.0, most / max(max(l.r, max(l.g, l.b)), 1e-20));
}

// Wrenninge's multiple-scattering octaves: count, then each one's extinction, share and lobe.
const CLOUD_OCTAVES: i32 = 4;
const CLOUD_MS_EXTINCTION: f32 = 0.25;
const CLOUD_MS_CONTRIBUTION: f32 = 0.55;
const CLOUD_MS_ECCENTRICITY: f32 = 0.5;
const CLOUD_SUN_GAIN: f32 = 1.0;
const CLOUD_SKY_GAIN: f32 = 1.0;
// The long glow on the layer's underside (ADR 0042), and the share the cloud sends back down.
const CLOUD_GLOW_GAIN: f32 = 1.0;
const CLOUD_GLOW_ALBEDO: f32 = 0.8;

// The largest octave's width (m).
const CLOUD_SCALE: f32 = 1700.0;
// How far off the layer has faded to 1/e into the horizon's haze (m).
const CLOUD_HAZE: f32 = 24000.0;
// The layer's depth (m): how far across it the sun's light comes in from the side.
const CLOUD_DEPTH: f32 = 350.0;
// Under this sine of its height the sun crosses more of a cloud, so many times at most.
const CLOUD_SLANT: f32 = 0.6;
const CLOUD_SLANT_MOST: f32 = 5.0;
// By these sines it has set, and lights their bases from under: as much cloud as from overhead.
const CLOUD_SET: vec2<f32> = vec2<f32>(-0.018, 0.018);
// The way the wind carries the layer (and across it, the way its small octaves boil).
const CLOUD_WIND: vec2<f32> = vec2<f32>(0.83, 0.56);

// Integer only, so the same on every GPU.
fn cloud_hash(i: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(i.x) * 0x8da6b343u) ^ (bitcast<u32>(i.y) * 0xd8163841u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

// Quintic between lattice points: no creases on the cloud's slopes.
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

// `foot` a pixel in noise units: octaves under a couple of pixels give their mean, not aliasing.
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

// Nought at a cloud's edge, 1 where its density is whole, more at its thickest; `foot` in m.
fn cloud_mass(xz: vec2<f32>, octaves: u32, foot: f32) -> f32 {
    let t = g.camera_pos.w;
    let p = (xz - CLOUD_WIND * (g.clouds.w * t)) / CLOUD_SCALE;
    let boil = vec2<f32>(-CLOUD_WIND.y, CLOUD_WIND.x) * (t * 0.002);
    var n = cloud_fbm(p, octaves, foot / CLOUD_SCALE, boil);
    // Fields of cloud and clear lanes between them, some ten kilometres across.
    n += (cloud_noise(p * 0.17 + vec2<f32>(5.3, 1.7)) - 0.5) * 0.16;
    // The noise spreads about 0.14 round 0.5: this cut leaves about `cover` of the sky clouded.
    let cut = 0.5 + (0.5 - g.clouds.x) * 0.36;
    return (n - cut + 0.02) / 0.18;
}

fn cloud_density(xz: vec2<f32>, octaves: u32, foot: f32) -> f32 {
    return smoothstep(0.0, 1.0, cloud_mass(xz, octaves, foot));
}

// Henyey-Greenstein phase, per steradian.
fn cloud_hg(cos_t: f32, k: f32) -> f32 {
    let k2 = k * k;
    return (1.0 - k2) / (4.0 * PI * pow(max(1.0 + k2 - 2.0 * k * cos_t, 1e-4), 1.5));
}

// Per sr; the first octave mostly forward (thin cloud's silver lining), each after it weaker.
fn cloud_scattered(tau_sun: f32, cos_t: f32) -> f32 {
    var scattered = 0.0;
    var dim = 1.0;
    var keep = 1.0;
    var lobe = 1.0;
    for (var o = 0; o < CLOUD_OCTAVES; o = o + 1) {
        let phase = 0.75 * cloud_hg(cos_t, 0.65 * lobe) + 0.25 * cloud_hg(cos_t, -0.2 * lobe);
        scattered += keep * phase * exp(-tau_sun * dim);
        dim *= CLOUD_MS_EXTINCTION;
        keep *= CLOUD_MS_CONTRIBUTION;
        lobe *= CLOUD_MS_ECCENTRICITY;
    }
    return scattered;
}

// How much more cloud a low sun crosses: as from overhead, its gold dyed every base tan.
fn cloud_slant(sun_up: f32) -> f32 {
    let slant = clamp(CLOUD_SLANT / max(sun_up, 0.01), 1.0, CLOUD_SLANT_MOST);
    return select(mix(1.0, slant, smoothstep(CLOUD_SET.x, CLOUD_SET.y, sun_up)), 1.0, air.eye.w > 0.5);
}

// A rough mirror's: how fast a cloud's mass grows over the noise's unit, and its least blur, rad.
const CLOUD_EDGE: f32 = 3.5;
const CLOUD_ROUGH: f32 = 0.02;

// Radians a pixel spans through the game's 70 degree lens.
fn cloud_pixel() -> f32 {
    return 1.4 * g.screen.w;
}

// rgb the light to the eye, a how much sky shows through; `blur` radians a pixel.
fn cloud_layer(dir_in: vec3<f32>, blur: f32) -> vec4<f32> {
    let clear = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let dir = normalize(dir_in);
    let rise = g.clouds.z - g.camera_pos.y;
    if (g.clouds.x <= 0.0 || dir.y < 0.01 || rise <= 0.0) { return clear; }
    let dist = rise / dir.y;
    // Far off, the layer fades into the horizon's haze before its clouds shrink under a pixel.
    let fade = exp(-dist / CLOUD_HAZE) * smoothstep(0.01, 0.07, dir.y);
    if (fade < 0.004) { return clear; }
    let hit = g.camera_pos.xz + dir.xz * dist;
    // A grazing look stretches the pixel along the layer.
    let foot = dist * blur / sqrt(dir.y);
    let mass = cloud_mass(hit, 5u, foot);
    // In a rough mirror its edge is as wide as the look is, not as thin as the cloud's own.
    let soft = select(0.0, min(CLOUD_EDGE * foot / CLOUD_SCALE, 1.2), blur > CLOUD_ROUGH);
    if (mass <= -soft) { return clear; }
    let d = max(smoothstep(0.0, 1.0, mass), 0.3 * min(soft, 1.0));

    let sun = normalize(g.sun_dir.xyz);
    let thick = g.clouds.y;
    // The layer sunward shades it too: a low sun lights the sides facing it, not the far ones.
    let across = sun.xz / max(sun.y, 0.12) * CLOUD_DEPTH;
    let d1 = cloud_density(hit + across * 0.5, 3u, 150.0);
    let d2 = cloud_density(hit + across, 3u, 300.0);
    let tau_sun = thick * cloud_slant(sun.y) * (0.4 * d + 0.35 * d1 + 0.25 * d2);
    // The eye looks into its base: a third of the column, more at a slant.
    let tau_view = thick * d * 0.3 * min(1.0 / dir.y, 3.0);
    let edge = select(1.0, smoothstep(-soft, soft, mass), soft > 0.0);
    let alpha = (1.0 - exp(-tau_view)) * edge * fade;

    let cos_t = dot(dir, sun);
    let scattered = cloud_scattered(tau_sun, cos_t);
    // The powder term darkens its thin edges seen away from the sun.
    let powder = mix(1.0 - exp(-2.0 * tau_view), 1.0, 0.5 + 0.5 * cos_t);
    // At the layer's height a low sun crosses more air, and sets a little after it does at sea.
    let sun_light = air_sun_at(g.clouds.z) * CLOUD_SUN_GAIN;
    // The sky lights its underside, less where it is thickest, and whiter for the cloud.
    var sky = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)) / PI;
    sky = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.4) * mix(1.0, 0.45, d);
    var light = sun_light * scattered * powder + sky * CLOUD_SKY_GAIN;
    if (glow_on()) {
        let under = glow_fluence(vec3<f32>(hit.x, g.clouds.z, hit.y));
        light += under * (CLOUD_GLOW_GAIN * CLOUD_GLOW_ALBEDO / PI);
    }
    return vec4<f32>(light * alpha, 1.0 - alpha);
}

// The clouds as the air step walked them: rgb their light, a how much sky shows through.
fn cloud_seen(uv: vec2<f32>) -> vec4<f32> {
    if (g.clouds.x <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let c = textureSampleLevel(air_clouds, air_sampler, uv, 0.0);
    return vec4<f32>(c.rgb * air.sun.w, c.a);
}

// Stars kept within STAR_MOST_WIDE, so a fine mirror breaks one into glints; a rough one has none.
fn sky_with_clouds_rough(dir: vec3<f32>, spread: f32) -> vec3<f32> {
    let c = cloud_layer(dir, 3.0 * cloud_pixel() + spread);
    let mirrored = mix(STAR_MIRRORED, STAR_FILMED_MIRRORED, air.eye.w);
    let held = select(1.0 - smoothstep(STAR_LOST.x, STAR_LOST.y, spread), 1.0, air.eye.w > 0.5);
    var stars = vec3<f32>(0.0);
    if (held > 0.0) { stars = night_stars(dir, cloud_pixel() + spread) * held; }
    if (held < 1.0) { stars += night_haze(dir) * (1.0 - held); }
    return (sky_radiance(dir) + stars * mirrored + aurora(dir)) * c.a + c.rgb;
}

// The clouds' shadow on `p`, large and soft, from the layer's coarse octaves.
fn cloud_sun_shadow(p: vec3<f32>) -> f32 {
    let sun = normalize(g.sun_dir.xyz);
    if (g.clouds.x <= 0.0 || sun.y <= 0.02) { return 1.0; }
    let hit = p.xz + sun.xz * ((g.clouds.z - p.y) / sun.y);
    let d = cloud_density(hit, 3u, 250.0);
    return 1.0 / (1.0 + 0.15 * g.clouds.y * d);
}

fn sh_irradiance(n: vec3<f32>) -> vec3<f32> {
    // Real SH bands 0..2, pre-convolved with the cosine lobe (atmosphere.wgsl, sky_sh).
    return sh_sum(air_sh, n) + g.fill.rgb * (0.7 + 0.3 * n.y);
}

// Over absolute luminance, before pre-exposure: aerial perspective and fog (ADR 0035).
fn apply_fog(col: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return apply_fog_lit(col, world, 1.0);
}

// `sky` dims the air's light: inside a ship a room's air would otherwise outshine her lamps.
fn apply_fog_lit(col: vec3<f32>, world: vec3<f32>, sky: f32) -> vec3<f32> {
    let fog = fog_lit(world, sky);
    return mix(col, fog.rgb, fog.a);
}

// rgb the air's colour, a its opacity; a room probe's face, with no volumes, takes the height fog.
fn fog_lit(world: vec3<f32>, sky: f32) -> vec4<f32> {
    let clip = g.view_proj * vec4<f32>(world, 1.0);
    if (capturing() || clip.w <= 1e-3) { return fog_height(world, sky); }
    let uv = clamp(clip.xy / clip.w * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let between = air_between(uv, clip.w);
    let opacity = clamp(1.0 - between.a, 0.0, 1.0);
    if (opacity < 1e-6) { return vec4<f32>(0.0); }
    return vec4<f32>(between.rgb * (sky / opacity), opacity);
}

// The height fog along the ray, lit by the sky toward the horizon: for room probe faces.
fn fog_height(world: vec3<f32>, sky: f32) -> vec4<f32> {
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

// The air (Hillaire 2020, ADR 0035): lengths in km from the planet's centre under the eye.
struct Air {
    rayleigh: vec4<f32>,    // rgb scattering per km at the sea, w = scale height (km)
    mie: vec4<f32>,         // x scattering, y absorption per km at sea, z scale height, w phase g
    ozone: vec4<f32>,       // rgb absorption per km at its peak, w = the peak's height (km)
    planet: vec4<f32>,      // x ground radius, y top radius, z ozone half-width (km), w sea albedo
    sun: vec4<f32>,         // rgb the sun outside the air, w what the sky tables are over (lux)
    sun_dir: vec4<f32>,     // xyz towards the sun, w = its disc's angular radius
    eye: vec4<f32>,         // x eye height (km), y sky intensity, z star brightness, w 1 as filmed
    moon: vec4<f32>,        // xyz towards the moon, w = its light when full (lux)
    moon_look: vec4<f32>,   // x its angular radius; y how bright the northern lights, z round to them
    volume: vec4<f32>,      // x fog near, y fog far, z aerial perspective far (m), w fog slices
    fog_light: vec4<f32>,   // x fog phase g, y its albedo, z sun gain in it, w the lamps'
    glow_from: vec4<f32>,   // the long glow (ADR 0042): xyz one end, w how near it lights (m)
    glow_to: vec4<f32>,     // xyz its other end, w its gain in the fog
    glow_light: vec4<f32>,  // rgb its candela a metre of its length, w 1 when there is one
};
@group(0) @binding(22) var<uniform> air: Air;
@group(0) @binding(23) var air_transmittance: texture_2d<f32>;
@group(0) @binding(24) var air_sky_view: texture_2d<f32>;
@group(0) @binding(25) var air_aerial: texture_3d<f32>;
@group(0) @binding(26) var air_fog: texture_3d<f32>;
@group(0) @binding(27) var air_sampler: sampler;
@group(0) @binding(28) var<storage, read> air_sh: array<vec4<f32>, 9>;
// Clouds walked by the air step (`cloud_volume`): rgb over `air.sun.w`, a what shows through.
@group(0) @binding(37) var air_clouds: texture_2d<f32>;

// Limb darkening: this power of the limb's cosine, per primary.
const SUN_LIMB: vec3<f32> = vec3<f32>(0.397, 0.503, 0.652);
// The most a pixel of the sun's disc holds, pre-exposed: a bloom, not a half float's overflow.
const SUN_DISC_MOST: f32 = 3000.0;
// How far the air lifts the sun's disc at the horizon, radians (air.rs's AIR_REFRACTION).
const AIR_REFRACTION: f32 = 0.0099;
// Airglow and starlight, nits straight up, six times the true sky's so a deck reads by it.
const NIGHT_SKY_NITS: f32 = 0.0012;
const NIGHT_SKY_REDDENED: f32 = 0.15;
const NIGHT_SKY_FILMED_LOW: f32 = 0.18;
const NIGHT_SKY_FILMED_PAST: f32 = 0.03;
const NIGHT_SKY_TINT: vec3<f32> = vec3<f32>(0.5, 0.86, 1.5);
const AIRGLOW_KM: f32 = 90.0;
// The tables' sizes (atmosphere.rs).
const AIR_T_SIZE: vec2<f32> = vec2<f32>(256.0, 64.0);
const AIR_SKY_SIZE: vec2<f32> = vec2<f32>(192.0, 108.0);
const AIR_MULTI_SIZE: f32 = 32.0;

// A unit coordinate (0 to 1 over a table) inset to the texel centres at its ends, and back.
fn air_unit_to_texel(x: f32, size: f32) -> f32 {
    return 0.5 / size + x * (1.0 - 1.0 / size);
}
fn air_texel_to_unit(u: f32, size: f32) -> f32 {
    return (u - 0.5 / size) / (1.0 - 1.0 / size);
}

// Far root of a ray from radius `r` at zenith cosine `mu` on a sphere of `radius`; -1 if none.
fn air_sphere_far(r: f32, mu: f32, radius: f32) -> f32 {
    let disc = r * r * (mu * mu - 1.0) + radius * radius;
    if (disc < 0.0) { return -1.0; }
    return -r * mu + sqrt(disc);
}

// That ray's near root on the ground, or -1 when it passes over it.
fn air_ground_hit(r: f32, mu: f32) -> f32 {
    let bottom = air.planet.x;
    let disc = r * r * (mu * mu - 1.0) + bottom * bottom;
    if (mu >= 0.0 || disc < 0.0) { return -1.0; }
    return max(-r * mu - sqrt(disc), 0.0);
}

fn air_horizon_mu(r: f32) -> f32 {
    let k = air.planet.x / r;
    return -sqrt(max(1.0 - k * k, 0.0));
}

// Bruneton's mapping (atmosphere.rs's transmittance_unit).
fn air_transmittance_uv(r: f32, mu: f32) -> vec2<f32> {
    let bottom = air.planet.x;
    let top = air.planet.y;
    let h = sqrt(max(top * top - bottom * bottom, 0.0));
    let rho = sqrt(max(r * r - bottom * bottom, 0.0));
    let d = max(-r * mu + sqrt(max(r * r * (mu * mu - 1.0) + top * top, 0.0)), 0.0);
    let d_min = top - r;
    let d_max = rho + h;
    let x_mu = (d - d_min) / max(d_max - d_min, 1e-6);
    let x_r = rho / h;
    return vec2<f32>(air_unit_to_texel(x_mu, AIR_T_SIZE.x), air_unit_to_texel(x_r, AIR_T_SIZE.y));
}

// The share of light that crosses the air from `r` along `mu` (over the horizon) to space.
fn air_t(r: f32, mu: f32) -> vec3<f32> {
    return textureSampleLevel(air_transmittance, air_sampler, air_transmittance_uv(r, mu), 0.0).rgb;
}

fn air_eye_r() -> f32 {
    return air.planet.x + air.eye.x;
}

// Lux; only the disc's share over that height's horizon, lifted AIR_REFRACTION (sun_light).
fn air_sun_at(height_m: f32) -> vec3<f32> {
    let sun = normalize(air.sun_dir.xyz);
    let r = air.planet.x + max(height_m, 0.0) * 0.001;
    let mu_h = air_horizon_mu(r);
    let radius = air.sun_dir.w;
    let over = asin(clamp(sun.y, -1.0, 1.0)) - asin(mu_h) + AIR_REFRACTION;
    let seen = smoothstep(-radius, radius, over);
    if (seen <= 0.0) { return vec3<f32>(0.0); }
    return air.sun.rgb * air_t(r, max(sun.y, mu_h + 1e-4)) * seen;
}

// Hillaire's mapping: rows crowd to the horizon, the lower half under it; columns to the sun.
fn air_sky_uv(ground: bool, cos_zenith: f32, light_view_cos: f32, r: f32) -> vec2<f32> {
    let v_horizon = sqrt(max(r * r - air.planet.x * air.planet.x, 0.0));
    let beta = acos(clamp(v_horizon / r, -1.0, 1.0));
    let zenith_horizon = PI - beta;
    let zenith = acos(clamp(cos_zenith, -1.0, 1.0));
    var v: f32;
    if (!ground) {
        let c = 1.0 - clamp(zenith / zenith_horizon, 0.0, 1.0);
        v = (1.0 - sqrt(c)) * 0.5;
    } else {
        let c = clamp((zenith - zenith_horizon) / max(beta, 1e-6), 0.0, 1.0);
        v = sqrt(c) * 0.5 + 0.5;
    }
    let u = sqrt(clamp(-light_view_cos * 0.5 + 0.5, 0.0, 1.0));
    return vec2<f32>(air_unit_to_texel(u, AIR_SKY_SIZE.x), air_unit_to_texel(v, AIR_SKY_SIZE.y));
}

// The cosine between the azimuths of `dir` and of the sun (1 where either is straight up).
fn air_light_view_cos(dir: vec3<f32>) -> f32 {
    let a = dir.xz;
    let b = air.sun_dir.xz;
    let ab = length(a) * length(b);
    return select(1.0, clamp(dot(a, b) / max(ab, 1e-12), -1.0, 1.0), ab > 1e-6);
}

// Nits, from the sky-view table.
fn air_sky(dir: vec3<f32>) -> vec3<f32> {
    let r = air_eye_r();
    let ground = air_ground_hit(r, dir.y) >= 0.0;
    let uv = air_sky_uv(ground, dir.y, air_light_view_cos(dir), r);
    return textureSampleLevel(air_sky_view, air_sampler, uv, 0.0).rgb * air.sun.w;
}

// The glow's layer seen through longer the lower the look (van Rhijn), dimmed by the air under it.
fn air_night(dir: vec3<f32>) -> vec3<f32> {
    // Past the sea's far edge a film sees the horizon's own sky, no black line.
    let past = air.eye.w > 0.5 && dir.y > -NIGHT_SKY_FILMED_PAST;
    if (dir.y <= 0.0 && !past) { return vec3<f32>(0.0); }
    let up = max(dir.y, 1e-3);
    let k = air.planet.x / (air.planet.x + AIRGLOW_KM);
    let path = inverseSqrt(max(1.0 - k * k * (1.0 - up * up), 1e-4));
    let through = air_t(air_eye_r(), up);
    // Mostly grey: the air's own reddening would lay a dusk along the night's horizon.
    let even = mix(vec3<f32>(through.g), through, NIGHT_SKY_REDDENED);
    // A film's keeps some of its glow down to the sea: no black band lies on the horizon.
    let low = vec3<f32>(pow(max(through.g, 0.0), NIGHT_SKY_FILMED_LOW));
    return NIGHT_SKY_TINT * (NIGHT_SKY_NITS * path) * mix(even, low, air.eye.w);
}

// What the sea under the horizon sends back, diffusely, of the sun and the sky falling on it.
fn air_ground() -> vec3<f32> {
    let sun = max(normalize(g.sun_dir.xyz).y, 0.0);
    return air.planet.w / PI * (g.sun_color.rgb * sun + sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)));
}

// xyz the ray at screen `uv`, w how far along it one metre of view depth reaches.
fn air_froxel_ray(uv: vec2<f32>) -> vec4<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let p = g.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    let dir = normalize(p.xyz / p.w - g.camera_pos.xyz);
    let forward = -vec3<f32>(g.view[0].z, g.view[1].z, g.view[2].z);
    return vec4<f32>(dir, 1.0 / max(dot(dir, forward), 1e-3));
}

// Fog slice boundary (0 to count, continuous) at view depth `z`, and back (as atmosphere.rs).
fn air_fog_slice_of(z: f32) -> f32 {
    let near = air.volume.x;
    if (z < near) { return max(z, 0.0) / near; }
    return 1.0 + (air.volume.w - 1.0) * log(z / near) / log(air.volume.y / near);
}
fn air_fog_slice_depth(k: f32) -> f32 {
    let near = air.volume.x;
    if (k < 1.0) { return max(k, 0.0) * near; }
    return near * pow(air.volume.y / near, (k - 1.0) / (air.volume.w - 1.0));
}

// Texel s holds the air from the eye to boundary s + 1; within slice 0, the share before `k`.
fn air_volume_at(volume: texture_3d<f32>, uv: vec2<f32>, k: f32) -> vec4<f32> {
    let n = f32(textureDimensions(volume).z);
    let w = clamp(k - 0.5, 0.5, n - 0.5) / n;
    let v = textureSampleLevel(volume, air_sampler, vec3<f32>(uv, w), 0.0);
    let f = clamp(k, 0.0, 1.0);
    return vec4<f32>(v.rgb * f, 1.0 - (1.0 - v.a) * f);
}

// rgb its light (nits), a the share it passes; the aerial perspective's light lies behind the fog.
fn air_between(uv: vec2<f32>, z: f32) -> vec4<f32> {
    let n_aerial = f32(textureDimensions(air_aerial).z);
    let aerial = air_volume_at(air_aerial, uv, n_aerial * sqrt(max(z, 0.0) / air.volume.z));
    let fog = air_volume_at(air_fog, uv, air_fog_slice_of(z));
    let fog_light = fog.rgb / max(pre_exposure(), 1e-20);
    return vec4<f32>(aerial.rgb * air.sun.w * fog.a + fog_light, aerial.a * fog.a);
}

// The sky-view table holds the atmosphere along the look already; only the sea's fog is added.
fn sky_fogged(col: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if (capturing()) { return col; }
    let fog = air_volume_at(air_fog, uv, air.volume.w);
    return col * fog.a + fog.rgb / max(pre_exposure(), 1e-20);
}

// Moonlight is sunlight a little reddened by the moon's grey-brown face.
const MOON_TINT: vec3<f32> = vec3<f32>(1.0, 0.95, 0.88);

// Lit on the side toward the sun, so its phase follows where the sun stands.
fn moon_disk(dir_in: vec3<f32>) -> vec3<f32> {
    if (air.moon.w <= 0.0) { return vec3<f32>(0.0); }
    let dir = normalize(dir_in);
    let m = normalize(air.moon.xyz);
    let r = air.moon_look.x;
    let cos_t = dot(dir, m);
    let edge = smoothstep(cos(r * 1.2), cos(r), cos_t);
    if (edge <= 0.0) { return vec3<f32>(0.0); }
    // Lambert's law over a full disc averages 2/3, hence the 1.5.
    let off = (dir - m * cos_t) / r;
    let n = off - m * sqrt(max(1.0 - dot(off, off), 0.0));
    let lit = max(dot(n, normalize(g.sun_dir.xyz)), 0.0) * 1.5;
    let r_eye = air_eye_r();
    let t = air_t(r_eye, max(m.y, air_horizon_mu(r_eye) + 1e-4)) * smoothstep(-0.01, 0.0, m.y);
    return MOON_TINT * (air.moon.w / (PI * r * r) * lit * edge) * t;
}

// A star a cube cell, magnitudes as the real sky's (2.8 times as many each magnitude fainter).
const STAR_CELLS: f32 = 512.0;
const STAR_COUNT: f32 = 9000.0;
const STAR_LIMIT: f32 = 6.5;
// Fainter ones are left to the sky's glow.
const STAR_FAINTEST: f32 = 8.0;
// A magnitude-0 star's light outside the air, lux.
const STAR_LUX_MAG0: f32 = 2.54e-6;
// A star's width (its Gaussian's deviation), pixels; and how much it twinkles.
const STAR_PX: f32 = 0.7;
const STAR_TWINKLE: f32 = 0.35;
// Radians: about half a cell, so the 3 x 3 cells searched hold all of a star.
const STAR_MOST_WIDE: f32 = 0.002;
// How much of the stars a mirror shows (the sea's and the panes', with their Fresnel).
const STAR_MIRRORED: f32 = 1.0;
// How rough a mirror (radians) loses its stars, and has none: kept sharp, each was a white pixel.
const STAR_LOST: vec2<f32> = vec2<f32>(0.15, 0.25);
// On a film (ADR 0368) the faint stars come up nearer the bright, whiter, unreddened by the air.
const STAR_FILMED_SPAN: f32 = 0.9;
const STAR_FILMED_FINE: f32 = 0.7;
const STAR_FILMED_TINT: vec3<f32> = vec3<f32>(0.88, 1.0, 1.25);
const STAR_FILMED_WAY: f32 = 4.0;
const STAR_FILMED_MIRRORED: f32 = 0.2;
// The Milky Way at its brightest away from its bulge, nits; and its pole, in the world.
const MILKY_WAY_NITS: f32 = 0.0003;
const MILKY_WAY_POLE: vec3<f32> = vec3<f32>(0.36, 0.55, -0.75);

// Faces +x, -x, +y, -y, +z, -z; `uv` -1 to 1.
fn star_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let s = select(-1.0, 1.0, (face & 1u) == 0u);
    switch (face / 2u) {
        case 0u: { return normalize(vec3<f32>(s, uv.y, uv.x)); }
        case 1u: { return normalize(vec3<f32>(uv.x, s, uv.y)); }
        default: { return normalize(vec3<f32>(uv.x, uv.y, s)); }
    }
}

// Mostly white to yellow, a few red giants and hot blue ones; at unit luminance.
fn star_tint(h: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(1.0, 0.70, 0.46), vec3<f32>(1.0, 0.92, 0.82), smoothstep(0.0, 0.2, h));
    c = mix(c, vec3<f32>(1.0, 1.0, 1.0), smoothstep(0.35, 0.65, h));
    c = mix(c, vec3<f32>(0.76, 0.85, 1.0), smoothstep(0.75, 1.0, h));
    return c / dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Longitude and latitude (rad) from its plane.
fn galactic(dir: vec3<f32>) -> vec2<f32> {
    let pole = normalize(MILKY_WAY_POLE);
    let east = normalize(cross(pole, vec3<f32>(0.0, 1.0, 0.0)));
    let north = cross(east, pole);
    return vec2<f32>(atan2(dot(dir, north), dot(dir, east)), asin(clamp(dot(dir, pole), -1.0, 1.0)));
}

fn milky_way(dir: vec3<f32>) -> vec3<f32> {
    let at = galactic(dir);
    let l = at.x;
    let b = at.y;
    let band = exp(-b * b / (2.0 * 0.13 * 0.13));
    let bulge = 1.0 + 2.0 * exp(-l * l / 0.5) * exp(-b * b / (2.0 * 0.22 * 0.22));
    let clouds = cloud_fbm(vec2<f32>(l * 5.0, b * 10.0) + vec2<f32>(3.1, 0.7), 4u, 0.0, vec2<f32>(0.0));
    let lanes = smoothstep(0.42, 0.62, cloud_fbm(vec2<f32>(l * 9.0, b * 24.0) + vec2<f32>(11.7, 5.3), 4u, 0.0, vec2<f32>(0.0)));
    let light = band * bulge * (0.3 + 1.4 * clouds) * (1.0 - 0.6 * lanes * band);
    return vec3<f32>(0.96, 0.96, 1.0) * (MILKY_WAY_NITS * light);
}

// Faint stars, of sizes fixed on the sky: grain that follows a zoom smears to lines.
fn milky_specks(at: vec2<f32>, pixel: f32) -> f32 {
    let size = log2(max(pixel * 1.4, 1e-4));
    let fine = cloud_hash(vec2<i32>(floor(at / exp2(floor(size)))));
    let coarse = cloud_hash(vec2<i32>(floor(at / exp2(floor(size) + 1.0))));
    return mix(pow(fine, 9.0), pow(coarse, 9.0), fract(size));
}

// The same as a long exposure has it: a warm heart, dust drawn out, stars too faint to tell apart.
fn milky_way_filmed(dir: vec3<f32>, pixel: f32) -> vec3<f32> {
    let at = galactic(dir);
    let l = at.x;
    let b = at.y;
    let still = vec2<f32>(0.0);
    let warp = cloud_fbm(vec2<f32>(l * 3.0, b * 5.0) + vec2<f32>(1.7, 9.2), 3u, 0.0, still) - 0.5;
    let frays = cloud_fbm(vec2<f32>(l * 9.0, b * 15.0) + vec2<f32>(7.3, 2.9), 4u, pixel * 15.0, still) - 0.5;
    let clouds = cloud_fbm(vec2<f32>(l * 7.0 + warp * 2.4, b * 15.0 - warp) + vec2<f32>(3.1, 0.7), 7u, pixel * 15.0, still);
    // Its dust lies in lanes along it, frayed to threads: cut out by a noise alone it is holes in it.
    let drawn = vec2<f32>(l * 4.5 - warp * 1.2 + frays * 0.9, b * 19.0 + warp * 5.0 + frays * 1.6);
    let lane = cloud_fbm(drawn + vec2<f32>(11.7, 5.3), 7u, pixel * 19.0, still);
    let spun = vec2<f32>(l * 13.0 + warp * 3.0 + frays * 2.2, b * 46.0 + warp * 6.0 + frays * 3.0);
    let threads = 1.0 - abs(2.0 * cloud_fbm(spun + vec2<f32>(4.1, 8.8), 6u, pixel * 46.0, still) - 1.0);
    let off = b - 0.018 * sin(l * 2.3 + 0.6) - 0.05 * warp;
    let rift = exp(-off * off / (2.0 * 0.05 * 0.05));
    let wide = exp(-b * b / (2.0 * 0.21 * 0.21));
    let core = exp(-b * b / (2.0 * 0.085 * 0.085));
    let heart = exp(-l * l / 0.7) * exp(-b * b / (2.0 * 0.16 * 0.16));
    let dust = smoothstep(0.45, 0.72, 0.72 * lane + 0.28 * threads + 0.10 * rift);
    let lanes = dust * (0.06 * wide + 0.34 * core + 0.60 * rift);
    let lit = (0.42 * wide + 0.58 * core) * (1.0 + 2.2 * heart) * (0.26 + 2.6 * clouds * clouds);
    let speck = milky_specks(vec2<f32>(l, b), pixel);
    let tint = mix(vec3<f32>(0.74, 0.9, 1.22), vec3<f32>(1.06, 0.96, 0.88), clamp(heart + 0.5 * lanes, 0.0, 1.0));
    return tint * (MILKY_WAY_NITS * lit * (1.0 - 0.80 * lanes) * (0.75 + 2.5 * speck));
}

fn night_stars(dir_in: vec3<f32>, pixel: f32) -> vec3<f32> {
    let shown = air.eye.z;
    let filmed = air.eye.w;
    let dir = normalize(dir_in);
    if (shown <= 0.0 || dir.y < -0.02) { return vec3<f32>(0.0); }
    let a = abs(dir);
    var face: u32;
    var uv: vec2<f32>;
    if (a.x >= a.y && a.x >= a.z) {
        face = select(1u, 0u, dir.x > 0.0);
        uv = dir.zy / a.x;
    } else if (a.y >= a.z) {
        face = select(3u, 2u, dir.y > 0.0);
        uv = dir.xz / a.y;
    } else {
        face = select(5u, 4u, dir.z > 0.0);
        uv = dir.xy / a.z;
    }
    let base = floor((uv * 0.5 + 0.5) * STAR_CELLS);
    let sigma = clamp(pixel * STAR_PX * mix(1.0, STAR_FILMED_FINE, filmed), 1e-5, STAR_MOST_WIDE);
    let cells = 6.0 * STAR_CELLS * STAR_CELLS;
    var light = vec3<f32>(0.0);
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let c = base + vec2<f32>(f32(dx), f32(dy));
            if (any(c < vec2<f32>(0.0)) || any(c >= vec2<f32>(STAR_CELLS))) { continue; }
            let id = vec2<i32>(c) + vec2<i32>(i32(face) * 600, 0);
            // As many cells hold a star brighter than m as the sky has.
            let h = cloud_hash(id);
            let m = max(STAR_LIMIT + log(max(h, 1e-9) * cells / STAR_COUNT) / (0.45 * log(10.0)), -1.5);
            if (m > STAR_FAINTEST) { continue; }
            let jitter = vec2<f32>(cloud_hash(id + vec2<i32>(4099, 0)), cloud_hash(id + vec2<i32>(0, 4099)));
            let s = star_dir(face, (c + 0.15 + 0.7 * jitter) / STAR_CELLS * 2.0 - 1.0);
            let d = length(dir - s);
            if (d > 4.0 * sigma) { continue; }
            let kind = cloud_hash(id + vec2<i32>(4099, 4099));
            let twinkle = 1.0 + STAR_TWINKLE * (1.0 - max(s.y, 0.0))
                * (cloud_noise(vec2<f32>(g.clock.x * 6.0, kind * 997.0)) * 2.0 - 1.0);
            let e = STAR_LUX_MAG0 * pow(10.0, -0.4 * m * mix(1.0, STAR_FILMED_SPAN, filmed)) * twinkle;
            let tint = mix(star_tint(kind), STAR_FILMED_TINT, 0.65 * filmed);
            light += tint * (e * exp(-d * d / (2.0 * sigma * sigma)) / (2.0 * PI * sigma * sigma));
        }
    }
    let r = air_eye_r();
    let through = air_t(r, max(dir.y, air_horizon_mu(r) + 1e-4));
    if (filmed > 0.0) {
        let clear = vec3<f32>(pow(max(through.g, 0.0), 0.7));
        // Under the northern lights the Milky Way is all but drowned.
        let way = STAR_FILMED_WAY * (1.0 - 0.8 * min(air.moon_look.y, 1.0));
        return (light + milky_way_filmed(dir, pixel) * way) * shown * mix(through, clear, filmed);
    }
    return (light + milky_way(dir)) * shown * through;
}

// The Milky Way alone, for a mirror too rough to hold a star.
fn night_haze(dir_in: vec3<f32>) -> vec3<f32> {
    let dir = normalize(dir_in);
    if (air.eye.z <= 0.0 || dir.y < -0.02) { return vec3<f32>(0.0); }
    let r = air_eye_r();
    return milky_way(dir) * air.eye.z * air_t(r, max(dir.y, air_horizon_mu(r) + 1e-4));
}

// Northern lights whose arc stands under the horizon: how far round they reach, radians.
const AURORA_WIDE: f32 = 1.15;
// How high their glow and its veil fall by e, radians; and how bright at the sea's edge, nits.
const AURORA_GLOW: f32 = 0.055;
const AURORA_VEIL: f32 = 0.16;
const AURORA_NITS: f32 = 0.0060;
// Oxygen's green, all but drained of it to sit in a night of blues, and nitrogen's violet over it.
const AURORA_LOW: vec3<f32> = vec3<f32>(0.50, 0.90, 1.0);
const AURORA_HIGH: vec3<f32> = vec3<f32>(0.50, 0.55, 1.0);

// Its curtains: how many, how far each strays along itself, its hem's height in radians.
const AURORA_SHEETS: i32 = 3;
const AURORA_STRAYS: f32 = 1.9;
const AURORA_HEM: vec3<f32> = vec3<f32>(0.020, 0.026, 0.018);
// Rays stand up in fans, where a slow noise is over these; between them a curtain hangs even.
const AURORA_FANS: vec2<f32> = vec2<f32>(0.40, 0.74);
const AURORA_EVEN: f32 = 0.36;

// A curtain turns back on itself: bright where one looks along it. A sharp hem reads as hills.
fn aurora_sheets(turn: f32, high: f32, t: f32) -> f32 {
    var light = 0.0;
    for (var k = 0; k < AURORA_SHEETS; k++) {
        let n = f32(k);
        let lane = 17.3 * n + 4.7;
        let at = turn * (2.3 + 0.8 * n) * (1.0 + 0.3 * high) + t * (0.016 - 0.011 * n);
        let bends = cloud_noise(vec2<f32>(at, lane));
        let beside = cloud_noise(vec2<f32>(at + 0.05, lane));
        let s = at + AURORA_STRAYS * bends;
        let along = abs(1.0 + AURORA_STRAYS * (beside - bends) / 0.05);
        let sways = cloud_noise(vec2<f32>(s * 1.9, lane + 2.0));
        let hem = AURORA_HEM.x + AURORA_HEM.y * n + AURORA_HEM.z * sways;
        // Finer rays than these read as banding.
        let drawn = 0.66 * cloud_noise(vec2<f32>(s * 4.0 + t * 0.03, lane + 4.0))
            + 0.34 * cloud_noise(vec2<f32>(s * 9.0 - t * 0.05, lane + 5.0));
        let fans = smoothstep(AURORA_FANS.x, AURORA_FANS.y, cloud_noise(vec2<f32>(s * 1.5 + t * 0.02, lane + 8.0)));
        let rays = mix(AURORA_EVEN, drawn, fans);
        let over = high - hem;
        let tall = 0.022 + 0.17 * rays * rays;
        let falls = smoothstep(-0.035, 0.035, over) * exp(-max(over, 0.0) / tall);
        light += falls * (0.25 + 0.95 * rays) / (0.45 + along);
    }
    return light;
}

fn aurora(dir_in: vec3<f32>) -> vec3<f32> {
    let much = air.moon_look.y;
    let dir = normalize(dir_in);
    if (much <= 0.0 || dir.y < -0.02) { return vec3<f32>(0.0); }
    let t = g.clock.x;
    var turn = atan2(dir.z, dir.x) - air.moon_look.z;
    turn -= 2.0 * PI * round(turn / (2.0 * PI));
    let side = turn / AURORA_WIDE;
    let span = exp(-side * side * side * side) * exp(-0.8 * side * side);
    let high = asin(clamp(dir.y, 0.0, 1.0));
    let patches = 0.35 + 0.65 * cloud_noise(vec2<f32>(turn * 3.1 + t * 0.017, 6.6));
    let folds = cloud_noise(vec2<f32>(turn * 11.0 + t * 0.03, 1.3));
    let glow = exp(-high / AURORA_GLOW) * (0.75 + 0.25 * folds) + 0.3 * exp(-high / AURORA_VEIL);
    let streamer = 0.62 * aurora_sheets(turn, high, t);
    let tint = mix(AURORA_LOW, AURORA_HIGH, smoothstep(0.07, 0.30, high));
    let r = air_eye_r();
    let through = air_t(r, max(dir.y, air_horizon_mu(r) + 1e-4));
    return tint * (AURORA_NITS * (glow + streamer) * patches * span * much * pow(max(through.g, 0.0), 0.25));
}

// The long glow (ADR 0042): a line of light, candela a metre every way; off where its w is 0.
fn glow_on() -> bool {
    return air.glow_light.w > 0.5;
}

// Lux: each metre's candela over its distance squared, summed along the line in closed form.
fn glow_fluence(p: vec3<f32>) -> vec3<f32> {
    let a = air.glow_from.xyz;
    let ab = air.glow_to.xyz - a;
    let len = max(length(ab), 1e-3);
    let along = ab / len;
    let ap = p - a;
    let t = dot(ap, along);
    let near = air.glow_from.w;
    let d = sqrt(max(dot(ap, ap) - t * t, 0.0) + near * near);
    return air.glow_light.rgb * ((atan((len - t) / d) + atan(t / d)) / d);
}

fn glow_nearest(p: vec3<f32>) -> vec3<f32> {
    let a = air.glow_from.xyz;
    let ab = air.glow_to.xyz - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return a + ab * t;
}
