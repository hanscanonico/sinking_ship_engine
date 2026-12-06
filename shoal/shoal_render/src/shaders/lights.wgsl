// Local lights for the PBR pass: clustered point and spot lights in candela, with cube
// shadows from the atlas for the ones given a slot.

struct LocalLightU {
    pos_range: vec4<f32>,   // world position, range (m)
    color: vec4<f32>,       // linear rgb x candela, w = kind (0 point, 1 spot)
    dir: vec4<f32>,         // spot axis (world), w = cos outer angle
    params: vec4<f32>,      // x = cos inner angle, y = source radius (m), z = shadow slot (-1 none), w = layers
};
struct ShadowSlotU {
    rot0: vec4<f32>,        // world -> light frame rotation rows, w of rot0 = near
    rot1: vec4<f32>,        // w = far (the light's range)
    rot2: vec4<f32>,        // w = tan of the half field of view of a face (guard band included)
};
struct LightGrid {
    grid: vec4<u32>,        // tiles x, tiles y, slices, max lights per cluster
    depth: vec4<f32>,       // near, far, slices / log(far / near), atlas tiles per row
    tile: vec4<f32>,        // tile size in pixels x, y, atlas texel size, -
};
@group(0) @binding(7) var<storage, read> local_lights: array<LocalLightU>;
@group(0) @binding(8) var<storage, read> cluster_items: array<u32>;
@group(0) @binding(9) var<storage, read> shadow_slots: array<ShadowSlotU>;
@group(0) @binding(10) var<uniform> lgrid: LightGrid;
@group(0) @binding(11) var point_atlas: texture_depth_2d;
// A tile of blue noise (noise.rs), 64 px square, a rank in [0, 1) per pixel: what turns the
// shadows' sample discs from pixel to pixel.
@group(0) @binding(32) var blue_noise: texture_2d<f32>;

// A cube shadow's filter: taps on a disc this many atlas texels wide (ADR 0037).
const POINT_PCF_TAPS: u32 = 8u;
const POINT_PCF_TEXELS: f32 = 1.5;
// A face turned from a light this far (the cosine of its own normal to the light) gets none of
// it: the light fades out over the last of it instead of cutting off.
const TERMINATOR_SOFT: f32 = 0.08;

// How much of a light a face gets for its own normal's cosine to the light, whatever its
// normal map says.
fn terminator(geo_nl: f32) -> f32 {
    return smoothstep(0.0, TERMINATOR_SOFT, geo_nl);
}

// The turn (radians) of a pixel's sample discs: its blue noise, stepped on each frame by the
// golden ratio (`g.clock.y`, the frame's place in the TAA sequence; 0 without TAA), so frames
// averaged together see the discs at turns spread evenly.
fn shadow_turn(frag: vec2<f32>) -> f32 {
    let px = vec2<i32>(frag) & vec2<i32>(63);
    let n = textureLoad(blue_noise, px, 0).r;
    return 6.2831853 * fract(n + 0.618034 * g.clock.y);
}

// Point `k` of `count` on a unit Vogel disc turned by `turn`: the golden angle between each, at
// radii spreading them evenly over the disc.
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

// A lamp's cube shadow at a pixel: its disc turned by the pixel's blue noise.
fn point_shadow(slot: u32, to_frag_world: vec3<f32>, frag: vec2<f32>) -> f32 {
    return point_shadow_turned(slot, to_frag_world, shadow_turn(frag));
}

// A lamp's cube shadow with its disc turned by `turn` (radians): what a caller with no pixel,
// or no blue noise bound (the fog's froxels, fog_volume.wgsl), passes its own turn to.
fn point_shadow_turned(slot: u32, to_frag_world: vec3<f32>, turn: f32) -> f32 {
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
    let depth = far / (far - near) - near * far / ((far - near) * dist);
    let tile = slot * 6u + face;
    let per_row = u32(lgrid.depth.w);
    let tile_xy = vec2<f32>(f32(tile % per_row), f32(tile / per_row));
    let uv = (tile_xy + vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)) / lgrid.depth.w;
    let ts = lgrid.tile.z;
    // Each tap a bilinear comparison, on a disc turned per pixel; the face's guard band keeps
    // the disc inside its tile.
    var sum = 0.0;
    for (var k = 0u; k < POINT_PCF_TAPS; k = k + 1u) {
        let o = vogel(k, POINT_PCF_TAPS, turn) * POINT_PCF_TEXELS * ts;
        sum += textureSampleCompareLevel(point_atlas, shadow_sampler, uv + o, depth);
    }
    return sum / f32(POINT_PCF_TAPS);
}

