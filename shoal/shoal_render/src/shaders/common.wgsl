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
    return mix(col, fog_col, opacity);
}
