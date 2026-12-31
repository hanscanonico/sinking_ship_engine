// Forward PBR (metallic-roughness), cascaded sun shadows, SH ambient, sky reflections, height fog.

#import common
#import oct

#import instances
#import shadow_map
#import probe
#import mirror
@group(0) @binding(5) var linear_clamp: sampler;

#import material

// As material.wgsl's: whether a draw may stand inside her, be lit by lamps, have pixels left out.
override HAS_INSIDE: bool = true;
override HAS_LAMPS: bool = true;
override HAS_CUTS: bool = true;

fn stands_inside(layers: u32) -> bool {
    return HAS_INSIDE && (layers & 2u) != 0u;
}

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    // Its place on a picture baked for the mesh (`Vertex::uv1`); (0, 0) where it has none.
    @location(6) uv1: vec2<f32>,
};
struct VsOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) view_z: f32,
    @location(5) @interpolate(flat) layers: u32,
    // x how wet, below height y (`Wet`, ADR 0016); z 1 wet against the sea, y its reach; -1 a body.
    @location(6) @interpolate(flat) wet: vec3<f32>,
    // Its place this frame and last, unjittered (motion.wgsl): the prepass's velocity.
    @location(7) now: vec4<f32>,
    @location(8) was: vec4<f32>,
    // Its place on the material's wear picture (wear.wgsl).
    @location(9) uv1: vec2<f32>,
    // Its height in its mesh's own space (plating.wgsl).
    @location(10) high: f32,
};

// A wet band fades over WET_EDGE metres; a soaked face is this rough (lib.rs's).
const WET_EDGE: f32 = 0.05;
// Cloth draws the water up this far (m); a body's colour darkens less than her planks.
const WICKS: f32 = 0.09;
const BODY_DARKENS: f32 = 0.6;
// Skin soaks up next to no water: wet, it shines more than it darkens.
const SKIN_DARKENS: f32 = 0.12;
const WET_ROUGHNESS: f32 = 0.12;
// Foam left on her plating: a little blue, or by day it is cream beside the sea's.
const CLUNG_WHITE: vec3<f32> = vec3<f32>(0.79, 0.83, 0.88);
const CLUNG_ROUGH: f32 = 0.5;
// Metres it stands off her where it is whitest.
const CLUNG_HIGH: f32 = 0.004;
// Its white in a dip, which sees less of the sky.
const CLUNG_DIPS: vec3<f32> = vec3<f32>(0.40, 0.48, 0.56);
const CLUNG_STEEPEST: f32 = 0.5;

// `n` leaned by foam that stands `high` metres off her there; asked of every pixel, for its slopes.
fn clung_leans(n: vec3<f32>, world: vec3<f32>, high: f32) -> vec3<f32> {
    let right = dpdx(world);
    let down = dpdy(world);
    let by_right = cross(down, n);
    let by_down = cross(n, right);
    let whole = dot(right, by_right);
    let climbs = (dpdx(high) * by_right + dpdy(high) * by_down) * (sign(whole) / max(abs(whole), 1e-12));
    // Light goes round in it: as steep as it is torn, it was hammered metal.
    return normalize(n - climbs / (1.0 + length(climbs) / CLUNG_STEEPEST));
}

// A hand-made smoothstep, as the height may be 1e30; the live sea read only where `live`.
fn wetness(i: VsOut, live: bool) -> f32 {
    let wet = i.wet;
    if (wet.z > 0.5) {
        if (wet.x <= 0.0) { return 0.0; }
        return wet.x * sea_wetness(i.world, normalize(i.normal), wet.y, i.view_z * 2.0 * g.screen.w, live);
    }
    let height = i.world.y;
    let edge = select(WET_EDGE, WICKS, wet.z < -0.5);
    let t = clamp((wet.y + edge - height) / (2.0 * edge), 0.0, 1.0);
    return wet.x * t * t * (3.0 - 2.0 * t);
}

// Cloth soaks and darkens but never shines as a hard face does.
const WET_CLOTH: f32 = 0.55;
const WET_FILM: f32 = 0.05;
// Under her lamps soaked planks are still read: less than plating by the sea.
const WET_DARKENS: f32 = 0.6;
const WET_WALL_DARKENS: f32 = 0.88;
// How much of a floor's grain a standing film hides.
const FILM_LEVELS: f32 = 0.85;

// Water on varnish mirrors a tenth of what air on it does, and a lamp in it is spread this wide.
const DROWNED_ROUGH: f32 = 0.6;
const DROWNED_MIRRORS: f32 = 0.1;

