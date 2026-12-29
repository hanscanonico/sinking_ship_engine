// Material models for people (ADR 0039, `Shading` in shading.rs): skin, hair, cloth and eyes.

#import common
#import lit

// As material.wgsl's: false where every material is standard.
override HAS_SHADING: bool = true;

const SHADE_STANDARD: u32 = 0u;
const SHADE_SKIN: u32 = 1u;
const SHADE_HAIR: u32 = 2u;
const SHADE_CLOTH: u32 = 3u;
const SHADE_EYE: u32 = 4u;

// Penner's pre-integrated skin fitted: ((n.l + w) / (1 + w))^(1 + w), after HDRP's skin profile.
const SKIN_WRAP: vec3<f32> = vec3<f32>(0.34, 0.2, 0.15);
const SKIN_SPREAD_RADIUS: f32 = 0.008;
const SKIN_THIN_SPREAD: f32 = 0.8;
const SKIN_SPREAD_LEAST: f32 = 0.2;
// Penner's penumbra: shadow share s lets s^SKIN_PENUMBRA through, so red bleeds into its edge.
const SKIN_PENUMBRA: vec3<f32> = vec3<f32>(0.78, 0.93, 1.0);
// The most that curve may gain on s: deeper in shadow than a penumbra goes, it would glow red.
const SKIN_PENUMBRA_MOST: f32 = 1.6;
// Metres: a shadow's edge on skin is spread as far by the light scattered under it.
const SKIN_SHADOW_SOFT: f32 = 0.02;
// k = exp(-thickness / SKIN_THIN_METRES) lets k^SKIN_THROUGH_POWER through: ears, hardly fingers.
const SKIN_THIN_METRES: f32 = 0.01;
const SKIN_THROUGH_POWER: vec3<f32> = vec3<f32>(2.5, 5.0, 7.5);
const SKIN_THROUGH: f32 = 0.4;
const SKIN_THROUGH_WRAP: f32 = 0.3;
// Metres: the shadow looked up past a thin part's far face, or toward the light for wrapped light.
const SKIN_THROUGH_PUSH: f32 = 0.005;
const SHADE_WRAP_LIFT: f32 = 0.02;
// Skin wraps less, and from farther out a collar near it would shade nothing.
const SKIN_WRAP_LIFT: f32 = 0.005;
// Past some 4 cm none comes through.
const SKIN_THROUGH_LEAST: f32 = 0.02;
// Two GGX lobes; the sharp one (an oily film) small, as HDRP's skin is mostly sheen, not shine.
const SKIN_F0: f32 = 0.028;
const SKIN_SHARP_ROUGH: f32 = 0.4;
const SKIN_BROAD_ROUGH: f32 = 0.6;
const SKIN_SHARP_SHARE: f32 = 0.2;
// Under water's film the sharp one is as smooth as that, and most of its shine.
const SKIN_WET_ROUGH: f32 = 0.17;
const SKIN_WET_SHARE: f32 = 0.8;
// Pores: cells across the texture, their lean, faded by a pixel's span in cells (no shimmer).
const SKIN_PORE_CELLS: f32 = 2400.0;
const SKIN_PORE_SLOPE: f32 = 0.12;
const SKIN_PORE_FADE: vec2<f32> = vec2<f32>(0.25, 0.6);

