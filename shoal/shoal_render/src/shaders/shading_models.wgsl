// Material models for people (ADR 0039, `Shading` in shading.rs): skin, hair, cloth and eyes.

#import common
#import lit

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
// Metres: a shadow's edge on skin is spread as far by the light scattered under it.
const SKIN_SHADOW_SOFT: f32 = 0.02;
// Metres of flesh that dim the sun by e: skin's own shallow shadow fades, not cut at a line.
const SKIN_SHADOW_DEEP: f32 = 0.015;
// Thinness k = exp(-thickness / SKIN_THIN_METRES) lets k^SKIN_THROUGH_POWER through (Beer-Lambert).
const SKIN_THIN_METRES: f32 = 0.01;
const SKIN_THROUGH_POWER: vec3<f32> = vec3<f32>(1.0, 3.0, 5.0);
const SKIN_THROUGH: f32 = 0.4;
const SKIN_THROUGH_WRAP: f32 = 0.3;
// Metres: the shadow looked up past a thin part's far face, or toward the light for wrapped light.
const SKIN_THROUGH_PUSH: f32 = 0.005;
const SHADE_WRAP_LIFT: f32 = 0.02;
// Two GGX lobes; the sharp one (an oily film) small, as HDRP's skin is mostly sheen, not shine.
const SKIN_F0: f32 = 0.028;
const SKIN_SHARP_ROUGH: f32 = 0.4;
const SKIN_BROAD_ROUGH: f32 = 0.6;
const SKIN_SHARP_SHARE: f32 = 0.2;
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
const HAIR_DITHER: f32 = 0.2;

// Eyes: a wet cornea; the limbal ring's width is a share of the iris's radius.
const EYE_CORNEA_ROUGH: f32 = 0.08;
const EYE_F0: f32 = 0.025;
const EYE_WET: f32 = 1.0;
const EYE_LIMBUS_WIDTH: f32 = 0.12;

// As pbr.wgsl's SPEC_AA_VARIANCE and SPEC_AA_MAX.
const SHADE_AA_VARIANCE: f32 = 0.15915494;
const SHADE_AA_MAX: f32 = 0.18;

struct ShadeState {
    kind: u32,
    // The material's `shading` and `shading_more`.
    p: vec4<f32>,
    q: vec4<f32>,
    // Skin: how far light spreads under it here (0..1), and how thin it is (0 thick .. 1).
    spread: f32,
    thin: f32,
    // Hair: along the strand (world, root to tip), and how near the root (1 at it).
    strand: vec3<f32>,
    root: f32,
    // Widened roughness: skin's sharp and broad, an eye's cornea (a), hair's sky (a).
    lobe_a: f32,
    lobe_b: f32,
    ring: f32,
    // Hair: this strand's brightness in its texture.
    strand_tone: f32,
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

// Call where the whole quad runs (derivatives); `p` uniform, so a standard material pays nothing.
fn shade_begin(
    p: vec4<f32>, q: vec4<f32>, uv_xform: vec4<f32>, n: vec3<f32>, geo: vec3<f32>,
    tangent: vec4<f32>, world: vec3<f32>, uv: vec2<f32>,
) -> vec3<f32> {
    if (u32(p.x + 0.5) == SHADE_STANDARD) {
        return n;
    }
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
        let curvature = length(abs(dgx) + abs(dgy)) / max(length(abs(dpx) + abs(dpy)), 1e-6);
        let thin = select(0.0, clamp(tangent.w - 2.0, 0.0, 1.0), tangent.w > 1.5);
        shade.thin = thin;
        shade.spread = clamp(
            max(SKIN_SPREAD_LEAST, max(curvature * SKIN_SPREAD_RADIUS, thin * SKIN_THIN_SPREAD)),
            0.0, 1.0,
        );
        shade.lobe_a = shade_widen(SKIN_SHARP_ROUGH, variance);
        shade.lobe_b = shade_widen(SKIN_BROAD_ROUGH, variance);
        // Pores on the texture's own axes (Schüler's cotangent frame): no tangent needed.
        let span = max(length(dux), length(duy)) * SKIN_PORE_CELLS;
        let fade = 1.0 - smoothstep(SKIN_PORE_FADE.x, SKIN_PORE_FADE.y, span);
        if (fade <= 0.0) {
            return n;
        }
        let at = uv0 * SKIN_PORE_CELLS;
        let slope = shade_noise_slope(at) + 0.5 * shade_noise_slope(at * 2.17 + vec2<f32>(31.7, 11.3));
        let across_y = cross(dpy, n);
        let across_x = cross(n, dpx);
        let tu = across_y * dux.x + across_x * duy.x;
        let tv = across_y * dux.y + across_x * duy.y;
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
        shade.lobe_a = shade_widen(HAIR_ENV_ROUGH, variance);
        return n;
    }
    if (shade.kind == SHADE_EYE) {
        let radius = max(q.y, 1e-4);
        let d = min(distance(uv0, p.yz), distance(uv0, vec2<f32>(p.w, q.x))) / radius;
        let e = (d - 1.0) / EYE_LIMBUS_WIDTH;
        shade.ring = clamp(q.z, 0.0, 1.0) * exp(-e * e);
        shade.lobe_a = shade_widen(EYE_CORNEA_ROUGH, variance);
        return n;
    }
    return n;
}

