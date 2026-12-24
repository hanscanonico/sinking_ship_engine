// The indirect light as the lit pass takes it: GTAO, SSR, SSGI, contact, probe (ADR 0036).

#import common
#import probe
#import screen

@group(0) @binding(4) var gtao_tex: texture_2d<f32>;
@group(0) @binding(17) var ssr_tex: texture_2d<f32>;
@group(0) @binding(18) var ssgi_tex: texture_2d<f32>;
@group(0) @binding(19) var contact_tex: texture_2d<f32>;
struct ProbeShU {
    // Nine RGB spherical harmonics, sh_irradiance's basis.
    c: array<vec4<f32>, 9>,
};
@group(0) @binding(21) var<uniform> probe_sh: ProbeShU;

// Depth gap, as a share of the pixel's, past which a half-size texel is not brought up to it.
const UPSAMPLE_DEPTH: f32 = 0.05;
// How far the ambient lookup leans from the shading normal toward GTAO's bent normal.
const BENT_NORMAL_SHARE: f32 = 0.6;
const SPECULAR_OCCLUSION: f32 = 1.0;
// GGX alpha: a mirror's lobe against GTAO's noisy half-size cone flips pixel by pixel, black.
const OCCLUDED_LOBE_LEAST: f32 = 0.25;

struct Indirect {
    // 1 none occluded.
    ao: f32,
    bent: vec3<f32>,
    // Premultiplied, pre-exposed rgb; a: how far to believe it.
    ssr: vec4<f32>,
    // Mean light the bounce rays met (pre-exposed); a: the share of them that met any.
    gi: vec4<f32>,
    // Sun's and picked lamp's light past what touches the pixel.
    contact: vec2<f32>,
};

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
    // Bilinear from each texel's full-size pixel 2q, cut where its depth is not the pixel's.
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

const SPREAD_TAPS: u32 = 8u;
const SPREAD_MOST_PX: f32 = 24.0;

// The contact shadows averaged `metres` round the pixel on its own surface, `turn` in radians.
fn contact_spread(frag: vec2<f32>, metres: f32, turn: f32) -> vec2<f32> {
    if (capturing()) {
        return vec2<f32>(1.0);
    }
    let p = vec2<i32>(frag);
    let zp = ss_view_depth(ss_depth(p));
    let px = min(metres * ss.size.y / (2.0 * ss.lens.y * zp), SPREAD_MOST_PX);
    var sum = textureLoad(contact_tex, p, 0).rg;
    if (px < 1.0) {
        return sum;
    }
    var wsum = 1.0;
    let last = vec2<i32>(ss.size.xy) - 1;
    for (var k = 0u; k < SPREAD_TAPS; k = k + 1u) {
        let a = f32(k) * 2.3999632 + turn;
        let r = sqrt((f32(k) + 0.5) / f32(SPREAD_TAPS)) * px;
        let q = clamp(p + vec2<i32>(vec2<f32>(cos(a), sin(a)) * r), vec2<i32>(0), last);
        let w = max(0.0, 1.0 - abs(ss_view_depth(ss_depth(q)) - zp) / (4.0 * metres));
        sum += textureLoad(contact_tex, q, 0).rg * w;
        wsum += w;
    }
    return sum / wsum;
}

// Jimenez's multi-bounce fit: visibility `v` on albedo `a`, the occluders' bounce counted.
fn gtao_multi_bounce(v: f32, a: vec3<f32>) -> vec3<f32> {
    let x = vec3<f32>(v);
    let ca = 2.0404 * a - 0.3324;
    let cb = -4.7951 * a + 0.6417;
    let cc = 2.7552 * a + 0.6903;
    return max(x, ((x * ca + cb) * x + cc) * x);
}

// Solid angle two caps share: HDRP's SphericalCapIntersectionSolidArea, a smooth fit.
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

// Jimenez 2016: the share of the specular cone inside GTAO's visibility cone round the bent normal.
fn bent_specular_occlusion(v: vec3<f32>, bent: vec3<f32>, n: vec3<f32>, ao: f32, rough: f32) -> f32 {
    let cos_v = sqrt(clamp(1.0 - ao, 0.0, 1.0));
    let a = max(rough * rough, OCCLUDED_LOBE_LEAST);
    let cos_s = exp2(-3.32193 * a * a);
    let cos_b = dot(bent, reflect(-v, n));
    return clamp(cap_overlap(cos_v, cos_s, cos_b) / (2.0 * PI * (1.0 - cos_s)), 0.0, 1.0);
}

// a: how much to take, its box's fade as its reflection's; 0 with no probe or outside its box.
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

// The screen's bounce and reflection where they met something, else irradiance, `more` and `env`.
fn indirect_light(
    s: Indirect, world: vec3<f32>, n: vec3<f32>, v: vec3<f32>, albedo: vec3<f32>,
    diffuse_col: vec3<f32>, env: vec3<f32>, spec: vec3<f32>, rough: f32, inside: bool, sky: f32,
    occlusion: f32, room: vec4<f32>, more: vec3<f32>,
) -> vec3<f32> {
    var irr = sh_irradiance(s.bent) * sky;
    if (inside) {
        irr = mix(irr, room.rgb, room.a);
        let pr = probe_irradiance(world, s.bent);
        irr = mix(irr, pr.rgb * ss.gi.w, pr.a);
    }
    irr += more;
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