// Hair: Kajiya-Kay with Scheuermann's shifted highlights, a white one and one in the hair's colour.
const HAIR_PRIMARY: f32 = 0.035;
const HAIR_PRIMARY_EXP: f32 = 110.0;
const HAIR_PRIMARY_SHIFT: f32 = -0.08;
const HAIR_SECONDARY: f32 = 0.11;
const HAIR_SECONDARY_EXP: f32 = 22.0;
const HAIR_SECONDARY_SHIFT: f32 = 0.12;
const HAIR_WRAP: f32 = 0.35;
// How far a strand's tone moves its highlight along the head.
const HAIR_STRAND_SHIFT: f32 = 0.35;
const HAIR_ROOT_DARK: f32 = 0.35;
const HAIR_ENV_ROUGH: f32 = 0.55;
const HAIR_F0: f32 = 0.046;
// Of the sky's gloss, what a strand of no tone takes, and what its tone's square adds to that.
const HAIR_ENV_TONES: vec2<f32> = vec2<f32>(0.25, 2.4);
const HAIR_DITHER: f32 = 0.2;
// Soaked: times its white highlight's light, times how narrow both are, and its sky's roughness.
const HAIR_WET_SHINES: f32 = 2.0;
const HAIR_WET_NARROWS: f32 = 3.2;
const HAIR_WET_ROUGH: f32 = 0.34;
// The tones between which a soaked strand glints: were they all to, red hair in a flash was grey.
const HAIR_WET_GLINTS: vec2<f32> = vec2<f32>(0.45, 0.95);
// The gloss a soaked cloth keeps at least: dry wool has none.
const CLOTH_WET: f32 = 0.55;

// Eyes: a wet cornea; the limbal ring's width is a share of the iris's radius.
const EYE_CORNEA_ROUGH: f32 = 0.11;
const EYE_F0: f32 = 0.025;
const EYE_WET: f32 = 1.0;
const EYE_LIMBUS_WIDTH: f32 = 0.12;
// How far at its rim the iris leans in, a bowl, and the cornea over it out.
const EYE_BOWL: f32 = 1.1;
const EYE_BULGE: f32 = 0.4;

// As pbr.wgsl's SPEC_AA_VARIANCE and SPEC_AA_MAX.
const SHADE_AA_VARIANCE: f32 = 0.15915494;
const SHADE_AA_MAX: f32 = 0.18;

struct ShadeState {
    kind: u32,
    // The material's `shading` and `shading_more`.
    p: vec4<f32>,
    q: vec4<f32>,
    // Skin: how its normal turns a pixel aside and a pixel down, and a way's share of each (dual).
    turns_x: vec3<f32>,
    turns_y: vec3<f32>,
    share_x: vec3<f32>,
    share_y: vec3<f32>,
    // Skin: how thin it is (0 thick .. 1).
    thin: f32,
    // Hair: along the strand (world), and how near the root (1 at it); an eye: its iris's normal.
    strand: vec3<f32>,
    root: f32,
    // Widened roughness: skin's sharp and broad, an eye's cornea (a), hair's sky (a).
    lobe_a: f32,
    lobe_b: f32,
    ring: f32,
    // Hair: this strand's brightness in its texture.
    strand_tone: f32,
    // Skin and hair: how much water lies on it here (0..1).
    wet: f32,
};
var<private> shade: ShadeState;

fn shade_widen(rough: f32, variance: f32) -> f32 {
    let a = rough * rough;
    let a2 = clamp(a * a + min(2.0 * variance, SHADE_AA_MAX), 0.0, 1.0);
    return sqrt(sqrt(a2));
}

fn shade_hash(c: vec2<i32>) -> f32 {
    var x = (bitcast<u32>(c.x) * 1597334677u) ^ (bitcast<u32>(c.y) * 3812015801u);
    x = (x ^ (x >> 16u)) * 2246822519u;
    x = (x ^ (x >> 13u)) * 3266489917u;
    x = x ^ (x >> 16u);
    return f32(x >> 8u) / 16777216.0;
}

// The gradient of value noise, per cell (Quilez's derivatives).
fn shade_noise_slope(p: vec2<f32>) -> vec2<f32> {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = shade_hash(i);
    let b = shade_hash(i + vec2<i32>(1, 0));
    let c = shade_hash(i + vec2<i32>(0, 1));
    let d = shade_hash(i + vec2<i32>(1, 1));
    let k = a - b - c + d;
    return du * vec2<f32>(b - a + k * u.y, c - a + k * u.x);
}

