// See-through surfaces (ADR 0028), appended to pbr.wgsl: its vertex stage, its material, its
// sun, sky, probe and lamps. Drawn after the opaque scene, the sea and the sky, back to front,
// the depth tested and never written, premultiplied alpha over the HDR target.
//
// Water reads the scene behind it from copies of the lit pass's colour and the prepass's depth:
// it bends the view through its rippled face, takes away what the water the view crosses
// absorbs (Beer-Lambert), adds the light its body scatters, and mirrors the room and the sky by
// Fresnel; it writes its whole pixel. Glass is thin: its body covers base_color.a of what is
// behind it, and what it mirrors is added over that, not scaled by the cover.

@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_depth: texture_depth_2d;
@group(2) @binding(2) var scene_sampler: sampler;

// The kinds in Material.see_absorb.w (lib.rs's `Surface::packed`).
const SEE_WATER: f32 = 2.0;

// Water's index of refraction, and its reflectance head on.
const WATER_IOR: f32 = 1.333;
const WATER_F0: f32 = 0.02;
// The most water a view is taken to cross, metres: past it only the body shows.
const WATER_DEEPEST: f32 = 30.0;
// How far the bent view is followed under the face to find what it sees, at most, metres.
const WATER_BEND_REACH: f32 = 4.0;
// The most a pixel's murk is blurred over, in pixels.
const WATER_MURK_PX: f32 = 8.0;
// How many ripples run on it.
const RIPPLES: u32 = 5u;
// The scum along its edge, and how much of the pixel it covers at its edge at most.
const SCUM: vec3<f32> = vec3<f32>(0.42, 0.45, 0.40);
const SCUM_COVER: f32 = 0.6;

// The opaque scene at a point of the screen (uv): its point in the world (xyz) and 1, or 0 in w
// where nothing was drawn (the sky; reverse Z clears to 0, infinitely far).
fn scene_at(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene_depth));
    let px = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - vec2<i32>(1));
    let z = textureLoad(scene_depth, px, 0);
    if (z <= 0.0) {
        return vec4<f32>(0.0);
    }
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = g.inv_view_proj * vec4<f32>(ndc, z, 1.0);
    return vec4<f32>(h.xyz / h.w, 1.0);
}

// Where a point of the world falls on the screen (uv), and whether it is in front of the eye.
fn screen_of(p: vec3<f32>) -> vec3<f32> {
    let c = g.view_proj * vec4<f32>(p, 1.0);
    if (c.w <= 1e-4) {
        return vec3<f32>(0.0);
    }
    return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, 1.0);
}

struct Ripples {
    // The slope of the face (d height / d x, d height / d z).
    slope: vec2<f32>,
    // The variance of the slopes too fine for the pixel, for the roughness.
    lost: f32,
};

// The ripples on still water at `xz` (world) at `t` seconds of the match: RIPPLES waves, the
// first `longest` metres long, each next one 0.62 as long, 0.85 as steep and turned by the
// golden angle, running as capillary-gravity waves do; together about `steep` at their steepest. A wave from a tenth to a quarter of its length a
// pixel (`foot`, metres) fades out and gives its slopes to the roughness instead (as the sea's).
fn water_ripples(xz: vec2<f32>, t: f32, longest: f32, steep: f32, foot: f32) -> Ripples {
    var r: Ripples;
    r.slope = vec2<f32>(0.0);
    r.lost = 0.0;
    var len = longest;
    var s = steep * 0.3;
    for (var k = 0u; k < RIPPLES; k = k + 1u) {
        let a = f32(k) * 2.39996 + 0.7;
        let dir = vec2<f32>(cos(a), sin(a));
        let wk = 2.0 * PI / len;
        let omega = sqrt(9.81 * wk + 7.4e-5 * wk * wk * wk);
        let keep = 1.0 - smoothstep(0.1, 0.25, foot / len);
        // Counted in turns and kept to the last one, so cos is never asked for an angle of
        // thousands of radians far along her or late in a match.
        let turns = dot(dir, xz) / len - omega / (2.0 * PI) * t + f32(k) * 0.27;
        r.slope += dir * (s * keep * cos(2.0 * PI * fract(turns)));
        r.lost += 0.5 * s * s * (1.0 - keep);
        len *= 0.62;
        s *= 0.85;
    }
    return r;
}