// Strands lit each on its own: a highlight broken by them, not a band of plastic.
fn shade_strand(texel: vec3<f32>) {
    shade.strand_tone = clamp(dot(texel, vec3<f32>(0.333)), 0.0, 1.0);
}

// The roughness the sky's gloss is drawn at.
fn shade_roughness(rough: f32) -> f32 {
    if (shade.kind == SHADE_SKIN) {
        return mix(shade.lobe_b, shade.lobe_a, SKIN_SHARP_SHARE);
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
    return shade.kind == SHADE_SKIN && shade.thin > 0.0 && dot(geo, l) < 0.0;
}

// Looked up past a thin part's far face, or lifted toward the light: the part never shadows itself.
fn shade_shadow_from(world: vec3<f32>, geo: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    if (shade_thin_through(geo, l)) {
        let thickness = -log(max(shade.thin, 1e-4)) * SKIN_THIN_METRES;
        return world - geo * (thickness + SKIN_THROUGH_PUSH);
    }
    if (shade_turned(geo, l)) {
        return world + l * SHADE_WRAP_LIFT;
    }
    return world;
}

fn shade_shadow_normal(geo: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    return select(geo, -geo, shade_thin_through(geo, l));
}

// None for a turned face: the part itself would cast it.
fn shade_contact(contact: f32, geo: vec3<f32>, l: vec3<f32>) -> f32 {
    return select(contact, 1.0, shade_turned(geo, l));
}

// Skin's wrap is its own edge (none); hair's and cloth's moved out to where their wrap ends.
fn shade_terminator(geo_nl: f32) -> f32 {
    if (shade.kind == SHADE_SKIN) {
        return 1.0;
    }
    return terminator(geo_nl - shade_reach());
}

// Skin's shadow dims with its depth under the lit face; a thin part's is looked up past it.
fn shade_shadow_deep(geo: vec3<f32>, l: vec3<f32>) -> f32 {
    let fleshed = shade.kind == SHADE_SKIN && !shade_thin_through(geo, l);
    return select(0.0, SKIN_SHADOW_DEEP, fleshed);
}

// Skin scatters a shadow's edge: none on it is narrower than this.
fn shade_shadow_least() -> f32 {
    return select(0.0, SKIN_SHADOW_SOFT, shade.kind == SHADE_SKIN);
}

// Penner's penumbra on skin.
fn shade_shadow(sh: f32) -> vec3<f32> {
    if (shade.kind == SHADE_SKIN) {
        return pow(vec3<f32>(max(sh, 1e-6)), SKIN_PENUMBRA);
    }
    return vec3<f32>(sh);
}

// Kajiya and Kay's highlight along tangent `t`, faded out on the strand's far side.
fn strand_lobe(t: vec3<f32>, h: vec3<f32>, exponent: f32) -> f32 {
    let th = dot(t, h);
    let sin_th = sqrt(max(1.0 - th * th, 0.0));
    return smoothstep(-1.0, 0.0, th) * pow(sin_th, exponent);
}

// Charlie's sheen distribution (Estevez and Kulla 2017) and Neubelt and Pettineo's visibility.
fn charlie_d(nh: f32, rough: f32) -> f32 {
    let inv = 1.0 / rough;
    let sin2 = max(1.0 - nh * nh, 0.0078125);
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

fn sheen_colour(albedo: vec3<f32>) -> vec3<f32> {
    let hue = albedo / max(max(albedo.r, max(albedo.g, albedo.b)), 1e-4);
    return shade.p.y * mix(vec3<f32>(1.0), hue, shade.p.w);
}

// BRDF times cosine for unit irradiance along `l`; `standard` the standard model's, kept for it.
fn shade_direct(
    standard: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    f0: vec3<f32>, diffuse_col: vec3<f32>, rough: f32,
) -> vec3<f32> {
    if (shade.kind == SHADE_STANDARD) {
        return standard;
    }
    let nl = dot(n, l);
    let nv = max(dot(n, v), 1e-4);
    let h = normalize(v + l);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let lit = max(nl, 0.0);
    if (shade.kind == SHADE_SKIN) {
        let w = SKIN_WRAP * shade.spread;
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
            col += f_schlick(f0, vh) * mix(broad, sharp, SKIN_SHARP_SHARE) * lit * terminator(dot(geo, l));
        }
        return col;
    }
    if (shade.kind == SHADE_HAIR) {
        let t = shade.strand;
        let aside = (shade.strand_tone - 0.5) * HAIR_STRAND_SHIFT;
        let gloss = 0.35 + 1.3 * shade.strand_tone * shade.strand_tone;
        let r = HAIR_PRIMARY * gloss * strand_lobe(normalize(t + n * (HAIR_PRIMARY_SHIFT + aside)), h, HAIR_PRIMARY_EXP);
        let trt = HAIR_SECONDARY * gloss * strand_lobe(normalize(t + n * (HAIR_SECONDARY_SHIFT + aside)), h, HAIR_SECONDARY_EXP);
        // Scheuermann's: the highlights fade into the hair's own shadow.
        let shadowing = clamp(1.75 * nl + 0.25, 0.0, 1.0);
        let diffuse = diffuse_col / PI * clamp((nl + HAIR_WRAP) / (1.0 + HAIR_WRAP), 0.0, 1.0);
        return diffuse + (vec3<f32>(r) + trt * sqrt(diffuse_col)) * shadowing;
    }
    if (shade.kind == SHADE_CLOTH) {
        let wrap = shade.q.x;
        let sheen_rough = max(shade.p.z, 0.02);
        let sheen = sheen_colour(diffuse_col);
        let under = 1.0 - sheen_albedo(nv, sheen_rough) * max(sheen.r, max(sheen.g, sheen.b));
        let diffuse = diffuse_col / PI * clamp((nl + wrap) / (1.0 + wrap), 0.0, 1.0);
        var col = diffuse * under;
        if (lit > 0.0) {
            let a = rough * rough;
            let gloss = d_ggx(nh, a) * v_smith(nv, lit, a) * f_schlick(f0, vh) * shade.q.y;
            let sheen_lit = sheen * charlie_d(nh, sheen_rough) * neubelt_v(nv, lit);
            col += (gloss * under + sheen_lit) * lit * terminator(dot(geo, l));
        }
        return col;
    }
    // An eye: its iris and white lit plainly under a wet cornea.
    if (lit <= 0.0) {
        return vec3<f32>(0.0);
    }
    let a = shade.lobe_a * shade.lobe_a;
    let cornea = d_ggx(nh, a) * v_smith(nv, lit, a) * f_schlick(f0, vh) * EYE_WET;
    return (diffuse_col / PI * (1.0 - EYE_F0) + cornea) * lit;
}

// The split-sum's gloss scale: a cloth's GGX share, plus its sheen taking light round as diffuse.
fn shade_env(spec: vec3<f32>, nv: f32, albedo: vec3<f32>) -> vec3<f32> {
    if (shade.kind == SHADE_CLOTH) {
        let sheen_rough = max(shade.p.z, 0.02);
        return spec * shade.q.y + sheen_colour(albedo) * sheen_albedo(nv, sheen_rough);
    }
    return spec;
}

// Hair's cut dithered by blue noise, golden-ratio stepped each TAA frame; prepass and lit alike.
fn shade_cutoff(cutoff: f32, kind: f32, frag: vec2<f32>) -> f32 {
    if (u32(kind + 0.5) != SHADE_HAIR) {
        return cutoff;
    }
    let px = vec2<i32>(frag) & vec2<i32>(63);
    let rank = fract(textureLoad(blue_noise, px, 0).r + 0.618034 * g.clock.y);
    return cutoff + (rank - 0.5) * HAIR_DITHER;
}