// Off the middle of the nearer of the map's two irises, in its radii; v runs down the face.
fn eye_off(uv0: vec2<f32>, p: vec4<f32>, q: vec4<f32>) -> vec2<f32> {
    let one = uv0 - p.yz;
    let other = uv0 - vec2<f32>(p.w, q.x);
    return select(other, one, dot(one, one) < dot(other, other)) / max(q.y, 1e-4);
}

// Which way the picture's u and v go over a face, from how both change a pixel over (Schüler).
fn along_uv(dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>, n: vec3<f32>) -> mat2x3<f32> {
    let across_y = cross(dpy, n);
    let across_x = cross(n, dpx);
    return mat2x3<f32>(across_y * dux.x + across_x * duy.x, across_y * dux.y + across_x * duy.y);
}

// Call where the whole quad runs (derivatives); `p` uniform, so a standard material pays nothing.
fn shade_begin(
    p: vec4<f32>, q: vec4<f32>, uv_xform: vec4<f32>, n: vec3<f32>, geo: vec3<f32>,
    tangent: vec4<f32>, world: vec3<f32>, uv: vec2<f32>, wet: f32,
) -> vec3<f32> {
    if (!HAS_SHADING || u32(p.x + 0.5) == SHADE_STANDARD) {
        return n;
    }
    shade.wet = wet;
    let scale = select(uv_xform.xy, vec2<f32>(1e-6), abs(uv_xform.xy) < vec2<f32>(1e-6));
    let uv0 = (uv - uv_xform.zw) / scale;
    let dpx = dpdx(world);
    let dpy = dpdy(world);
    let dgx = dpdx(geo);
    let dgy = dpdy(geo);
    let dux = dpdx(uv0);
    let duy = dpdy(uv0);
    let dnx = dpdx(n);
    let dny = dpdy(n);
    let variance = SHADE_AA_VARIANCE * (dot(dnx, dnx) + dot(dny, dny));
    shade.kind = u32(p.x + 0.5);
    shade.p = p;
    shade.q = q;
    if (shade.kind == SHADE_SKIN) {
        let facet = cross(dpx, dpy);
        let area2 = max(dot(facet, facet), 1e-30);
        shade.turns_x = dgx;
        shade.turns_y = dgy;
        shade.share_x = cross(dpy, facet) / area2;
        shade.share_y = cross(facet, dpx) / area2;
        shade.thin = select(0.0, clamp(tangent.w - 2.0, 0.0, 1.0), tangent.w > 1.5);
        shade.lobe_a = shade_widen(mix(SKIN_SHARP_ROUGH, SKIN_WET_ROUGH, wet), variance);
        shade.lobe_b = shade_widen(SKIN_BROAD_ROUGH, variance);
        // Pores on the texture's own axes (Schüler's cotangent frame): no tangent needed.
        let span = max(length(dux), length(duy)) * SKIN_PORE_CELLS;
        let fade = 1.0 - smoothstep(SKIN_PORE_FADE.x, SKIN_PORE_FADE.y, span);
        if (fade <= 0.0) {
            return n;
        }
        let at = uv0 * SKIN_PORE_CELLS;
        let slope = shade_noise_slope(at) + 0.5 * shade_noise_slope(at * 2.17 + vec2<f32>(31.7, 11.3));
        let ways = along_uv(dpx, dpy, dux, duy, n);
        let tu = ways[0];
        let tv = ways[1];
        let unit = inverseSqrt(max(max(dot(tu, tu), dot(tv, tv)), 1e-30));
        return normalize(n - (tu * slope.x + tv * slope.y) * (unit * SKIN_PORE_SLOPE * fade));
    }
    if (shade.kind == SHADE_HAIR) {
        let combed = tangent.w > 1.5;
        var t = tangent.xyz - n * dot(n, tangent.xyz);
        if (!combed || dot(t, t) < 1e-8) {
            // Uncombed: the strand runs down the surface.
            t = vec3<f32>(0.0, -1.0, 0.0) + n * n.y;
        }
        if (dot(t, t) < 1e-8) {
            t = cross(n, vec3<f32>(1.0, 0.0, 0.0));
        }
        shade.strand = normalize(t);
        shade.root = select(0.0, clamp(tangent.w - 2.0, 0.0, 1.0), combed);
        shade.lobe_a = shade_widen(mix(HAIR_ENV_ROUGH, HAIR_WET_ROUGH, wet), variance);
        return n;
    }
    if (shade.kind == SHADE_EYE) {
        let off = eye_off(uv0, p, q);
        let d = length(off);
        let e = (d - 1.0) / EYE_LIMBUS_WIDTH;
        shade.ring = clamp(q.z, 0.0, 1.0) * exp(-e * e);
        shade.lobe_a = shade_widen(EYE_CORNEA_ROUGH, variance);
        let ways = along_uv(dpx, dpy, dux, duy, n);
        let tu = ways[0];
        let tv = ways[1];
        let way = (tu * off.x + tv * off.y) * sign(dot(dpx, cross(dpy, n)));
        let out = way * (min(d, 1.0) * inverseSqrt(max(dot(way, way), 1e-30)));
        shade.strand = normalize(n - out * (EYE_BOWL * (1.0 - smoothstep(0.9, 1.0, d))));
        return normalize(n + out * (EYE_BULGE * (1.0 - smoothstep(0.94, 1.12, d))));
    }
    return n;
}

