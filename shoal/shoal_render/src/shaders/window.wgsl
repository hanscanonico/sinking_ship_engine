// A window's glass (ADR 0034, `Window` in lib.rs), appended to pbr.wgsl (`pbr_source`); `mat`
// is its material. Drawn opaque on a wall with no hole cut behind it. In the open air it
// mirrors the open air as it is; inside a ship it mirrors the room (pbr.wgsl's probe) and shows
// through it what lies beyond along the view, as far as the eye sees: the sky with its sun and
// clouds, the sea under the horizon, or the dim green under the sea's face. The view is the
// frame's light at the match's clock, as the sky's: it darkens with the dusk by itself, and
// tilts in the frame as she heels. An eye whose exposure is set for a dim room sees the day
// through the glass many stops over white; the view is kept as the eye looking at it adapts:
// to `knee` as it is, and over it to `keep` of its stops.

// The kind in Material.see_absorb.w (lib.rs's `Surface::packed`).
const SEE_WINDOW: f32 = 3.0;

// The height of the sea's mean face (the ocean's `sea_level`), and its colours as the ocean's
// defaults (`OceanSettings`): its deep body and what it scatters near its face.
const WINDOW_SEA_LEVEL: f32 = 0.0;
const WINDOW_SEA_DEEP: vec3<f32> = vec3<f32>(0.008, 0.035, 0.05);
const WINDOW_SEA_SCATTER: vec3<f32> = vec3<f32>(0.05, 0.32, 0.30);
// The sea's roughness as the eye sees it far off: its own and its waves too fine to draw.
const WINDOW_SEA_ROUGH: f32 = 0.12;
// How far off the sea is taken at most, metres: past it the horizon's haze.
const WINDOW_SEA_FARTHEST: f32 = 30000.0;
// Under the sea's face: the share of the sky's light the water sends back near its face, and
// how fast it dims with depth, per metre.
const WINDOW_UNDER: f32 = 0.06;
const WINDOW_UNDER_FADE: f32 = 0.12;
// How wide the old glass's waves are, metres.
const WINDOW_WAVE_LENGTH: f32 = 0.09;
// What the glass reflects head on.
const WINDOW_F0: f32 = 0.04;

fn window_kind() -> bool {
    return mat.see_absorb.w > SEE_WINDOW - 0.5;
}

// The sea's light along `d` (looking down) from `origin`, a point over it: its mirror of the
// sky and its clouds (Lagarde's rough Schlick, F0 0.02, as the ocean's), its deep body lit by
// the sky and the sun, and the haze over it on the way from the eye.
fn window_sea(origin: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    let height = max(origin.y - WINDOW_SEA_LEVEL, 0.05);
    let far = min(height / max(-d.y, 1e-5), WINDOW_SEA_FARTHEST);
    let at = origin + d * far;
    let alpha2 = WINDOW_SEA_ROUGH * WINDOW_SEA_ROUGH;
    let nv = -d.y;
    var r = vec3<f32>(d.x, nv, d.z);
    r.y = sqrt(r.y * r.y + 0.25 * alpha2);
    let nv_seen = min(sqrt(nv * nv + 0.25 * alpha2), 1.0);
    let fresnel = 0.02 + (max(1.0 - WINDOW_SEA_ROUGH, 0.02) - 0.02) * pow(1.0 - nv_seen, 5.0);
    let mirrored = sky_with_clouds_rough(normalize(r), WINDOW_SEA_ROUGH);
    let sky_irr = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0));
    let sun_up = max(normalize(g.sun_dir.xyz).y, 0.0);
    let turbid = 0.2 * (1.0 - nv) * (1.0 - nv);
    let tint = mix(WINDOW_SEA_DEEP, WINDOW_SEA_SCATTER * 0.3, turbid);
    let body = tint * (sky_irr / PI + g.sun_color.rgb * (sun_up * 0.47 / PI) * cloud_sun_shadow(at));
    return apply_fog(mix(body, mirrored, fresnel), at);
}

// What the eye sees along `d` from `origin` in the open air: the sky and its clouds (its sun
// with them where `sun`) over the horizon, the sea under it; under the sea's face the water's
// dim green, brighter looking up.
fn window_outside(origin: vec3<f32>, d: vec3<f32>, sun: bool) -> vec3<f32> {
    let deep = WINDOW_SEA_LEVEL - origin.y;
    if (deep > 0.0) {
        let sky_irr = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0));
        let up = 0.35 + 0.65 * clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
        return WINDOW_SEA_SCATTER * sky_irr / PI * (WINDOW_UNDER * up * exp(-WINDOW_UNDER_FADE * deep));
    }
    if (d.y < 0.0) {
        return window_sea(origin, d);
    }
    var sky = sky_radiance(d);
    if (sun) { sky += sun_disk(d); }
    let clouds = cloud_layer(d, cloud_pixel());
    return sky * clouds.a + clouds.rgb;
}

// What a window's glass at `world` mirrors in the open air along `r`, a face so rough: the open
// air as it is, blurred toward the sky's irradiance as the face roughens (pbr.wgsl's sky).
fn window_mirrored(world: vec3<f32>, r: vec3<f32>, rough: f32) -> vec3<f32> {
    let sharp = window_outside(world, r, false);
    return mix(sharp, sh_irradiance(r) / PI, smoothstep(0.1, 0.8, rough));
}

// The view through a window's glass at `world`, the eye's way `v` (toward the eye), the glass's
// normal `n` (into the room) and its place on its paint `uv`: what lies beyond as far as the eye
// sees, turned a little by the glass's waves, the salt on it lit by the day, through `through`
// of the glass less what its faces mirror away. Absolute luminance, not yet kept.
fn window_through(world: vec3<f32>, v: vec3<f32>, n: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let through = mat.see_absorb.rgb;
    if (all(through <= vec3<f32>(0.0))) { return vec3<f32>(0.0); }
    // Two axes along the glass, and the waves of old glass turning the view along them.
    let along = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.9);
    let e1 = normalize(cross(n, along));
    let e2 = cross(n, e1);
    let p = uv / WINDOW_WAVE_LENGTH;
    let wave = vec2<f32>(cloud_noise(p), cloud_noise(p + vec2<f32>(17.3, 5.1))) - 0.5;
    let d = normalize(-v + (e1 * wave.x + e2 * wave.y) * (2.0 * mat.see_scatter.z));
    var seen = window_outside(world, d, true);
    // The salt on its outer face, lit by the day it faces.
    seen += sh_irradiance(-n) / PI * mat.see_scatter.w;
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let mirrored = WINDOW_F0 + (1.0 - WINDOW_F0) * pow(1.0 - nv, 5.0);
    return seen * through * (1.0 - mirrored);
}

// The view through kept as the eye adapted to it sees it: its luminance pre-exposed by the
// frame's exposure kept as it is up to the knee, and over it only `keep` of its stops, its hue
// kept. A room probe's capture keeps it by the frame's exposure too, so the window mirrored in
// the room is the one the eye sees. Absolute luminance in and out.
fn window_kept(c: vec3<f32>) -> vec3<f32> {
    let knee = mat.see_scatter.x;
    let keep = mat.see_scatter.y;
    let exposure = max(exposure_state[0], 1e-30);
    let y = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) * exposure;
    if (knee <= 0.0 || keep >= 1.0 || y <= knee) { return c; }
    let kept = knee * pow(y / knee, keep);
    return c * (kept / y);
}