// GGX pieces, shared with the shaders that light from here.
fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}
fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = nl * sqrt(nv * nv * (1.0 - a2) + a2);
    let gl = nv * sqrt(nl * nl * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}
fn f_schlick(f0: vec3<f32>, vh: f32) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
}

// The contact shadow toward one lamp (ADR 0036): the lit pass sets these for its pixel before it
// lights it (how much of the lamp at `lamp_contact_at.xyz` reaches it; w 1 when there is one);
// every other caller leaves them as they start.
var<private> lamp_contact: f32 = 1.0;
var<private> lamp_contact_at: vec4<f32> = vec4<f32>(0.0);

fn local_light_radiance(
    frag_xy: vec2<f32>, view_z: f32, world: vec3<f32>, n: vec3<f32>, geo_n: vec3<f32>,
    v: vec3<f32>, f0: vec3<f32>, diffuse_col: vec3<f32>, rough: f32, layers: u32,
) -> vec3<f32> {
    let tx = min(u32(frag_xy.x / lgrid.tile.x), lgrid.grid.x - 1u);
    let ty = min(u32(frag_xy.y / lgrid.tile.y), lgrid.grid.y - 1u);
    var sl = 0u;
    if (view_z > lgrid.depth.x) {
        sl = min(u32(log(view_z / lgrid.depth.x) * lgrid.depth.z), lgrid.grid.z - 1u);
    }
    let cluster = (sl * lgrid.grid.y + ty) * lgrid.grid.x + tx;
    let base = cluster * (lgrid.grid.w + 1u);
    let count = cluster_items[base];
    let nv = max(dot(n, v), 1e-4);
    var col = vec3<f32>(0.0);
    for (var k = 0u; k < count; k = k + 1u) {
        let li = local_lights[cluster_items[base + 1u + k]];
        if ((u32(li.params.w) & layers) == 0u) { continue; }
        let to_light = li.pos_range.xyz - world;
        let d2 = dot(to_light, to_light);
        let r = li.pos_range.w;
        if (d2 >= r * r) { continue; }
        let l = to_light * inverseSqrt(max(d2, 1e-8));
        let nl = dot(n, l);
        if (nl <= shade_reach()) { continue; }
        // Windowed inverse square (Karis), no nearer than the bulb's own radius.
        let src = li.params.y;
        let w = clamp(1.0 - (d2 * d2) / (r * r * r * r), 0.0, 1.0);
        var atten = w * w / max(d2, src * src);
        if (li.color.w > 0.5) {
            let cd = dot(-l, li.dir.xyz);
            atten *= smoothstep(li.dir.w, li.params.x, cd);
        }
        // A face turned from the lamp gets none of it, whatever its normal map says.
        atten *= shade_terminator(dot(geo_n, l));
        if (atten <= 0.0) { continue; }
        if (li.params.z >= 0.0) {
            // Offset along the surface normal by ~1.5 shadow texels at this distance, and by the
            // filter's reach.
            let dist = sqrt(d2);
            let s = shadow_slots[u32(li.params.z)];
            let texel = 2.0 * dist * s.rot2.w / (1.0 / lgrid.tile.z / lgrid.depth.w);
            let p = shade_shadow_from(world, geo_n, l)
                + shade_shadow_normal(geo_n, l) * texel * (1.5 + POINT_PCF_TEXELS * 0.5);
            atten *= point_shadow(u32(li.params.z), p - li.pos_range.xyz, frag_xy);
        }
        if (lamp_contact_at.w > 0.5 && all(li.pos_range.xyz == lamp_contact_at.xyz)) {
            atten *= lamp_contact;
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