// Strands lit each on its own: a highlight broken by them, not a band of plastic.
fn shade_strand(texel: vec3<f32>) {
    shade.strand_tone = clamp(dot(texel, vec3<f32>(0.333)), 0.0, 1.0);
}

// How far light spreads under skin (0..1), by how it curves toward it: along a ridge none is near.
fn skin_spread(geo: vec3<f32>, l: vec3<f32>) -> f32 {
    let t = l - geo * dot(geo, l);
    let turn = shade.turns_x * dot(t, shade.share_x) + shade.turns_y * dot(t, shade.share_y);
    let curvature = length(turn) * inverseSqrt(max(dot(t, t), 1e-4));
    return clamp(
        max(SKIN_SPREAD_LEAST, max(curvature * SKIN_SPREAD_RADIUS, shade.thin * SKIN_THIN_SPREAD)),
        0.0, 1.0,
    );
}

// Of skin's shine, its sharp lobe's share.
fn skin_sharp() -> f32 {
    return mix(SKIN_SHARP_SHARE, SKIN_WET_SHARE, shade.wet);
}

// The roughness the sky's gloss is drawn at.
fn shade_roughness(rough: f32) -> f32 {
    if (shade.kind == SHADE_SKIN) {
        return mix(shade.lobe_b, shade.lobe_a, skin_sharp());
    }
    if (shade.kind == SHADE_HAIR || shade.kind == SHADE_EYE) {
        return shade.lobe_a;
    }
    return rough;
}

fn shade_albedo(albedo: vec3<f32>) -> vec3<f32> {
    if (shade.kind == SHADE_HAIR) {
        return albedo * (1.0 - HAIR_ROOT_DARK * shade.root * shade.root);
    }
    if (shade.kind == SHADE_EYE) {
        return albedo * (1.0 - shade.ring);
    }
    return albedo;
}

fn shade_f0(f0: vec3<f32>) -> vec3<f32> {
    if (shade.kind == SHADE_SKIN) {
        return vec3<f32>(SKIN_F0);
    }
    if (shade.kind == SHADE_HAIR) {
        return vec3<f32>(HAIR_F0);
    }
    if (shade.kind == SHADE_EYE) {
        return vec3<f32>(EYE_F0);
    }
    return f0;
}

// How far below zero n.l a light still reaches: wrapped past the terminator, or through skin.
fn shade_reach() -> f32 {
    if (shade.kind == SHADE_SKIN) {
        return -1.0;
    }
    if (shade.kind == SHADE_HAIR) {
        return -HAIR_WRAP;
    }
    if (shade.kind == SHADE_CLOTH) {
        return -shade.q.x;
    }
    return 0.0;
}

