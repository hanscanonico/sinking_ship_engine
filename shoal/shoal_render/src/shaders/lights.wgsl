// Clustered point and spot lights in candela, cube shadows for those given a slot.

#import common
#import lit
#import shading_models

// As material.wgsl's: false where no lamp that may light a draw has a shadow.
override HAS_LAMP_SHADOWS: bool = true;

struct LocalLightU {
    pos_range: vec4<f32>,   // world position, range (m)
    color: vec4<f32>,       // linear rgb x candela, w = kind (0 point, 1 spot)
    dir: vec4<f32>,         // spot axis (world), w = cos outer angle
    params: vec4<f32>,      // x cos inner angle, y source radius (m), z shadow slot (-1), w layers, HOLDS_PEOPLE
};
// People are drawn into its shadow: their limbs shade none of it over again (`lights.rs`).
const HOLDS_PEOPLE: u32 = 32768u;
struct ShadowSlotU {
    rot0: vec4<f32>,        // world -> light frame rotation rows, w of rot0 = near
    rot1: vec4<f32>,        // w = far (the light's range)
    rot2: vec4<f32>,        // w = tan of the half field of view of a face (guard band included)
};
struct LightGrid {
    grid: vec4<u32>,        // tiles x, tiles y, slices, max lights per cluster
    depth: vec4<f32>,       // near, far, slices / log(far / near), atlas tiles per row
    tile: vec4<f32>,        // tile size in pixels x, y, atlas texel size, texels a lamp's width blurs its shadow by at most
    origin: vec4<f32>,      // where the picture starts in the eye's whole sight, pixels x, y; bodies shading, the slot of the first
};
@group(0) @binding(7) var<storage, read> local_lights: array<LocalLightU>;
@group(0) @binding(8) var<storage, read> cluster_items: array<u32>;
@group(0) @binding(9) var<storage, read> shadow_slots: array<ShadowSlotU>;
@group(0) @binding(10) var<uniform> lgrid: LightGrid;
@group(0) @binding(11) var point_atlas: texture_depth_2d;

// Taps on a disc this many atlas texels wide (ADR 0037).
const POINT_PCF_TAPS: u32 = 8u;
const POINT_PCF_TEXELS: f32 = 1.5;
// How many of them are taken: spray, small and many deep, asks for fewer.
var<private> lamp_taps: u32 = POINT_PCF_TAPS;

// Blue noise stepped by the golden ratio each TAA frame, so averaged frames spread the turns.
fn shadow_turn(frag: vec2<f32>) -> f32 {
    let px = vec2<i32>(frag) & vec2<i32>(63);
    let n = textureLoad(blue_noise, px, 0).r;
    return 6.2831853 * fract(n + 0.618034 * g.clock.y);
}

fn vogel(k: u32, count: u32, turn: f32) -> vec2<f32> {
    let r = sqrt((f32(k) + 0.5) / f32(count));
    let a = f32(k) * 2.3999632 + turn;
    return vec2<f32>(cos(a), sin(a)) * r;
}

// Cube face (forward, up) in the light's own frame; face k of slot s is tile 6s + k.
fn face_axes(f: u32) -> mat2x3<f32> {
    switch f {
        case 0u: { return mat2x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0)); }
        case 1u: { return mat2x3<f32>(vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0)); }
        case 2u: { return mat2x3<f32>(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0)); }
        case 3u: { return mat2x3<f32>(vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0)); }
        case 4u: { return mat2x3<f32>(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0)); }
        default: { return mat2x3<f32>(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 1.0, 0.0)); }
    }
}

// The share a wide disc's tap may find the lit face nearer or further than the disc's middle.
const PLANE_LEANS: f32 = 0.25;

// For callers with no pixel or no blue noise bound, as fog_volume.wgsl's froxels.
fn point_shadow_turned(slot: u32, to_frag_world: vec3<f32>, turn: f32) -> f32 {
    return point_shadow(slot, to_frag_world, vec3<f32>(0.0), turn, POINT_PCF_TEXELS);
}