fn wet_roughness(own: f32, all: Soaked) -> f32 {
    let worn = select(0.0, 1.0, u32(mat.shading.x + 0.5) == SHADE_CLOTH);
    let soft = max(worn, smoothstep(0.82, 0.97, own)) * (1.0 - all.film);
    let aired = mix(own, mix(mix(WET_ROUGHNESS, WET_FILM, all.film), max(WET_CLOTH, own * worn * 0.8), soft), all.wet);
    return mix(aired, max(own, DROWNED_ROUGH), all.drowned);
}

// How wet a body is here, its hair in both passes alike.
fn body_wet(i: VsOut) -> f32 {
    if (i.wet.z > -0.5) { return 0.0; }
    return wetness(i, false);
}

// Lux of a film's soft light on what faces `way`: a hemisphere's round its middle, on bodies alone.
fn soft_light(i: VsOut, way: vec3<f32>) -> vec3<f32> {
    if (i.wet.z > -0.5) { return vec3<f32>(0.0); }
    return g.soft.rgb * mix(g.soft.w, 1.0, 0.5 + 0.5 * dot(way, g.soft_to.xyz));
}

// The cosines between which its edge fades in the wet of an eye.
const SOFT_SEEN: vec2<f32> = vec2<f32>(0.955, 0.985);

// The glint of life in an eye: the screen itself in its cornea, small, bright and the light's hue.
fn soft_in_eye(i: VsOut, way: vec3<f32>) -> vec3<f32> {
    if (i.wet.z > -0.5 || shade.kind != SHADE_EYE) { return vec3<f32>(0.0); }
    let hue = g.soft.rgb / max(max(g.soft.r, max(g.soft.g, g.soft.b)), 1e-6);
    let near = smoothstep(SOFT_SEEN.x, SOFT_SEEN.y, dot(way, g.soft_to.xyz));
    return hue * (g.soft_to.w * near * EYE_CORNEA_ROUGH / shade.lobe_a);
}

// Her own wetness and what the water inside her left, where it ran (ADR 0159).
fn soaked_by_all(i: VsOut, front: bool, live: bool) -> Soaked {
    var all = Soaked(0.0, 0.0, 0.0, 0.0, 0.0);
    let body = i.wet.z < -0.5;
    if (stands_inside(i.layers) && !body) {
        let geo = normalize(i.normal);
        all = soaked_at(i.world, select(-geo, geo, front), i.view_z * 2.0 * g.screen.w, linear_clamp);
    }
    all.dark = all.wet * mix(WET_WALL_DARKENS, WET_DARKENS, smoothstep(0.5, 0.9, abs(i.normal.y)));
    let own = wetness(i, live);
    all.wet = max(all.wet, own);
    let skin = u32(mat.shading.x + 0.5) == SHADE_SKIN;
    let darkens = select(1.0, select(BODY_DARKENS, SKIN_DARKENS, skin), body);
    all.dark = max(all.dark, own * darkens);
    return all;
}

// A wire (ADR 0025) stays this many pixels from its axis at least, so it never breaks up.
const WIRE_LEAST_PX: f32 = 0.6;

// Pushed out to WIRE_LEAST_PX at the axis's distance, so a far wire is drawn a pixel wide.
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

// Each instance's place by its index in one of occlusion.wgsl's lists.
@group(0) @binding(40) var<storage, read> drawn_places: array<u32>;

@vertex
fn vs(v: VsIn, @builtin(instance_index) listed: u32) -> VsOut {
    return placed(v, drawn_places[listed]);
}

fn placed(v: VsIn, ii: u32) -> VsOut {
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
    o.uv1 = v.uv1;
    o.high = v.pos.y;
    o.view_z = -(g.view * world).z;
    o.layers = u32(inst.normal[3].y);
    o.wet = vec3<f32>(inst.normal[3].x, inst.normal[3].z, inst.normal[0].w);
    return o;
}

// Geometric specular AA (Tokuyoshi and Kaplanyan 2021): variance 1 / 2π, the most added to alpha².
const SPEC_AA_VARIANCE: f32 = 0.15915494;
const SPEC_AA_MAX: f32 = 0.18;

// Radians of sky a mirror spreads per GGX alpha, and the least (no hard horizon step).
const SKY_LOBE: f32 = 1.0;
const SKY_HORIZON_LEAST: f32 = 0.004;

// Needs uniform control flow (screen-space derivatives).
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

// Beside the depth: the sea mask, normals and roughness (ADR 0036), and velocity (ADR 0037).
struct PrepassOut {
    // 1 where the nearest surface keeps the sea off (LAYER_NO_SEA), else 0.
    @location(0) mask: vec4<f32>,
    // The shading normal and roughness (indirect.wgsl).
    @location(1) normal: vec4<f32>,
    // Where the pixel was last frame, in UV, less where it is (motion.wgsl).
    @location(2) velocity: vec4<f32>,
};


