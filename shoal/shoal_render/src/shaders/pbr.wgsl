// Forward PBR (metallic-roughness), cascaded sun shadows, SH ambient, sky reflections, height fog.

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var shadow_map: texture_depth_2d_array;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;
struct ProbeU {
    box_min: vec4<f32>,   // w = 1 when a probe is set and captured
    box_max: vec4<f32>,   // w = mip count
    capture: vec4<f32>,   // xyz where it was captured from, w = fade distance (m)
};
@group(0) @binding(12) var probe_tex: texture_cube<f32>;
@group(0) @binding(13) var<uniform> probe: ProbeU;
@group(0) @binding(14) var probe_sampler: sampler;

// The room probe along reflection `r` from `world`, projected onto its box (rgb), and its
// weight (a): 0 outside the box or with no probe, rising to 1 within the fade distance.
fn probe_reflection(world: vec3<f32>, r: vec3<f32>, rough: f32) -> vec4<f32> {
    if (probe.box_min.w < 0.5 || capturing()) { return vec4<f32>(0.0); }
    let lo = world - probe.box_min.xyz;
    let hi = probe.box_max.xyz - world;
    let edge = min(min(min(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
    if (edge <= 0.0) { return vec4<f32>(0.0); }
    let w = clamp(edge / probe.capture.w, 0.0, 1.0);
    let rs = select(r, vec3<f32>(1e-5), abs(r) < vec3<f32>(1e-5));
    let t_hi = (probe.box_max.xyz - world) / rs;
    let t_lo = (probe.box_min.xyz - world) / rs;
    let tf = max(t_hi, t_lo);
    let t = min(min(tf.x, tf.y), tf.z);
    let d = world + r * t - probe.capture.xyz;
    // The capture is the world mirrored in Z (probe.rs, FACES).
    let lod = rough * (probe.box_max.w - 1.0);
    let c = textureSampleLevel(probe_tex, probe_sampler, vec3<f32>(d.x, d.y, -d.z), lod).rgb;
    return vec4<f32>(c, w);
}
// Linear, clamped to the edge.
@group(0) @binding(5) var linear_clamp: sampler;

struct Material {
    base_color: vec4<f32>,
    emissive: vec4<f32>,          // rgb, w = alpha cutoff (0 = opaque)
    params: vec4<f32>,            // metallic, roughness, normal scale, occlusion strength
    uv_xform: vec4<f32>,          // scale xy, offset zw
    // Riveted plate over it (plating.wgsl, ADR 0026): strake, seam, rows, rivet; length,
    // frame, relief, weather; grime rgb, tide. A strake of 0 is none. A negative strake is ice
    // (ice.wgsl, ADR 0031): -grain, relief, blue, glaze; band, wet, through, snow; deep rgb.
    plate: vec4<f32>,
    plate_run: vec4<f32>,
    grime: vec4<f32>,
    // Seen through (clear.wgsl, ADR 0028): absorb rgb, kind (0 opaque, 1 glass, 2 water);
    // scatter rgb, murk; refraction, ripple slope, ripple length, contact; its flow (ADR
    // 0055): kind (0 still, 1 a body, 2 a sheet, 3 froth), foam's speed, a sheet's thickness,
    // froth's round. Opaque is zeros.
    see_absorb: vec4<f32>,
    see_scatter: vec4<f32>,
    see_shape: vec4<f32>,
    see_flow: vec4<f32>,
    // How it is lit (shading_models.wgsl, ADR 0039): the kind and its own. Standard is zeros.
    shading: vec4<f32>,
    shading_more: vec4<f32>,
    // A livery over the plating (livery.wgsl, ADR 0038): `Livery::packed`, its flag [1].w.
    livery: array<vec4<f32>, 56>,
};
@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var t_base: texture_2d<f32>;
@group(1) @binding(2) var t_normal: texture_2d<f32>;
@group(1) @binding(3) var t_orm: texture_2d<f32>;
@group(1) @binding(4) var s_mat: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
};
struct VsOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) view_z: f32,
    @location(5) @interpolate(flat) layers: u32,
    // How wet (x), below what world height (y): `Wet` (ADR 0016); z 1 where it is wet against
    // the sea drawn instead, y then its reach over it (`Wet::sea`, ADR 0048).
    @location(6) @interpolate(flat) wet: vec3<f32>,
    // Its place this frame and last, unjittered (motion.wgsl): the prepass's velocity.
    @location(7) now: vec4<f32>,
    @location(8) was: vec4<f32>,
};

// A wet band fades over WET_EDGE metres; a soaked face is this rough (lib.rs's).
const WET_EDGE: f32 = 0.05;
const WET_ROUGHNESS: f32 = 0.12;