// On a disc `reach` texels wide, laid on the lit face (which looks to `n`) if it is a wide one.
fn point_shadow(slot: u32, to_frag_world: vec3<f32>, n: vec3<f32>, turn: f32, reach: f32) -> f32 {
    let s = shadow_slots[slot];
    let d = vec3<f32>(dot(s.rot0.xyz, to_frag_world), dot(s.rot1.xyz, to_frag_world), dot(s.rot2.xyz, to_frag_world));
    let a = abs(d);
    var face = 0u;
    if (a.x >= a.y && a.x >= a.z) { face = select(1u, 0u, d.x > 0.0); }
    else if (a.y >= a.z) { face = select(3u, 2u, d.y > 0.0); }
    else { face = select(5u, 4u, d.z > 0.0); }
    let ax = face_axes(face);
    let fw = ax[0];
    let up = ax[1];
    let rt = cross(fw, up);
    let dist = dot(d, fw);
    let tanh = s.rot2.w;
    let ndc = vec2<f32>(dot(d, rt), dot(d, up)) / (dist * tanh);
    let near = s.rot0.w;
    let far = s.rot1.w;
    let nearness = near * far / ((far - near) * dist);
    let depth = far / (far - near) - nearness;
    let tile = slot * 6u + face;
    let per_row = u32(lgrid.depth.w);
    let tile_xy = vec2<f32>(f32(tile % per_row), f32(tile / per_row));
    let uv = (tile_xy + vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)) / lgrid.depth.w;
    let ts = lgrid.tile.z;
    // The face's guard band keeps the least disc inside its tile.
    var sum = 0.0;
    if (reach <= POINT_PCF_TEXELS) {
        for (var k = 0u; k < lamp_taps; k = k + 1u) {
            let o = vogel(k, lamp_taps, turn) * POINT_PCF_TEXELS * ts;
            sum += textureSampleCompareLevel(point_atlas, shadow_sampler, uv + o, depth);
        }
        return sum / f32(lamp_taps);
    }
    // Over a plane 1 / distance goes evenly across the tile: by how much a tile's width changes it.
    let m = vec3<f32>(dot(s.rot0.xyz, n), dot(s.rot1.xyz, n), dot(s.rot2.xyz, n));
    let away = min(dot(d, m), -0.05 * dist);
    let tilt = vec2<f32>(dot(m, rt), -dot(m, up)) * (2.0 * tanh * dist * lgrid.depth.w / away);
    let within = vec4<f32>(tile_xy / lgrid.depth.w + ts, (tile_xy + 1.0) / lgrid.depth.w - ts);
    let taps = 2u * lamp_taps;
    for (var k = 0u; k < taps; k = k + 1u) {
        let at = clamp(uv + vogel(k, taps, turn) * reach * ts, within.xy, within.zw);
        let nearer = clamp(dot(tilt, at - uv), -PLANE_LEANS, PLANE_LEANS);
        sum += textureSampleCompareLevel(point_atlas, shadow_sampler, at, depth - nearness * nearer);
    }
    return sum / f32(taps);
}


// Contact shadow toward one lamp, set by the lit pass per pixel; others leave them (ADR 0036).
var<private> lamp_contact: f32 = 1.0;
var<private> lamp_contact_at: vec4<f32> = vec4<f32>(0.0);

// False on a body's own faces, whose limbs would black them out (ADR 0379).
var<private> under_bodies: bool = true;

const BODY_LIMBS: u32 = 6u;
// Metres from a body's middle its shadow fades over.
const BODY_FADES: vec2<f32> = vec2<f32>(2.2, 3.6);
// Metres to a lamp its bodies' shadows fade over: past it others outshine it.
const LAMP_FADES: vec2<f32> = vec2<f32>(5.0, 7.5);
// The least a lamp is wide for a body's shadow, metres, and the edge's least half width.
const BODY_SOURCE: f32 = 0.1;
const BODY_EDGE: f32 = 0.02;

// Bodies near enough to shade this point, a bit each.
fn bodies_about(world: vec3<f32>) -> u32 {
    var near = 0u;
    if (!under_bodies) { return near; }
    let first = u32(lgrid.origin.w);
    for (var b = 0u; b < u32(lgrid.origin.z); b = b + 1u) {
        let off = shadow_slots[first + b * (BODY_LIMBS + 1u)].rot0.xyz - world;
        if (dot(off, off) < BODY_FADES.y * BODY_FADES.y) { near |= 1u << b; }
    }
    return near;
}