// Whether the opaque passes leave this out, both alike; `alpha` its picture's.
fn parted(i: VsOut, alpha: f32) -> bool {
    if (!HAS_CUTS) { return false; }
    if (hair_fringed()) {
        let share = hair_cover(i.uv, alpha, body_wet(i));
        return share < hair_core;
    }
    if (mat.emissive.w > 0.0 && alpha < shade_cutoff(mat.emissive.w, mat.shading, i.clip.xy)) {
        return true;
    }
    return fur_parted(i.uv, i.uv1, i.clip.xy);
}

// Depth prepass: alpha-tested materials discard here; every pixel's normal and motion are written.
@fragment
fn fs_depth(i: VsOut, @builtin(front_facing) front: bool) -> PrepassOut {
    if (parted(i, textureSample(t_base, s_mat, i.uv).a * mat.base_color.a)) { discard; }
    var o: PrepassOut;
    o.mask = vec4<f32>(select(0.0, 1.0, (i.layers & 4u) != 0u), 0.0, 0.0, 0.0);
    o.normal = prepass_normal(i, front);
    o.velocity = vec4<f32>(velocity_of(i.now, i.was), 0.0, 0.0);
    return o;
}

// rg the folded normal (without the plating's relief), b roughness worn and wet, a 1 inside her.
fn prepass_normal(i: VsOut, front: bool) -> vec4<f32> {
    var n = normalize(i.normal);
    if (!front) { n = -n; }
    let t = normalize(i.tangent.xyz - n * dot(n, i.tangent.xyz));
    let b = cross(n, t) * handed(i.tangent.w);
    let nxy = textureSample(t_normal, s_mat, i.uv).xy * 2.0 - 1.0;
    let tz = sqrt(max(1.0 - dot(nxy, nxy), 0.0));
    let tn = vec3<f32>(nxy * mat.params.z, tz);
    let soaked = soaked_by_all(i, front, false);
    let sn = normalize(mix(normalize(t * tn.x + b * tn.y + n * tn.z), n, soaked.film * FILM_LEVELS));
    let orm = textureSample(t_orm, s_mat, i.uv);
    // The sea's cascades are summed after the prepass: its mean level stands for them here.
    var rough_own = orm.g * mat.params.y;
    // Its baked wear, as the lit pass has it: the reflections are traced by this roughness.
    if (mat.wear.x > 0.0) {
        rough_own = wear_roughness(rough_own, wear_at(i.uv1, i.uv));
    }
    let rough = clamp(wet_roughness(rough_own, soaked), 0.045, 1.0);
    return vec4<f32>(oct_encode(sn), rough, select(0.0, 1.0, stands_inside(i.layers)));
}


@fragment
fn fs(i: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base = textureSample(t_base, s_mat, i.uv);
    if (parted(i, base.a * mat.base_color.a)) { discard; }
    return lit_at(i, front, base);
}

// As the see-through pass has them (record.rs's `begin_clear`).
struct FringeOut {
    @location(0) color: vec4<f32>,
    @location(1) reactive: vec4<f32>,
    @location(2) velocity: vec4<f32>,
};

// Of a lamp's shadow, the taps each of several strands over a pixel takes.
const FRINGE_TAPS: u32 = 2u;

// What `parted` left out of hair, blended over the finished picture by how much it covers.
@fragment
fn fs_fringe(i: VsOut, @builtin(front_facing) front: bool) -> FringeOut {
    let base = textureSample(t_base, s_mat, i.uv);
    let share = hair_cover(i.uv, base.a * mat.base_color.a, body_wet(i));
    if (share < 0.004) { discard; }
    var o: FringeOut;
    lamp_taps = FRINGE_TAPS;
    o.color = vec4<f32>(lit_at(i, front, base).rgb, share);
    o.velocity = vec4<f32>(velocity_of(i.now, i.was), 0.0, select(0.0, 1.0, share > HAIR_MOVES));
    return o;
}