// How wet a point is: its item's amount below its height, fading over the edge; or, wet
// against the sea, within its reach of the sea there and where the sea has stood on her
// (sea_contact.wgsl), the live sea read only where `live` (not in the depth prepass). `view_z`
// is the point's distance along the view, for the pixel's reach on the sea.
// (A smoothstep by hand: `below` may be 1e30, where its edges would round to one point.)
fn wetness(wet: vec3<f32>, world: vec3<f32>, view_z: f32, live: bool) -> f32 {
    if (wet.z > 0.5) {
        if (wet.x <= 0.0) { return 0.0; }
        return wet.x * sea_wetness(world, wet.y, view_z * 2.0 * g.screen.w, live);
    }
    let height = world.y;
    let t = clamp((wet.y + WET_EDGE - height) / (2.0 * WET_EDGE), 0.0, 1.0);
    return wet.x * t * t * (3.0 - 2.0 * t);
}

// A wire (ADR 0025, lib.rs's `DrawItem::wire`) is kept this many pixels from its axis at the
// least: over half a pixel, so its run of pixels never breaks up. lib.rs's WIRE_LEAST_PX.
const WIRE_LEAST_PX: f32 = 0.6;

// A wire's corner `p` (its mesh along +X, y and z its offset from that axis) placed by `model`
// in the world, pushed out from its axis to at least WIRE_LEAST_PX of a pixel at the axis's
// distance (the frame's pixel there: its distance over the projection's focal length, from
// view_proj's second row, which is that length times a unit row of the view). Opaque, a wire
// far off is drawn a pixel wide rather than its true fraction of one; FXAA smooths its steps.
// Near, where it is wider than that, it is drawn as modelled.
fn wire_widened(model: mat4x4<f32>, p: vec3<f32>) -> vec3<f32> {
    let axis = (model * vec4<f32>(p.x, 0.0, 0.0, 1.0)).xyz;
    let out = (model * vec4<f32>(0.0, p.y, p.z, 0.0)).xyz;
    let reach = length(out);
    let focal = length(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
    let distance = max((g.view_proj * vec4<f32>(axis, 1.0)).w, 0.0);
    let least = WIRE_LEAST_PX * 2.0 * distance * g.screen.w / max(focal, 1e-6);
    if (reach < 1e-7 || reach >= least) {
        return axis + out;
    }
    return axis + out * (least / reach);
}

@vertex
fn vs(v: VsIn, @builtin(instance_index) ii: u32) -> VsOut {
    let inst = instances[ii];
    var world = inst.model * vec4<f32>(v.pos, 1.0);
    var uv = v.uv;
    // A wire: widened far off, its paint laid along it in metres however far it is stretched.
    if (inst.normal[3].w > 0.5) {
        world = vec4<f32>(wire_widened(inst.model, v.pos), 1.0);
        uv = uv * vec2<f32>(length(inst.model[0].xyz), length(inst.model[1].xyz));
    }
    var o: VsOut;
    o.clip = g.view_proj * world;
    o.world = world.xyz;
    o.now = motion.view_proj * world;
    o.was = motion.prev_view_proj * vec4<f32>(prev_world_of(world.xyz, v.pos, inst.model, ii), 1.0);
    o.normal = normalize((inst.normal * vec4<f32>(v.normal, 0.0)).xyz);
    o.tangent = vec4<f32>(normalize((inst.model * vec4<f32>(v.tangent.xyz, 0.0)).xyz), v.tangent.w);
    o.uv = uv * mat.uv_xform.xy + mat.uv_xform.zw;
    o.view_z = -(g.view * world).z;
    o.layers = u32(inst.normal[3].y);
    o.wet = vec3<f32>(inst.normal[3].x, inst.normal[3].z, inst.normal[0].w);
    return o;
}

// Geometric specular anti-aliasing (Tokuyoshi and Kaplanyan 2021): a highlight narrower than a
// pixel flickers as the normal under it turns from pixel to pixel, so the GGX alpha is widened
// by how much the shading normal changes across the pixel. Flat faces keep their roughness;
// normal-mapped planks and curved rails seen far off or edge-on are roughened.
// The variance of the pixel's filter in screen space (1 / 2 pi), and the most it may add to
// alpha squared.
const SPEC_AA_VARIANCE: f32 = 0.15915494;
const SPEC_AA_MAX: f32 = 0.18;

// How far up and down a face's mirror spreads the sky it reflects, in radians per unit of GGX
// alpha, and at the least (a mirror's horizon is still not a step a pixel's normal flips across).
const SKY_LOBE: f32 = 1.0;
const SKY_HORIZON_LEAST: f32 = 0.004;

// The perceptual roughness `rough` widened for the shading normal `n`. Needs uniform control
// flow (screen-space derivatives).
fn spec_aa_roughness(n: vec3<f32>, rough: f32) -> f32 {
    let dx = dpdx(n);
    let dy = dpdy(n);
    let variance = SPEC_AA_VARIANCE * (dot(dx, dx) + dot(dy, dy));
    let a = rough * rough;
    let a2 = clamp(a * a + min(2.0 * variance, SPEC_AA_MAX), 0.0, 1.0);
    return sqrt(sqrt(a2));
}

// Karis' analytic approximation of the split-sum environment BRDF.
fn env_brdf(f0: vec3<f32>, rough: f32, nv: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = rough * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

// What the depth prepass writes beside the depth: the sea mask, the normals and roughness the
// screen-space passes read (ADR 0036), and the pixel's velocity (ADR 0037).
struct PrepassOut {
    // The sea mask: whether the nearest surface keeps the sea off (LAYER_NO_SEA, 1), or is ice
    // that the sea shows through it (SEA_MASK_ICE), or neither (0).
    @location(0) mask: vec4<f32>,
    // The shading normal and roughness (indirect.wgsl).
    @location(1) normal: vec4<f32>,
    // Where the pixel was last frame, in UV, less where it is (motion.wgsl).
    @location(2) velocity: vec4<f32>,
};

// The sea mask's value for ice (ice.wgsl, ADR 0049): under the sea, ocean.wgsl shows it through
// the water. Under the half that holds the sea off. ocean.wgsl's.
const SEA_MASK_ICE: f32 = 0.25;

// Depth prepass: alpha-tested materials discard here; every pixel's normal and motion are written.
@fragment
fn fs_depth(i: VsOut, @builtin(front_facing) front: bool) -> PrepassOut {
    let a = textureSample(t_base, s_mat, i.uv).a * mat.base_color.a;
    if (mat.emissive.w > 0.0 && a < shade_cutoff(mat.emissive.w, mat.shading.x, i.clip.xy)) { discard; }
    var o: PrepassOut;
    o.mask = vec4<f32>(select(select(0.0, SEA_MASK_ICE, mat.plate.x < 0.0), 1.0, (i.layers & 4u) != 0u), 0.0, 0.0, 0.0);
    o.normal = prepass_normal(i, front);
    o.velocity = vec4<f32>(velocity_of(i.now, i.was), 0.0, 0.0);
    return o;
}

@fragment
fn fs(i: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base_s = textureSample(t_base, s_mat, i.uv);
    let base = base_s * mat.base_color;
    if (mat.emissive.w > 0.0 && base.a < shade_cutoff(mat.emissive.w, mat.shading.x, i.clip.xy)) { discard; }
    let orm = textureSample(t_orm, s_mat, i.uv);
    let plated = detail_at(i.uv, i.world, normalize(i.normal), i.tangent.w);
    let ao = mix(1.0, orm.r, mat.params.w) * plated.ao;
    let soaked = wetness(i.wet, i.world, i.view_z, true);
    let rough_own = mix(orm.g * mat.params.y + plated.rough, plated.finish.x, plated.finish.z);
    let rough_surface = clamp(mix(rough_own, WET_ROUGHNESS, soaked), 0.045, 1.0);
    let metal = clamp(mix(orm.b * mat.params.x, plated.finish.y, plated.finish.z), 0.0, 1.0);

    var n = normalize(i.normal);
    if (!front) { n = -n; }
    // The face's own normal, on the eye's side: what the sun and the lamps are held to.
    let geo = n;
    let t = normalize(i.tangent.xyz - n * dot(n, i.tangent.xyz));
    let b = cross(n, t) * i.tangent.w;
    // Z rebuilt from XY, so two-channel (BC5) normal maps work as well as RGB ones.
    let nxy = textureSample(t_normal, s_mat, i.uv).xy * 2.0 - 1.0;
    let tz = sqrt(max(1.0 - dot(nxy, nxy), 0.0));
    let tn = vec3<f32>(nxy * mat.params.z - plated.slope * tz, tz);
    n = normalize(t * tn.x + b * tn.y + n * tn.z);
    n = shade_begin(mat.shading, mat.shading_more, mat.uv_xform, n, geo, i.tangent, i.world, i.uv);
    let rough = shade_roughness(spec_aa_roughness(n, rough_surface));
    // GTAO, the screen's reflections and bounced light, the contact shadows (ADR 0036).
    let scr = screen_indirect(i.clip.xy, n);

    let v = normalize(g.camera_pos.xyz - i.world);
    let l = normalize(g.sun_dir.xyz);
    let h = normalize(v + l);
    let nv = max(dot(n, v), 1e-4);
    let nl = max(dot(n, l), 0.0);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a = rough * rough;

    // Wet: darker, as water fills the surface's pores (its albedo toward its square).
    let tinted = mix(base.rgb, base_s.rgb * plated.paint.rgb, plated.paint.a);
    let painted = mix(tinted * plated.tone, mat.grime.rgb, plated.grime);
    let albedo = shade_albedo(mix(painted, painted * painted, soaked));
    let f0 = shade_f0(mix(vec3<f32>(0.04), albedo, metal));
    let diffuse_col = albedo * (1.0 - metal);

    var col = vec3<f32>(0.0);
    if (nl > 0.0 || shade_wraps()) {
        // Her shadows (shadows.wgsl), and the face's own: a face turned from the sun gets none
        // of it however its normal map leans, which an item casting no shadow (the arms in
        // first person) would otherwise not show. A model that wraps light round or lets it
        // through (shading_models.wgsl) moves that edge, and looks through the part for it.
        var sh = sun_shadow_at(shade_shadow_from(i.world, geo, l), shade_shadow_normal(geo, l), i.view_z, i.clip.xy)
            * shade_terminator(dot(geo, l));
        // Under a cloud the sun is dimmed as on the sea round her (cloud_sun_shadow).
        if (sh > 0.0) { sh *= cloud_sun_shadow(i.world); }
        sh = min(sh, shade_contact(scr.contact.x, geo, l));
        let f = f_schlick(f0, vh);
        let spec = d_ggx(nh, a) * v_smith(nv, nl, a) * f;
        let kd = (vec3<f32>(1.0) - f) * diffuse_col / PI;
        col += shade_direct((kd + spec) * nl, n, geo, v, l, f0, diffuse_col, rough) * g.sun_color.rgb * shade_shadow(sh);
        // Ice's sparkle (ice.wgsl): its flakes caught by the sun.
        col += plated.glint * g.sun_color.rgb * sh;
    }
    lamp_contact = scr.contact.y;
    lamp_contact_at = ss.lamp;
    col += local_light_radiance(i.clip.xy, i.view_z, i.world, n, geo, v, f0, diffuse_col, rough, i.layers);
    col += plated.glow;
    // Ambient: SH irradiance for diffuse, the sky along the reflection for specular,
    // blurred towards irradiance as roughness grows.
    let irr = sh_irradiance(n);
    let r = reflect(-v, n);
    // The horizon as wide as the mirror's spread up and down there: its lobe's, and the pixel's
    // own spread of directions (common.wgsl's sky_reflected).
    let r_wide = clamp(max(SKY_LOBE * rough * rough, fwidth(r.y)), SKY_HORIZON_LEAST, 0.5);
    let spec_env = mix(sky_reflected(r, r_wide), irr / PI, smoothstep(0.1, 0.8, rough));
    // Horizon occlusion: reflections pointing into the surface see nothing.
    let horizon = clamp(1.0 + dot(r, normalize(i.normal)), 0.0, 1.0);
    // Inside a ship the sky barely reaches (Unity's Inside rendering layer).
    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    var env = spec_env * sky;
    // Inside, the room it is in lit through its openings and by its own bounce (rooms.wgsl,
    // ADR 0045), and over that the room probe mirroring the room (Unity's EyeReflection),
    // fading out at their boxes.
    var room = RoomLit(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    if (inside) {
        room = room_lit(i.world, geo, scr.bent, r);
        env = mix(env, room.env, room.w);
        let pr = probe_reflection(i.world, r, rough);
        env = mix(env, pr.rgb, pr.a);
    }
    // A window's glass (window.wgsl) in the open air mirrors the open air as it is.
    let window = window_kind();
    if (window && !inside) { env = window_mirrored(i.world, r, rough); }
    let spec = shade_env(env_brdf(f0, rough, nv) * horizon * horizon, nv, albedo);
    col += indirect_light(scr, i.world, n, v, albedo, diffuse_col, env, spec, rough, inside, sky, ao, vec4<f32>(room.irr, room.w));
    col += mat.emissive.rgb;
    // Inside her it shows the open air beyond it, as the eye adapted to it sees it.
    if (window && inside) {
        col += window_kept(window_through(i.world, v, normalize(i.normal), i.uv));
    }

    col = apply_fog_lit(col, i.world, sky);
    return hdr_out(col);
}