// How far along `l`, `dist` at most, it passes nearest the line `a` to `b`, and how near.
fn passes(world: vec3<f32>, l: vec3<f32>, dist: f32, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let v = b - a;
    let w = world - a;
    let lv = dot(l, v);
    let vv = max(dot(v, v), 1e-6);
    let lw = dot(l, w);
    let vw = dot(v, w);
    let first = clamp((lv * vw - vv * lw) / max(vv - lv * lv, 1e-5), 0.0, dist);
    let t = clamp((vw + first * lv) / vv, 0.0, 1.0);
    let along = clamp(lv * t - lw, 0.0, dist);
    return vec2<f32>(along, distance(w + l * along, v * t));
}

// How much of a lamp `dist` along `l` is seen past the limbs of the bodies in `near`.
fn past_bodies(near: u32, world: vec3<f32>, l: vec3<f32>, dist: f32, src: f32) -> f32 {
    var seen = 1.0;
    var left = near;
    let wide = max(src, BODY_SOURCE);
    while (left != 0u) {
        let b = firstTrailingBit(left);
        left &= left - 1u;
        let first = u32(lgrid.origin.w) + b * (BODY_LIMBS + 1u);
        let body = shadow_slots[first];
        let by = passes(world, l, dist, body.rot1.xyz, body.rot2.xyz);
        // The widest a limb's edge blurs, half a metre further on than the body's own middle line.
        let further = min(by.x + 0.5, dist);
        if (by.y > body.rot1.w + BODY_EDGE + wide * further / max(dist - further, 0.2)) { continue; }
        var open = 1.0;
        for (var k = 1u; k <= BODY_LIMBS; k = k + 1u) {
            let limb = shadow_slots[first + k];
            let at = passes(world, l, dist, limb.rot0.xyz, limb.rot1.xyz);
            let r = limb.rot0.w;
            let edge = BODY_EDGE + wide * at.x / max(dist - at.x, 0.2);
            // Narrower than the lamp's own blur, it hides but its share of it.
            let whole = min(1.0, 2.0 * r / (r + edge));
            open *= 1.0 - whole * (1.0 - smoothstep(max(r - edge, 0.0), r + edge, at.y));
        }
        let fades = smoothstep(BODY_FADES.x, BODY_FADES.y, distance(body.rot0.xyz, world));
        seen *= mix(open, 1.0, fades);
    }
    return seen;
}

// A source so wide (m) is seen past a face's edge: Lambert's cosine wrapped by its half angle.
const WIDE_SOURCE: f32 = 1.0;

fn wide_cosine(nl: f32, src: f32, d2: f32) -> f32 {
    let half_angle = src / sqrt(d2 + src * src);
    return pow(max(nl + half_angle, 0.0) / (1.0 + half_angle), 1.0 + half_angle);
}

fn cluster_at(frag_xy: vec2<f32>, view_z: f32) -> u32 {
    let tx = min(u32(max(frag_xy.x + lgrid.origin.x, 0.0) / lgrid.tile.x), lgrid.grid.x - 1u);
    let ty = min(u32(max(frag_xy.y + lgrid.origin.y, 0.0) / lgrid.tile.y), lgrid.grid.y - 1u);
    var sl = 0u;
    if (view_z > lgrid.depth.x) {
        sl = min(u32(log(view_z / lgrid.depth.x) * lgrid.depth.z), lgrid.grid.z - 1u);
    }
    return (sl * lgrid.grid.y + ty) * lgrid.grid.x + tx;
}

// Where in `cluster_items` a pixel's lamps are told: how many, and then each.
fn lamps_near(frag_xy: vec2<f32>, view_z: f32) -> u32 {
    return cluster_at(frag_xy, view_z) * (lgrid.grid.w + 1u);
}

// The rooms a pixel may stand in, a bit each: told after every cluster's lamps.
fn rooms_near(frag_xy: vec2<f32>, view_z: f32) -> vec2<u32> {
    let first = lgrid.grid.x * lgrid.grid.y * lgrid.grid.z * (lgrid.grid.w + 1u);
    let at = first + 2u * cluster_at(frag_xy, view_z);
    return vec2<u32>(cluster_items[at], cluster_items[at + 1u]);
}

// Windowed inverse square (Karis), no nearer than the bulb's own radius, and a spot's cone.
fn lamp_reaches(li: LocalLightU, l: vec3<f32>, d2: f32) -> f32 {
    let r = li.pos_range.w;
    let w = clamp(1.0 - (d2 * d2) / (r * r * r * r), 0.0, 1.0);
    let atten = w * w / max(d2, li.params.y * li.params.y);
    if (li.color.w <= 0.5) { return atten; }
    return atten * smoothstep(li.dir.w, li.params.x, dot(-l, li.dir.xyz));
}