fn lit_at(i: VsOut, front: bool, picture: vec4<f32>) -> vec4<f32> {
    var base_s = picture;
    var orm = textureSample(t_orm, s_mat, i.uv);
    var other: OtherSide;
    if (is_ice()) {
        other = other_side(i.uv, i.uv1, i.tangent.w, i.world, normalize(i.normal));
        base_s = mix(base_s, textureSampleGrad(t_base, s_mat, other.uv, other.dx, other.dy), other.share);
        orm = mix(orm, textureSampleGrad(t_orm, s_mat, other.uv, other.dx, other.dy), other.share);
    }
    let base = base_s * mat.base_color;
    let plated = detail_at(i.uv, i.high, i.world, normalize(i.normal), i.tangent.w, other.share);
    var ao = mix(1.0, orm.r, mat.params.w) * plated.ao;
    let soaked = soaked_by_all(i, front, true);
    let finished = plated.finish.x * select(1.0, orm.g, is_ice());
    var rough_own = mix(orm.g * mat.params.y + plated.rough, finished, plated.finish.z);
    var metal_own = mix(orm.b * mat.params.x, plated.finish.y, plated.finish.z);
    let tinted = mix(base.rgb, base_s.rgb * plated.paint.rgb, plated.paint.a);
    var painted = mix(tinted * plated.tone, mat.grime.rgb, plated.grime);
    // Its baked wear (wear.wgsl), on a uniform branch: a material with none reads no picture.
    if (mat.wear.x > 0.0) {
        let worn = wear_at(i.uv1, i.uv);
        ao *= worn.open;
        rough_own = wear_roughness(rough_own, worn);
        metal_own = wear_metal(metal_own, worn);
        painted = wear_paint(painted, worn);
    }
    // Foam the sea left on her, over her paint (ADR 0617).
    let clung = select(0.0, foam_clung, i.wet.z > 0.5);
    metal_own *= 1.0 - clung;
    let rough_surface = clamp(mix(wet_roughness(rough_own, soaked), CLUNG_ROUGH, clung), 0.045, 1.0);
    let metal = clamp(metal_own, 0.0, 1.0);

    var n = normalize(i.normal);
    if (!front) { n = -n; }
    // The face's own normal, on the eye's side: what the sun and the lamps are held to.
    let geo = n;
    let t = normalize(i.tangent.xyz - n * dot(n, i.tangent.xyz));
    let b = cross(n, t) * handed(i.tangent.w);
    // Z rebuilt from XY, so two-channel (BC5) normal maps work as well as RGB ones.
    var nxy = textureSample(t_normal, s_mat, i.uv).xy * 2.0 - 1.0;
    if (is_ice()) { nxy = other_leans(other, nxy, t, b); }
    let tz = sqrt(max(1.0 - dot(nxy, nxy), 0.0));
    let tn = vec3<f32>(nxy * mat.params.z - plated.slope * tz, tz);
    n = normalize(t * tn.x + b * tn.y + n * tn.z);
    n = normalize(mix(n, geo, soaked.film * FILM_LEVELS));
    n = normalize(n + cross(vec3<f32>(0.0, 1.0, 0.0), geo) * soaked.sheds);
    let heaped = clung_leans(normalize(mix(n, geo, clung)), i.world, CLUNG_HIGH * clung * (0.5 + 2.0 * foam_clung_stands));
    if (clung > 0.0) { n = heaped; }
    let own = figure_detail(n, i.world, i.uv, i.uv1, i.tangent.w, painted, soaked.wet);
    n = own.n;
    painted = own.albedo;
    n = shade_begin(mat.shading, mat.shading_more, mat.uv_xform, n, geo, i.tangent, i.world, i.uv, own.wet);
    shade_strand(base_s.rgb * own.tone);
    let rough = shade_roughness(spec_aa_roughness(n, rough_surface));
    // GTAO, the screen's reflections and bounced light, the contact shadows (ADR 0036).
    var scr = screen_indirect(i.clip.xy, n);

    let v = normalize(g.camera_pos.xyz - i.world);
    let l = normalize(g.sun_dir.xyz);
    let h = normalize(v + l);
    let nv = max(dot(n, v), 1e-4);
    let nl = max(dot(n, l), 0.0);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    // A film's key is a wide screen: its glint on her steel is as wide, not a point's.
    let a = rough * rough + 0.5 * g.sun_dir.w * air.eye.w;

    // Wet: darker, as water fills the surface's pores (its albedo toward its square).
    let foamed = mix(CLUNG_DIPS, CLUNG_WHITE, foam_clung_stands);
    let albedo = shade_albedo(mix(mix(painted, painted * painted, soaked.dark), foamed, clung));
    let aired = mix(1.0, DROWNED_MIRRORS, soaked.drowned * (1.0 - metal));
    let f0 = shade_f0(mix(vec3<f32>(0.04 * aired), albedo, metal));
    let diffuse_col = albedo * (1.0 - metal);

    var touched = scr.contact;
    let least = shade_shadow_least();
    if (least > 0.0) { touched = contact_spread(i.clip.xy, least, shadow_turn(i.clip.xy)); }
    var col = vec3<f32>(0.0);
    // Inside a ship the sky barely reaches (Unity's Inside rendering layer).
    let inside = stands_inside(i.layers);
    if (nl > 0.0 || shade_wraps()) {
        under_decks = inside && !shade_wraps();
        // A face turned from the sun gets none however its normal map leans; wrapping moves that.
        var sh = sun_shadow_soft(shade_shadow_from(i.world, geo, l), shade_shadow_normal(geo, l), i.view_z, i.clip.xy, shade_shadow_least())
            * shade_terminator(dot(geo, l));
        // Under a cloud the sun is dimmed as on the sea round her (cloud_sun_shadow).
        if (sh > 0.0) { sh *= cloud_sun_shadow(i.world); }
        sh = min(sh, shade_contact(touched.x, geo, l));
        let f = f_schlick(f0, vh);
        let spec = d_ggx(nh, a) * v_smith(nv, nl, a) * f;
        let kd = (vec3<f32>(1.0) - f) * diffuse_col / PI;
        col += shade_direct((kd + spec) * nl, n, geo, v, l, f0, diffuse_col, rough) * g.sun_color.rgb * shade_shadow(sh);
        // Ice's sparkle (ice.wgsl): its flakes caught by the sun.
        col += plated.glint * g.sun_color.rgb * sh;
    }
    lamp_contact = touched.y;
    lamp_contact_at = ss.lamp;
    under_bodies = i.wet.z > -0.5;
    if (HAS_LAMPS) {
        col += local_light_radiance(i.clip.xy, i.view_z, i.world, n, geo, v, f0, diffuse_col, rough, i.layers);
    }
    col += plated.glow;
    // Ambient: SH irradiance for diffuse, the sky along the reflection, blurred as roughness grows.
    let irr = sh_irradiance(n);
    let r = reflect(-v, n);
    // The horizon as wide as the mirror's lobe and the pixel's own spread (sky_reflected).
    let r_wide = clamp(max(SKY_LOBE * rough * rough, fwidth(r.y)), SKY_HORIZON_LEAST, 0.5);
    let spec_env = mix(sky_reflected(r, r_wide), irr / PI, smoothstep(0.1, 0.8, rough));
    // Horizon occlusion: reflections pointing into the surface see nothing.
    let horizon = clamp(1.0 + dot(r, normalize(i.normal)), 0.0, 1.0);
    let sky = select(1.0, g.sky_params.w, inside);
    var env = spec_env * sky;
    // Inside: its room lit through its openings (ADR 0045), then its probe (Unity's EyeReflection).
    var room = RoomLit(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    if (inside) {
        room = room_lit(i.world, geo, scr.bent, r, rooms_near(i.clip.xy, i.view_z));
        env = mix(env, room.env, room.w);
        let pr = probe_reflection(i.world, r, rough);
        env = mix(env, pr.rgb, pr.a);
    }
    // A window's glass (window.wgsl) in the open air mirrors the open air as it is.
    let window = window_kind();
    if (window && !inside) { env = window_mirrored(i.world, r, rough); }
    // A mirror's glass shows its picture (ADR 0189), not the screen's echo of the room.
    let glass = mirror_seen(i.world, geo, reflect(-v, geo), rough);
    env = mix(env, glass.rgb, glass.a);
    scr.ssr *= 1.0 - glass.a;
    let spec = shade_env(env_brdf(f0, rough, nv) * (horizon * horizon * aired), nv, albedo);
    env += soft_light(i, r) / PI + soft_in_eye(i, r);
    col += indirect_light(scr, i.world, n, v, albedo, diffuse_col, env, spec, rough, inside, sky, ao, vec4<f32>(room.irr, room.w), soft_light(i, n));
    var glow = mat.emissive.rgb;
    if (window) { glow *= window_lit(v, geo, t, i.uv, fwidth(i.uv)); }
    col += glow;
    // Inside her it shows the open air beyond it, as the eye adapted to it sees it.
    if (window && inside) {
        col += window_kept(window_through(i.world, v, normalize(i.normal), i.uv));
    }

    // A room's air shows in the room's own light: in the sky's, its dark corners turned navy.
    let bright = max(dot(room.irr, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-9);
    let fog = fog_lit(i.world, sky);
    col = mix(col, fog.rgb * mix(vec3<f32>(1.0), room.irr / bright, room.w), fog.a);
    return hdr_out(col);
}

// What its stages draw with, put after them (naga orders a module by first use).
#import lights
#import lit
#import shading_models
#import figure_detail
#import ice
#import wear
#import window
#import screen
#import indirect
#import motion
#import shadows
#import rooms
#import sea_wash
#import wet_map
