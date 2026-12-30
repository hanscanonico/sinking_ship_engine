// A window's glass, opaque on a wall, the view beyond kept as the eye adapts (ADR 0034).

#import common
#import material
#import mirror

// The kind in Material.see_absorb.w (lib.rs's `Surface::packed`).
const SEE_WINDOW: f32 = 3.0;

// As the ocean's `sea_level` and `OceanSettings` defaults.
const WINDOW_SEA_LEVEL: f32 = 0.0;
const WINDOW_SEA_DEEP: vec3<f32> = vec3<f32>(0.008, 0.035, 0.05);
const WINDOW_SEA_SCATTER: vec3<f32> = vec3<f32>(0.05, 0.32, 0.30);
// Seen far off: its own roughness and its waves too fine to draw.
const WINDOW_SEA_ROUGH: f32 = 0.12;
// Metres; past it the horizon's haze.
const WINDOW_SEA_FARTHEST: f32 = 30000.0;
// Under the sea's face: share of the sky's light sent back near it, and its dimming per metre.
const WINDOW_UNDER: f32 = 0.06;
const WINDOW_UNDER_FADE: f32 = 0.12;
// Metres.
const WINDOW_WAVE_LENGTH: f32 = 0.09;
const WINDOW_F0: f32 = 0.04;
// Where no picture is ever drawn (Low): a bare sea in it belied the open door beside it.
const WINDOW_HAZED: f32 = 0.85;
// The room behind a lit pane, metres from the pane's middle; its panels' and its lamps' pitch.
const ROOM_DEEP: f32 = 3.6;
const ROOM_HIGH: f32 = 1.05;
const ROOM_LOW: f32 = -1.45;
const ROOM_DADO: f32 = -0.42;
const ROOM_PANEL: f32 = 1.3;
const ROOM_LAMPS: f32 = 2.6;
// Of all it shows of itself, so that a pane gives the light it is told to.
const ROOM_MEAN: vec3<f32> = vec3<f32>(0.96, 0.85, 0.71);

fn window_kind() -> bool {
    return HAS_WINDOW && mat.see_absorb.w > SEE_WINDOW - 0.5;
}

// Lagarde's rough Schlick, F0 0.02, as the ocean's.
fn window_sea(origin: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    let height = max(origin.y - WINDOW_SEA_LEVEL, 0.05);
    let far = min(height / max(-d.y, 1e-5), WINDOW_SEA_FARTHEST);
    let at = origin + d * far;
    let alpha2 = WINDOW_SEA_ROUGH * WINDOW_SEA_ROUGH;
    let nv = -d.y;
    var r = vec3<f32>(d.x, nv, d.z);
    r.y = sqrt(r.y * r.y + 0.25 * alpha2);
    let nv_seen = min(sqrt(nv * nv + 0.25 * alpha2), 1.0);
    let fresnel = 0.02 + (max(1.0 - WINDOW_SEA_ROUGH, 0.02) - 0.02) * pow(saturate(1.0 - nv_seen), 5.0);
    let mirrored = sky_with_clouds_rough(normalize(r), WINDOW_SEA_ROUGH);
    let sky_irr = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0));
    let sun_up = max(normalize(g.sun_dir.xyz).y, 0.0);
    let turbid = 0.2 * (1.0 - nv) * (1.0 - nv);
    let tint = mix(WINDOW_SEA_DEEP, WINDOW_SEA_SCATTER * 0.3, turbid);
    let body = tint * (sky_irr / PI + g.sun_color.rgb * (sun_up * 0.47 / PI) * cloud_sun_shadow(at));
    return apply_fog(mix(body, mirrored, fresnel), at);
}

// Sky over the horizon, sea under it; under the sea's face its dim green, brighter looking up.
fn window_outside(origin: vec3<f32>, d: vec3<f32>, sun: bool) -> vec3<f32> {
    let deep = WINDOW_SEA_LEVEL - origin.y;
    if (deep > 0.0) {
        // Sun and sky mixed light the water nearly white: the sky's blue alone left no green in it.
        let day = dot(sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)), vec3<f32>(0.2126, 0.7152, 0.0722));
        let up = 0.35 + 0.65 * clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
        return WINDOW_SEA_SCATTER * (day / PI * WINDOW_UNDER * up * exp(-WINDOW_UNDER_FADE * deep));
    }
    if (d.y < 0.0) {
        return window_sea(origin, d);
    }
    var sky = sky_radiance(d);
    if (sun) { sky += sun_disk(d); }
    let clouds = cloud_layer(d, cloud_pixel());
    return sky * clouds.a + clouds.rgb;
}

// Blurred toward the sky's irradiance as the face roughens, as pbr.wgsl's sky.
fn window_mirrored(world: vec3<f32>, r: vec3<f32>, rough: f32) -> vec3<f32> {
    let sharp = window_outside(world, r, false);
    return mix(sharp, sh_irradiance(r) / PI, smoothstep(0.1, 0.8, rough));
}