// The pixel a point falls on, the nearest on the picture: a vertex stage's `frag_xy`.
fn pixel_under(clip: vec4<f32>) -> vec2<f32> {
    let at = clip.xy / max(clip.w, 1e-3) * vec2<f32>(0.5, -0.5) + 0.5;
    return clamp(at, vec2<f32>(0.0), vec2<f32>(1.0)) * g.screen.xy;
}

// What lights a thing too small for its lamps to differ over it, their shadows taken once.
struct FewLamps {
    // Towards each of the two that light it the most, w how much its width widens a gloss.
    to_first: vec4<f32>,
    first: vec3<f32>,
    to_second: vec4<f32>,
    second: vec3<f32>,
    // The others' light together.
    rest: vec3<f32>,
};

fn few_lamps(frag_xy: vec2<f32>, view_z: f32, world: vec3<f32>, layers: u32) -> FewLamps {
    let base = lamps_near(frag_xy, view_z);
    let count = cluster_items[base];
    var few = FewLamps(vec4<f32>(0.0), vec3<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0));
    var most = vec2<f32>(0.0);
    for (var k = 0u; k < count; k = k + 1u) {
        let li = local_lights[cluster_items[base + 1u + k]];
        if ((u32(li.params.w) & layers) == 0u) { continue; }
        let to_light = li.pos_range.xyz - world;
        let d2 = dot(to_light, to_light);
        if (d2 >= li.pos_range.w * li.pos_range.w) { continue; }
        let l = to_light * inverseSqrt(max(d2, 1e-8));
        var light = li.color.rgb * lamp_reaches(li, l, d2);
        if (li.params.z >= 0.0) { light *= point_shadow_turned(u32(li.params.z), -to_light, 0.0); }
        let tells = max(light.r, max(light.g, light.b));
        let to = vec4<f32>(l, li.params.y / (2.0 * sqrt(max(d2, 1e-8))));
        if (tells > most.x) {
            few.rest += few.second;
            few.to_second = few.to_first;
            few.second = few.first;
            few.to_first = to;
            few.first = light;
            most = vec2<f32>(tells, most.x);
        } else if (tells > most.y) {
            few.rest += few.second;
            few.to_second = to;
            few.second = light;
            most.y = tells;
        } else {
            few.rest += light;
        }
    }
    return few;
}

// The lamps on what has no gloss, mist or spray, were it white: shares of those either side of `n`.
fn local_light_on_air(
    frag_xy: vec2<f32>, view_z: f32, world: vec3<f32>, n: vec3<f32>, before: f32, behind: f32, turn: f32, layers: u32,
) -> vec3<f32> {
    let base = lamps_near(frag_xy, view_z);
    let count = cluster_items[base];
    var col = vec3<f32>(0.0);
    for (var k = 0u; k < count; k = k + 1u) {
        let li = local_lights[cluster_items[base + 1u + k]];
        if ((u32(li.params.w) & layers) == 0u) { continue; }
        let to_light = li.pos_range.xyz - world;
        let d2 = dot(to_light, to_light);
        if (d2 >= li.pos_range.w * li.pos_range.w) { continue; }
        let l = to_light * inverseSqrt(max(d2, 1e-8));
        let nl = dot(n, l);
        var share = select(behind, before, nl > 0.0) * abs(nl) * terminator(abs(nl));
        if (li.params.z >= 0.0) {
            if (share <= 0.0) { continue; }
            share *= point_shadow_turned(u32(li.params.z), -to_light, turn);
        } else if (li.params.y >= WIDE_SOURCE) {
            share = before * max(wide_cosine(nl, li.params.y, d2), nl)
                + behind * max(wide_cosine(-nl, li.params.y, d2), -nl);
        }
        col += li.color.rgb * (share * lamp_reaches(li, l, d2));
    }
    return col / PI;
}