// The sky (dimmed inside her) and, inside her, her room lit through its openings (`room`,
// rooms.wgsl) and the room probe along `r`, as a smooth or rough face at `world` mirrors them;
// `geo` the face's own normal, for what reflects into it.
fn clear_mirrored(world: vec3<f32>, r: vec3<f32>, geo: vec3<f32>, rough: f32, layers: u32, room: RoomLit) -> vec3<f32> {
    let inside = (layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    var env = mix(sky_radiance(r), sh_irradiance(r) / PI, smoothstep(0.1, 0.8, rough)) * sky;
    if (inside) {
        env = mix(env, room.env, room.w);
        let pr = probe_reflection(world, r, rough);
        env = mix(env, pr.rgb, pr.a);
    }
    let horizon = clamp(1.0 + dot(r, geo), 0.0, 1.0);
    return env * horizon * horizon;
}

// The room a see-through face inside her is in, lit through its openings (rooms.wgsl); none in
// the open air.
fn clear_room(world: vec3<f32>, geo: vec3<f32>, r: vec3<f32>, inside: bool) -> RoomLit {
    if (inside) {
        return room_lit(world, geo, geo, r);
    }
    return RoomLit(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
}

// The sun's light on a face at `world` (geo its own normal) past her shadows and the clouds.
fn clear_sun(world: vec3<f32>, geo: vec3<f32>, view_z: f32) -> f32 {
    var sh = shadow_factor(world, geo, view_z);
    if (sh > 0.0) { sh *= cloud_sun_shadow(world); }
    return sh;
}

// GGX glint of the sun on a face of normal `n`, reflectance `f0` head on.
fn clear_glint(n: vec3<f32>, v: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let l = normalize(g.sun_dir.xyz);
    let nl = max(dot(n, l), 0.0);
    if (nl <= 0.0) { return vec3<f32>(0.0); }
    let h = normalize(v + l);
    let a = rough * rough;
    let spec = d_ggx(max(dot(n, h), 0.0), a) * v_smith(max(dot(n, v), 1e-4), nl, a) * f_schlick(f0, max(dot(v, h), 0.0));
    return spec * g.sun_color.rgb * nl;
}

// Fresnel of the view on a rough face (Lagarde's rough Schlick, as the sea's).
fn clear_fresnel(f0: f32, nv: f32, rough: f32) -> f32 {
    let a = rough * rough;
    return f0 + (max(1.0 - a, f0) - f0) * pow(1.0 - nv, 5.0);
}

// The most steps water's reflection marches across the screen.
const WATER_MIRROR_STEPS: u32 = 48u;

// What water mirrors on the screen (ADR 0036): its reflection marched through the nearest-depth
// pyramid and read from the lit pass's colour (rgb, as lit, not pre-exposed), and how far to
// believe it (a); none off the screen, on the sky or with the screen's reflections off.
fn water_screen_mirror(world: vec3<f32>, r: vec3<f32>) -> vec4<f32> {
    if (ss.on.y <= 0.0 || capturing()) {
        return vec4<f32>(0.0);
    }
    let s0 = ss_project(world);
    let end = ss_segment(world, r, 1.0);
    if (s0.w < 0.5 || end.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let hit = ss_trace(s0.xyz, end.xyz - s0.xyz, 0, WATER_MIRROR_STEPS, 1e30);
    if (hit.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let met = ss_hit(hit.xyz, s0.xy, ss.ssr.x + ss.ssr.y * ss_view_depth(hit.z));
    if (met.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    let c = textureSampleLevel(scene_color, scene_sampler, hit.xy, 0.0).rgb / pre_exposure();
    return vec4<f32>(c, met.w * ss.on.y);
}

fn water_out(i: VsOut, front: bool, foot: f32) -> vec4<f32> {
    // Seen from under its face (an eye under water): not drawn, as before.
    if (!front) { discard; }
    let geo = normalize(i.normal);
    let to_eye = g.camera_pos.xyz - i.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let absorb = mat.see_absorb.rgb;
    let scatter = mat.see_scatter.rgb;
    let shape = mat.see_shape;

    // Its face: the ripples on the match's clock, their lost slopes widening the roughness.
    let rip = water_ripples(i.world.xz, g.clock.x, shape.z, shape.y, foot);
    let n = normalize(geo + vec3<f32>(-rip.slope.x, 0.0, -rip.slope.y));
    let still = clamp(mat.params.y, 0.02, 1.0);
    let rough = clamp(sqrt(sqrt(still * still * still * still + 2.0 * rip.lost)), 0.02, 1.0);

    // What lies behind it straight on, and how much water the view crosses to it.
    let uv0 = i.clip.xy * g.screen.zw;
    let straight = scene_at(uv0);
    let thick0 = select(WATER_DEEPEST, min(distance(i.world, straight.xyz), WATER_DEEPEST), straight.w > 0.5);
    // The view bent at the face and followed as far as the water it crosses straight on, found
    // again on the screen; kept unless what lies there stands in front of the water (a leg out
    // of it) or off the screen.
    let bent = normalize(mix(-v, refract(-v, n, 1.0 / WATER_IOR), shape.x));
    let reach = screen_of(i.world + bent * min(thick0, WATER_BEND_REACH));
    var uv = uv0;
    var behind = straight;
    if (reach.z > 0.5 && all(reach.xy >= vec2<f32>(0.0)) && all(reach.xy <= vec2<f32>(1.0))) {
        let there = scene_at(reach.xy);
        if (there.w < 0.5 || distance(g.camera_pos.xyz, there.xyz) > dist) {
            uv = reach.xy;
            behind = there;
        }
    }
    let thick = select(WATER_DEEPEST, min(distance(i.world, behind.xyz), WATER_DEEPEST), behind.w > 0.5);
    let through = exp(-absorb * thick);

    // What is behind, blurred by the murk over as many metres as the water it crosses scatters
    // it, seen at its distance (the focal length from view_proj's second row, as pbr.wgsl's).
    let focal = length(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
    let px = min(mat.see_scatter.w * thick * focal * 0.5 * g.screen.y / max(dist + thick, 0.1), WATER_MURK_PX);
    let o = px * g.screen.zw;
    var bg = textureSampleLevel(scene_color, scene_sampler, uv, 0.0).rgb * 0.4;
    bg += textureSampleLevel(scene_color, scene_sampler, uv + vec2<f32>(o.x, 0.5 * o.y), 0.0).rgb * 0.15;
    bg += textureSampleLevel(scene_color, scene_sampler, uv - vec2<f32>(o.x, 0.5 * o.y), 0.0).rgb * 0.15;
    bg += textureSampleLevel(scene_color, scene_sampler, uv + vec2<f32>(-0.5 * o.x, o.y), 0.0).rgb * 0.15;
    bg += textureSampleLevel(scene_color, scene_sampler, uv + vec2<f32>(0.5 * o.x, -o.y), 0.0).rgb * 0.15;

    // Its edge: where the scene straight behind lies within `contact` under its face (a wall,
    // a leg, a floor coming out of it), a broken line of scum.
    let under = select(WATER_DEEPEST, dot(i.world - straight.xyz, geo), straight.w > 0.5);
    let edge = 1.0 - smoothstep(0.0, shape.w, max(under, 0.0));
    let broken = cloud_noise(i.world.xz * 14.0 + vec2<f32>(0.0, g.clock.x * 0.05));
    let cover = SCUM_COVER * edge * (0.4 + 0.6 * broken);

    // Its light: the room and sky it mirrors, the sun's and the lamps' glints, and its body
    // (and the scum) lit by the sky's irradiance, the sun and the lamps.
    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    let nv = max(dot(n, v), 1e-4);
    let fv = clear_fresnel(WATER_F0, nv, rough);
    let r = reflect(-v, n);
    let body = scatter * (vec3<f32>(1.0) - through) * (1.0 - cover) + SCUM * cover;
    let sun = clear_sun(i.world, geo, i.view_z);
    let l = normalize(g.sun_dir.xyz);
    let room = clear_room(i.world, geo, r, inside);
    let falling = mix(sh_irradiance(geo) * sky, room.irr, room.w) / PI + g.sun_color.rgb * max(dot(geo, l), 0.0) * sun / PI;
    let on_screen = water_screen_mirror(i.world, r);
    var lit = mix(clear_mirrored(i.world, r, geo, rough, i.layers, room), on_screen.rgb, on_screen.a) * fv;
    lit += clear_glint(n, v, vec3<f32>(WATER_F0), rough) * sun;
    lit += body * falling * (1.0 - fv);
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, n, geo, v, vec3<f32>(WATER_F0), body, rough, i.layers);
    lit += mat.emissive.rgb;

    // What comes through from behind, already lit, fogged and pre-exposed; the fog in front of
    // the water lies over the rest.
    let passed = through * (1.0 - fv) * (1.0 - cover);
    let fog = fog_lit(i.world, sky);
    let hidden = 1.0 - dot(passed, vec3<f32>(0.2126, 0.7152, 0.0722));
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a * hidden;
    return vec4<f32>(min(own * pre_exposure() + bg * passed, vec3<f32>(60000.0)), 1.0);
}

fn glass_out(i: VsOut, front: bool, base: vec4<f32>, aa_rough: f32) -> vec4<f32> {
    var geo = normalize(i.normal);
    if (!front) { geo = -geo; }
    let v = normalize(g.camera_pos.xyz - i.world);
    let cover = clamp(base.a, 0.0, 1.0);
    let rough = clamp(aa_rough, 0.02, 1.0);
    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    let nv = max(dot(geo, v), 1e-4);
    let fv = clear_fresnel(0.04, nv, rough);
    let body = base.rgb * cover;
    let sun = clear_sun(i.world, geo, i.view_z);
    let l = normalize(g.sun_dir.xyz);
    let room = clear_room(i.world, geo, reflect(-v, geo), inside);
    let falling = mix(sh_irradiance(geo) * sky, room.irr, room.w) / PI + g.sun_color.rgb * max(dot(geo, l), 0.0) * sun / PI;
    var lit = clear_mirrored(i.world, reflect(-v, geo), geo, rough, i.layers, room) * fv;
    lit += clear_glint(geo, v, vec3<f32>(0.04), rough) * sun;
    lit += body * falling * (1.0 - fv);
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, geo, geo, v, vec3<f32>(0.04), body, rough, i.layers);
    lit += mat.emissive.rgb;
    // How much of what is behind it it hides: its body's cover, and what it mirrors.
    let alpha = 1.0 - (1.0 - cover) * (1.0 - fv);
    let fog = fog_lit(i.world, sky);
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a * alpha;
    return vec4<f32>(min(own * pre_exposure(), vec3<f32>(60000.0)), alpha);
}

// What a see-through face writes: its light over the HDR target, and how much of the pixel it
// covers into the reactive mask that keeps TAA's history short there (ADR 0037).
struct ClearOut {
    @location(0) color: vec4<f32>,
    @location(1) reactive: vec4<f32>,
};

@fragment
fn fs_clear(i: VsOut, @builtin(front_facing) front: bool) -> ClearOut {
    // What needs the pixel's neighbours, worked out before any branch: the face's footprint
    // (metres a pixel, for the ripples), glass's picture and its anti-aliased roughness.
    let foot = max(length(dpdx(i.world)), length(dpdy(i.world)));
    let base = textureSample(t_base, s_mat, i.uv) * mat.base_color;
    let aa_rough = spec_aa_roughness(normalize(i.normal), mat.params.y);
    var c: vec4<f32>;
    if (mat.see_absorb.w > SEE_WATER - 0.5) {
        c = water_out(i, front, foot);
    } else {
        c = glass_out(i, front, base, aa_rough);
    }
    return ClearOut(c, vec4<f32>(c.a));
}