fn shade_wraps() -> bool {
    return shade_reach() < 0.0;
}

// A face turned from a light that the model still lights (wrapped, or through thin skin).
fn shade_turned(geo: vec3<f32>, l: vec3<f32>) -> bool {
    return shade_wraps() && dot(geo, l) < 0.0;
}

fn shade_thin_through(geo: vec3<f32>, l: vec3<f32>) -> bool {
    return shade.kind == SHADE_SKIN && shade.thin > SKIN_THROUGH_LEAST && dot(geo, l) < 0.0;
}

// Looked up past a thin part's far face, or lifted toward the light: the part never shadows itself.
fn shade_shadow_from(world: vec3<f32>, geo: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    if (shade_thin_through(geo, l)) {
        let thickness = -log(max(shade.thin, 1e-4)) * SKIN_THIN_METRES;
        return world - geo * (thickness + SKIN_THROUGH_PUSH);
    }
    if (shade_turned(geo, l)) {
        return world + l * select(SHADE_WRAP_LIFT, SKIN_WRAP_LIFT, shade.kind == SHADE_SKIN);
    }
    return world;
}

fn shade_shadow_normal(geo: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    return select(geo, -geo, shade_thin_through(geo, l));
}

// The cosine to a light at which a face the light wraps round takes the whole of a contact shadow.
const CONTACT_FACES: f32 = 0.2;

// None for a turned face: the part itself would cast it, wherever its folds lean to the light.
fn shade_contact(contact: f32, geo: vec3<f32>, l: vec3<f32>) -> f32 {
    if (!shade_wraps()) { return contact; }
    return mix(1.0, contact, smoothstep(0.0, CONTACT_FACES, dot(geo, l)));
}

// Skin's wrap is its own edge (none); hair's and cloth's moved out to where their wrap ends.
fn shade_terminator(geo_nl: f32) -> f32 {
    if (shade.kind == SHADE_SKIN) {
        return 1.0;
    }
    return terminator(geo_nl - shade_reach());
}

// Skin scatters a shadow's edge: none on it is narrower than this.
fn shade_shadow_least() -> f32 {
    return select(0.0, SKIN_SHADOW_SOFT, shade.kind == SHADE_SKIN);
}

// Penner's penumbra on skin.
fn shade_shadow(sh: f32) -> vec3<f32> {
    if (shade.kind == SHADE_SKIN) {
        let gain = pow(vec3<f32>(max(sh, 1e-6)), SKIN_PENUMBRA - vec3<f32>(1.0));
        return sh * min(gain, vec3<f32>(SKIN_PENUMBRA_MOST));
    }
    return vec3<f32>(sh);
}

// Kajiya and Kay's highlight along tangent `t`, faded out on the strand's far side.
fn strand_lobe(t: vec3<f32>, h: vec3<f32>, exponent: f32) -> f32 {
    let th = dot(t, h);
    let sin_th = sqrt(max(1.0 - th * th, 0.0));
    return smoothstep(-1.0, 0.0, th) * pow(sin_th, exponent);
}

// Fibre ends stand up to the light too: without them a coat facing lamp and eye has a black hole.
const SHEEN_FILL: f32 = 0.12;

// Charlie's sheen distribution (Estevez and Kulla 2017) and Neubelt and Pettineo's visibility.
fn charlie_d(nh: f32, rough: f32) -> f32 {
    let inv = 1.0 / rough;
    let sin2 = mix(SHEEN_FILL, 1.0, clamp(1.0 - nh * nh, 0.0, 1.0));
    return (2.0 + inv) * pow(sin2, inv * 0.5) / (2.0 * PI);
}
fn neubelt_v(nv: f32, nl: f32) -> f32 {
    return 1.0 / max(4.0 * (nl + nv - nl * nv), 1e-4);
}