// The share of a lamp with a shadow slot that a face sees, past her and the bodies in `near`.
fn lamp_seen(
    li: LocalLightU, frag_xy: vec2<f32>, world: vec3<f32>, geo_n: vec3<f32>, l: vec3<f32>, d2: f32, near: u32,
) -> f32 {
    let src = li.params.y;
    // Offset along the normal by ~1.5 shadow texels here, plus the filter's reach.
    let dist = sqrt(d2);
    let s = shadow_slots[u32(li.params.z)];
    let texel = 2.0 * dist * s.rot2.w / (1.0 / lgrid.tile.z / lgrid.depth.w);
    let p = shade_shadow_from(world, geo_n, l)
        + shade_shadow_normal(geo_n, l) * texel * (1.5 + POINT_PCF_TEXELS * 0.5);
    // As wide as the lamp seen past an edge half way to it.
    let reach = clamp(src / texel, POINT_PCF_TEXELS, max(lgrid.tile.w, POINT_PCF_TEXELS));
    var seen = point_shadow(u32(li.params.z), p - li.pos_range.xyz, geo_n, shadow_turn(frag_xy), reach);
    if (seen > 0.0 && near != 0u && dist < LAMP_FADES.y && (u32(li.params.w) & HOLDS_PEOPLE) == 0u) {
        let past = past_bodies(near, world, l, dist, src);
        seen *= mix(past, 1.0, smoothstep(LAMP_FADES.x, LAMP_FADES.y, dist));
    }
    return seen;
}

fn local_light_radiance(
    frag_xy: vec2<f32>, view_z: f32, world: vec3<f32>, n: vec3<f32>, geo_n: vec3<f32>,
    v: vec3<f32>, f0: vec3<f32>, diffuse_col: vec3<f32>, rough: f32, layers: u32,
) -> vec3<f32> {
    let base = lamps_near(frag_xy, view_z);
    let count = cluster_items[base];
    let nv = max(dot(n, v), 1e-4);
    let near = bodies_about(world);
    // The last lamp's width, slot and layers, and its share seen: one place's come in a row.
    var told = vec4<f32>(-1.0);
    var col = vec3<f32>(0.0);
    for (var k = 0u; k < count; k = k + 1u) {
        let li = local_lights[cluster_items[base + 1u + k]];
        if ((u32(li.params.w) & layers) == 0u) { continue; }
        let to_light = li.pos_range.xyz - world;
        let d2 = dot(to_light, to_light);
        let r = li.pos_range.w;
        if (d2 >= r * r) { continue; }
        let l = to_light * inverseSqrt(max(d2, 1e-8));
        let nl = dot(shade_folds(n, geo_n, l), l);
        let src = li.params.y;
        let wide = src >= WIDE_SOURCE && li.params.z < 0.0;
        let bounce = g.fill.w;
        if (nl <= shade_reach() && !wide && bounce <= 0.0) { continue; }
        var atten = lamp_reaches(li, l, d2);
        col += diffuse_col / PI * li.color.rgb * (atten * bounce);
        if (nl <= shade_reach() && !wide) { continue; }
        if (wide) {
            col += diffuse_col / PI * max(wide_cosine(nl, src, d2) - max(nl, 0.0), 0.0) * li.color.rgb * atten;
            if (nl <= shade_reach()) { continue; }
        }
        // A face turned from the lamp gets none of it, whatever its normal map says.
        atten *= shade_terminator(dot(geo_n, l));
        if (atten <= 0.0) { continue; }
        if (HAS_LAMP_SHADOWS && li.params.z >= 0.0) {
            if (any(told.xyz != li.params.yzw)) {
                told = vec4<f32>(li.params.yzw, lamp_seen(li, frag_xy, world, geo_n, l, d2, near));
            }
            atten *= told.w;
            if (atten <= 0.0) { continue; }
        }
        if (lamp_contact_at.w > 0.5 && all(li.pos_range.xyz == lamp_contact_at.xyz)) {
            atten *= shade_contact(lamp_contact, geo_n, l);
        }
        // GGX with the source's size widening the lobe (Karis' sphere-light normalisation).
        let h = normalize(v + l);
        let nh = max(dot(n, h), 0.0);
        let vh = max(dot(v, h), 0.0);
        let a = rough * rough;
        let a_src = clamp(a + src / (2.0 * sqrt(d2)), 0.0, 1.0);
        let norm = (a / a_src) * (a / a_src);
        let f = f_schlick(f0, vh);
        let spec = d_ggx(nh, a_src) * norm * v_smith(nv, nl, a) * f;
        let kd = (vec3<f32>(1.0) - f) * diffuse_col / PI;
        col += shade_direct((kd + spec) * nl, n, geo_n, v, l, f0, diffuse_col, rough) * li.color.rgb * atten;
    }
    return col;
}

// Last: the sun's cascades come after the lamps' bindings in each module.
#import shadow_map
