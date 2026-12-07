// The indirect light as the lit pass takes it (ADR 0036), appended to pbr.wgsl after
// screen.wgsl: GTAO's visibility and bent normal, the screen's reflections and bounced light
// (all at half size, brought up to the pixel by depth), the contact shadows; the room probe's
// irradiance; and the prepass's normal target.

@group(0) @binding(4) var gtao_tex: texture_2d<f32>;
@group(0) @binding(17) var ssr_tex: texture_2d<f32>;
@group(0) @binding(18) var ssgi_tex: texture_2d<f32>;
@group(0) @binding(19) var contact_tex: texture_2d<f32>;
struct ProbeShU {
    // The room probe's irradiance as nine RGB spherical harmonics (sh_irradiance's basis).
    c: array<vec4<f32>, 9>,
};
@group(0) @binding(21) var<uniform> probe_sh: ProbeShU;

// How far apart in depth, as a share of the pixel's, a half-size texel may lie and still be
// brought up to it.
const UPSAMPLE_DEPTH: f32 = 0.05;
// How far the normal ambient light is looked up along leans from the shading normal toward
// GTAO's bent normal (its mean unoccluded direction).
const BENT_NORMAL_SHARE: f32 = 0.6;
// How much of the specular occlusion the bent cone gives is taken.
const SPECULAR_OCCLUSION: f32 = 1.0;

struct Indirect {
    // GTAO's visibility, 1 none occluded.
    ao: f32,
    // The direction the ambient light is looked up along (world).
    bent: vec3<f32>,
    // The reflection, premultiplied (rgb, pre-exposed by this frame), and how far to believe it.
    ssr: vec4<f32>,
    // The mean light the bounce rays met (rgb, pre-exposed), and the share of them that met any.
    gi: vec4<f32>,
    // How much of the sun and of the picked lamp reach the pixel past what touches it.
    contact: vec2<f32>,
};

// The screen's indirect light at a pixel (`frag`, its position) whose shading normal is `n`.
fn screen_indirect(frag: vec2<f32>, n: vec3<f32>) -> Indirect {
    var o: Indirect;
    o.ao = 1.0;
    o.bent = n;
    o.ssr = vec4<f32>(0.0);
    o.gi = vec4<f32>(0.0);
    o.contact = vec2<f32>(1.0);
    // A probe face draws at its own size, with none of the frame's.
    if (capturing()) {
        return o;
    }
    let p = vec2<i32>(frag);
    let zp = ss_view_depth(ss_depth(p));
    let last = vec2<i32>(ss.size.zw) - 1;
    let base = p / 2;
    let f = vec2<f32>(p - base * 2) * 0.5;
    var ao = vec4<f32>(0.0);
    var ssr = vec4<f32>(0.0);
    var gi = vec4<f32>(0.0);
    var wsum = 0.0;
    // The four half-size texels round the pixel, bilinear by where they were worked out (each at
    // its full-size pixel 2q), and cut where their depth is not the pixel's.
    for (var k = 0; k < 4; k = k + 1) {
        let o2 = vec2<i32>(k & 1, k >> 1u);
        let q = min(base + o2, last);
        let wb = select(1.0 - f.x, f.x, o2.x == 1) * select(1.0 - f.y, f.y, o2.y == 1);
        if (wb <= 0.0) {
            continue;
        }
        let zq = ss_view_depth(ss_depth(q * 2));
        let w = wb * (max(0.0, 1.0 - abs(zq - zp) / (UPSAMPLE_DEPTH * zp)) + 1e-3);
        ao += textureLoad(gtao_tex, q, 0) * w;
        ssr += textureLoad(ssr_tex, q, 0) * w;
        gi += textureLoad(ssgi_tex, q, 0) * w;
        wsum += w;
    }
    let inv = 1.0 / max(wsum, 1e-6);
    ao *= inv;
    o.ao = ao.a;
    let bn = ao.rgb * 2.0 - 1.0;
    if (dot(bn, bn) > 0.01) {
        o.bent = normalize(mix(n, normalize(bn), BENT_NORMAL_SHARE));
    }
    o.ssr = ssr * inv;
    o.gi = gi * inv;
    o.contact = textureLoad(contact_tex, p, 0).rg;
    return o;
}

// Jimenez's multi-bounce fit: what visibility `v` leaves of the ambient light on a face of
// albedo `a`, once the light its occluders send back is counted.
fn gtao_multi_bounce(v: f32, a: vec3<f32>) -> vec3<f32> {
    let x = vec3<f32>(v);
    let ca = 2.0404 * a - 0.3324;
    let cb = -4.7951 * a + 0.6417;
    let cc = 2.7552 * a + 0.6903;
    return max(x, ((x * ca + cb) * x + cc) * x);
}

// The solid angle two caps of half angles acos(cos1) and acos(cos2), their axes acos(cos_b)
// apart, share (HDRP's SphericalCapIntersectionSolidArea, a smooth fit between the limits).
fn cap_overlap(cos1: f32, cos2: f32, cos_b: f32) -> f32 {
    let r1 = acos(clamp(cos1, -1.0, 1.0));
    let r2 = acos(clamp(cos2, -1.0, 1.0));
    let rd = acos(clamp(cos_b, -1.0, 1.0));
    let whole = 2.0 * PI - 2.0 * PI * max(cos1, cos2);
    if (rd <= max(r1, r2) - min(r1, r2)) {
        return whole;
    }
    if (rd >= r1 + r2) {
        return 0.0;
    }
    let diff = abs(r1 - r2);
    let x = 1.0 - clamp((rd - diff) / max(r1 + r2 - diff, 1e-4), 0.0, 1.0);
    return smoothstep(0.0, 1.0, x) * whole;
}