// A coarse fit of the sheen's directional albedo (Charlie's with Neubelt's visibility).
fn sheen_albedo(nv: f32, rough: f32) -> f32 {
    let g = 1.0 - nv;
    return (0.08 + 0.17 * rough) + (0.1 + 0.2 * rough) * g * g;
}

// A cloth dyed near black, by its albedo, keeps so little of its sheen, and more seen edge on.
const SHEEN_DYED: vec2<f32> = vec2<f32>(0.003, 0.018);
const SHEEN_DARK: vec2<f32> = vec2<f32>(0.12, 0.55);

fn sheen_colour(albedo: vec3<f32>, nv: f32) -> vec3<f32> {
    let most = max(albedo.r, max(albedo.g, albedo.b));
    let hue = albedo / max(most, 1e-4);
    let edge = 1.0 - nv;
    let dark = mix(SHEEN_DARK.x, SHEEN_DARK.y, edge * edge * edge);
    let kept = mix(dark, 1.0, smoothstep(SHEEN_DYED.x, SHEEN_DYED.y, most));
    // Soaked, its fibre ends lie down.
    let stands = 1.0 - 0.8 * shade.wet;
    return shade.p.y * kept * stands * mix(vec3<f32>(1.0), hue, shade.p.w);
}

// Of what plain cloth takes of a light, the most a fold loses; the least cosine that is told by.
const FOLDS_LOSE: vec2<f32> = vec2<f32>(0.70, 0.15);

// A fold is lit by the next one too, and through itself: its far side is no black hole.
fn shade_folds(n: vec3<f32>, geo: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    if (shade.kind != SHADE_CLOTH) { return n; }
    let faces = dot(geo, l);
    let lost = max(faces - dot(n, l), 0.0) / (max(faces, FOLDS_LOSE.y) * FOLDS_LOSE.x);
    return normalize(mix(geo, n, inverseSqrt(1.0 + lost * lost)));
}