// `n` into the room; absolute luminance, not yet kept.
fn window_through(world: vec3<f32>, v: vec3<f32>, n: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let through = mat.see_absorb.rgb;
    if (all(through <= vec3<f32>(0.0))) { return vec3<f32>(0.0); }
    // The waves of old glass turn the view.
    let along = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.9);
    let e1 = normalize(cross(n, along));
    let e2 = cross(n, e1);
    let p = uv / WINDOW_WAVE_LENGTH;
    let wave = vec2<f32>(cloud_noise(p), cloud_noise(p + vec2<f32>(17.3, 5.1))) - 0.5;
    let d = normalize(-v + (e1 * wave.x + e2 * wave.y) * (2.0 * mat.see_scatter.z));
    // Her decks and all on them (ADR 0564); with no picture, or under the sea, the sky and sea alone.
    let dry = world.y > WINDOW_SEA_LEVEL;
    var beyond = vec4<f32>(0.0);
    if (dry) { beyond = open_air_seen(world, n, d); }
    var seen = beyond.rgb;
    if (beyond.a < 0.5) { seen = window_outside(world, d, true); }
    // The salt on its outer face, lit by the day it faces: under the sea it is washed off.
    if (dry) {
        let day = sh_irradiance(-n) / PI;
        if (beyond.a < 0.5) { seen = mix(seen, day, WINDOW_HAZED * mirrors.now.y); }
        seen += day * mat.see_scatter.w;
    }
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let mirrored = WINDOW_F0 + (1.0 - WINDOW_F0) * pow(saturate(1.0 - nv), 5.0);
    return seen * through * (1.0 - mirrored);
}

// What is on a room's far wall: panelled to the dado, a pilaster and a lamp at their pitch over it.
fn room_wall(at: vec2<f32>) -> vec3<f32> {
    let along = abs(fract(at.x / ROOM_PANEL) - 0.5);
    let edge = 1.0 - 0.28 * smoothstep(0.44, 0.47, along) * (1.0 - smoothstep(0.49, 0.50, along));
    let plaster = vec3<f32>(1.0, 0.93, 0.82);
    let panels = vec3<f32>(0.27, 0.16, 0.11);
    let bare = mix(panels, plaster, smoothstep(ROOM_DADO - 0.02, ROOM_DADO + 0.02, at.y)) * edge;
    let to_lamp = vec2<f32>((fract(at.x / ROOM_LAMPS + 0.25) - 0.5) * ROOM_LAMPS, at.y - 0.30);
    let r2 = dot(to_lamp, to_lamp);
    return bare + vec3<f32>(1.0, 0.86, 0.66) * (5.5 * exp(-r2 / 0.0072) + 0.8 * exp(-r2 / 0.36));
}

// The share of a pane's glow at a place on it; `uv` metres from its middle, v down from 1.
fn window_lit(v: vec3<f32>, n: vec3<f32>, t: vec3<f32>, uv: vec2<f32>, texel: vec2<f32>) -> vec3<f32> {
    let coarse = smoothstep(0.015, 0.06, max(texel.x, texel.y));
    if (coarse >= 1.0) { return vec3<f32>(1.0); }
    let up = cross(n, t);
    let across = vec2<f32>(dot(v, t), dot(v, up)) / -max(dot(v, n), 0.05);
    let at = vec2<f32>(uv.x, 1.0 - uv.y);

    var seen = room_wall(at + across * ROOM_DEEP);
    let high = (ROOM_HIGH - at.y) / max(across.y, 1e-4);
    let low = (ROOM_LOW - at.y) / min(across.y, -1e-4);
    if (across.y > 0.0 && high < ROOM_DEEP) {
        let beam = abs(fract(high / ROOM_PANEL) - 0.5);
        seen = vec3<f32>(1.1, 1.02, 0.9) * (1.0 - 0.3 * smoothstep(0.42, 0.46, beam));
    } else if (across.y < 0.0 && low < ROOM_DEEP) {
        seen = vec3<f32>(0.20, 0.08, 0.06);
    }

    // Tied back a little under the middle, they meet over it.
    let hung = at + across * 0.06;
    let over = clamp((hung.y + 0.05) / 0.35, 0.0, 1.0);
    let under = clamp((-0.05 - hung.y) / 0.25, 0.0, 1.0);
    let open = 0.205 - 0.115 * pow(over, 1.4) - 0.03 * under;
    let soft = 0.005 + texel.x;
    let drawn = smoothstep(open - soft, open + soft, abs(hung.x));
    let fold = 0.5 + 0.5 * sin(abs(hung.x) * 150.0 + 6.0 * hung.y);
    let cloth = vec3<f32>(0.76, 0.50, 0.30) * mix(0.55, 1.0, mix(fold, 0.5, coarse));
    return mix(mix(seen, cloth, drawn) / ROOM_MEAN, vec3<f32>(1.0), coarse);
}

// Kept to the knee, over it `keep` of its stops; probes too, so mirrored windows match.
fn window_kept(c: vec3<f32>) -> vec3<f32> {
    let knee = mat.see_scatter.x;
    let keep = mat.see_scatter.y;
    let exposure = max(exposure_state[0], 1e-30);
    let y = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) * exposure;
    if (knee <= 0.0 || keep >= 1.0 || y <= knee) { return c; }
    let kept = knee * pow(y / knee, keep);
    return c * (kept / y);
}