// Specular occlusion (Jimenez 2016): the share of the specular lobe's cone (round the mirror
// direction, as wide as the roughness) inside the visibility cone GTAO leaves round the bent
// normal (as wide as its visibility).
fn bent_specular_occlusion(v: vec3<f32>, bent: vec3<f32>, n: vec3<f32>, ao: f32, rough: f32) -> f32 {
    let cos_v = sqrt(clamp(1.0 - ao, 0.0, 1.0));
    let a = max(rough * rough, 0.01);
    let cos_s = exp2(-3.32193 * a * a);
    let cos_b = dot(bent, reflect(-v, n));
    return clamp(cap_overlap(cos_v, cos_s, cos_b) / (2.0 * PI * (1.0 - cos_s)), 0.0, 1.0);
}

// The room probe's irradiance on a face of normal `n` at `world` (rgb), and how much of it to
// take (a): its box's fade, as its reflection's; 0 with no probe or outside its box.
fn probe_irradiance(world: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    if (probe.box_min.w < 0.5 || capturing()) {
        return vec4<f32>(0.0);
    }
    let lo = world - probe.box_min.xyz;
    let hi = probe.box_max.xyz - world;
    let edge = min(min(min(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
    if (edge <= 0.0) {
        return vec4<f32>(0.0);
    }
    let c = probe_sh.c;
    var r = c[0].rgb * 0.282095;
    r += c[1].rgb * 0.488603 * n.y;
    r += c[2].rgb * 0.488603 * n.z;
    r += c[3].rgb * 0.488603 * n.x;
    r += c[4].rgb * 1.092548 * n.x * n.y;
    r += c[5].rgb * 1.092548 * n.y * n.z;
    r += c[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0);
    r += c[7].rgb * 1.092548 * n.x * n.z;
    r += c[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    return vec4<f32>(max(r, vec3<f32>(0.0)), clamp(edge / probe.capture.w, 0.0, 1.0));
}

// The ambient light a face sends to the eye: diffuse from the bounce rays where they met
// something and the sky's, the room's (`room`: rooms.wgsl's irradiance along the bent normal,
// and how much of it to take) or the room probe's irradiance (along the bent normal, occluded
// by GTAO with its bounces) where they did not; specular from the screen's reflection where it
// found one and `env` (the sky, the room, the probe, a window's) occluded by the bent cone where
// not. `spec` is the split-sum's scale (env_brdf and the horizon), `occlusion` the material's own.
fn indirect_light(
    s: Indirect, world: vec3<f32>, n: vec3<f32>, v: vec3<f32>, albedo: vec3<f32>,
    diffuse_col: vec3<f32>, env: vec3<f32>, spec: vec3<f32>, rough: f32, inside: bool, sky: f32,
    occlusion: f32, room: vec4<f32>,
) -> vec3<f32> {
    var irr = sh_irradiance(s.bent) * sky;
    if (inside) {
        irr = mix(irr, room.rgb, room.a);
        let pr = probe_irradiance(world, s.bent);
        irr = mix(irr, pr.rgb * ss.gi.w, pr.a);
    }
    let ao = mix(1.0, s.ao, ss.on.x);
    let open = 1.0 - s.gi.a * ss.on.z;
    let vis = min(gtao_multi_bounce(ao * occlusion, albedo), vec3<f32>(open));
    let pe = pre_exposure();
    let bounced = s.gi.rgb / pe * (ss.on.z * occlusion);
    let diffuse = diffuse_col * (bounced + irr / PI * vis);
    let so = mix(1.0, bent_specular_occlusion(v, s.bent, n, ao, rough), SPECULAR_OCCLUSION) * occlusion;
    let mirrored = s.ssr.rgb / pe * ss.on.y + env * (1.0 - s.ssr.a * ss.on.y) * so;
    return diffuse + mirrored * spec;
}

// The prepass's normal target for a fragment: its shading normal folded (rg; the normal map
// over the vertex normal, without the plating's relief), its roughness wet or dry (b) and 1
// inside her (a).
fn prepass_normal(i: VsOut, front: bool) -> vec4<f32> {
    var n = normalize(i.normal);
    if (!front) { n = -n; }
    let t = normalize(i.tangent.xyz - n * dot(n, i.tangent.xyz));
    let b = cross(n, t) * i.tangent.w;
    let nxy = textureSample(t_normal, s_mat, i.uv).xy * 2.0 - 1.0;
    let tz = sqrt(max(1.0 - dot(nxy, nxy), 0.0));
    let tn = vec3<f32>(nxy * mat.params.z, tz);
    let sn = normalize(t * tn.x + b * tn.y + n * tn.z);
    let orm = textureSample(t_orm, s_mat, i.uv);
    // The sea's cascades are summed after the prepass: its mean level stands for them here.
    let soaked = wetness(i.wet, i.world, i.view_z, false);
    let rough = clamp(mix(orm.g * mat.params.y, WET_ROUGHNESS, soaked), 0.045, 1.0);
    return vec4<f32>(oct_encode(sn), rough, select(0.0, 1.0, (i.layers & 2u) != 0u));
}