// BRDF times cosine for unit irradiance along `l`; `standard` the standard model's, kept for it.
fn shade_direct(
    standard: vec3<f32>, leans: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    f0: vec3<f32>, diffuse_col: vec3<f32>, rough: f32,
) -> vec3<f32> {
    if (shade.kind == SHADE_STANDARD) {
        return standard;
    }
    let n = shade_folds(leans, geo, l);
    let nl = dot(n, l);
    let nv = max(dot(n, v), 1e-4);
    let h = normalize(v + l);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let lit = max(nl, 0.0);
    if (shade.kind == SHADE_SKIN) {
        let w = SKIN_WRAP * skin_spread(geo, l);
        let d = pow(clamp((vec3<f32>(nl) + w) / (1.0 + w), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0 + w);
        var col = diffuse_col / PI * d * (1.0 - SKIN_F0);
        let through = pow(vec3<f32>(shade.thin), SKIN_THROUGH_POWER) * SKIN_THROUGH;
        col += diffuse_col / PI * through * clamp((SKIN_THROUGH_WRAP - nl) / (1.0 + SKIN_THROUGH_WRAP), 0.0, 1.0);
        if (lit > 0.0) {
            let a1 = shade.lobe_a * shade.lobe_a;
            let a2 = shade.lobe_b * shade.lobe_b;
            let sharp = d_ggx(nh, a1) * v_smith(nv, lit, a1);
            let broad = d_ggx(nh, a2) * v_smith(nv, lit, a2);
            // Only the gloss keeps the face's terminator: a pore leant to a hidden light misses it.
            col += f_schlick(f0, vh) * mix(broad, sharp, skin_sharp()) * lit * terminator(dot(geo, l));
        }
        return col;
    }
    if (shade.kind == SHADE_HAIR) {
        let t = shade.strand;
        let aside = (shade.strand_tone - 0.5) * HAIR_STRAND_SHIFT;
        let glints = smoothstep(HAIR_WET_GLINTS.x, HAIR_WET_GLINTS.y, shade.strand_tone);
        let takes = mix(shade.strand_tone, glints, shade.wet);
        let gloss = mix(0.35, 0.12, shade.wet) + 1.3 * takes * takes;
        let narrow = mix(1.0, HAIR_WET_NARROWS, shade.wet);
        let white = HAIR_PRIMARY * mix(1.0, HAIR_WET_SHINES, shade.wet);
        let r = white * gloss * strand_lobe(normalize(t + n * (HAIR_PRIMARY_SHIFT + aside)), h, HAIR_PRIMARY_EXP * narrow);
        let trt = HAIR_SECONDARY * gloss * strand_lobe(normalize(t + n * (HAIR_SECONDARY_SHIFT + aside)), h, HAIR_SECONDARY_EXP * narrow);
        // Scheuermann's: the highlights fade into the hair's own shadow.
        let shadowing = clamp(1.75 * nl + 0.25, 0.0, 1.0);
        let diffuse = diffuse_col / PI * clamp((nl + HAIR_WRAP) / (1.0 + HAIR_WRAP), 0.0, 1.0);
        return diffuse + (vec3<f32>(r) + trt * sqrt(diffuse_col)) * shadowing;
    }
    if (shade.kind == SHADE_CLOTH) {
        let wrap = shade.q.x;
        let sheen_rough = max(shade.p.z, 0.02);
        let sheen = sheen_colour(diffuse_col, nv);
        let under = 1.0 - sheen_albedo(nv, sheen_rough) * max(sheen.r, max(sheen.g, sheen.b));
        let diffuse = diffuse_col / PI * clamp((nl + wrap) / (1.0 + wrap), 0.0, 1.0);
        var col = diffuse * under;
        if (lit > 0.0) {
            let a = rough * rough;
            let gloss = d_ggx(nh, a) * v_smith(nv, lit, a) * f_schlick(f0, vh) * cloth_gloss();
            let sheen_lit = sheen * charlie_d(nh, sheen_rough) * neubelt_v(nv, lit);
            col += (gloss * under + sheen_lit) * lit * terminator(dot(geo, l));
        }
        return col;
    }
    // An eye: its white lit plainly and its iris as a bowl, both under a wet cornea.
    if (lit <= 0.0) {
        return vec3<f32>(0.0);
    }
    let a = shade.lobe_a * shade.lobe_a;
    let cornea = d_ggx(nh, a) * v_smith(nv, lit, a) * f_schlick(f0, vh) * EYE_WET;
    return diffuse_col / PI * (1.0 - EYE_F0) * max(dot(shade.strand, l), 0.0) + cornea * lit;
}

// The split-sum's gloss scale: a cloth's GGX share, plus its sheen taking light round as diffuse.
fn shade_env(spec: vec3<f32>, nv: f32, albedo: vec3<f32>) -> vec3<f32> {
    if (shade.kind == SHADE_CLOTH) {
        let sheen_rough = max(shade.p.z, 0.02);
        return spec * cloth_gloss() + sheen_colour(albedo, nv) * sheen_albedo(nv, sheen_rough);
    }
    if (shade.kind == SHADE_HAIR) {
        return spec * (HAIR_ENV_TONES.x + HAIR_ENV_TONES.y * shade.strand_tone * shade.strand_tone);
    }
    return spec;
}

fn cloth_gloss() -> f32 {
    return max(shade.q.y, CLOTH_WET * shade.wet);
}

// Hair's cut dithered by blue noise, golden-ratio stepped each TAA frame; prepass and lit alike.
fn shade_cutoff(cutoff: f32, shading: vec4<f32>, frag: vec2<f32>) -> f32 {
    if (u32(shading.x + 0.5) != SHADE_HAIR) {
        return cutoff;
    }
    let px = vec2<i32>(frag) & vec2<i32>(63);
    let rank = fract(textureLoad(blue_noise, px, 0).r + 0.618034 * g.clock.y);
    return cutoff + (rank - 0.5) * HAIR_DITHER;
}
