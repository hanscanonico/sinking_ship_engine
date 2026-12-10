// See-through surfaces (ADR 0028) on pbr.wgsl's stages, back to front, premultiplied over the
// HDR target, depth tested, never written. Water refracts and absorbs the lit pass's copy and
// writes its whole pixel; glass covers base_color.a, its mirror added on top, not scaled by it.

#import pbr
#import common
#import lights
#import lit
#import material
#import probe
#import rooms
#import screen
#import shadows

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
// How many times the bent view is looked for behind the water, each half as far as the last.
const BEND_TRIES: u32 = 3u;
// How many ripples run on it.
const RIPPLES: u32 = 5u;
// The scum along its edge, and how much of the pixel it covers at its edge at most.
const SCUM: vec3<f32> = vec3<f32>(0.42, 0.45, 0.40);
const SCUM_COVER: f32 = 0.6;
// How wide across its face the scum lies where a floor comes out of it gently, metres, and the
// least, in pixels; the most a pixel's change of depth is believed (past it, another surface).
const SCUM_WIDE: f32 = 0.05;
const SCUM_PX: f32 = 2.0;
const EDGE_STEP_MOST: f32 = 0.05;
// Its edge thins to nothing over this share of the scum's band, never over less than so many
// pixels: no hard cut where it meets a wall or a floor.
const EDGE_THIN: f32 = 0.5;
const EDGE_PX: f32 = 1.5;
// Its ripples run in groups GROUP times the longest across, each from GROUP_LOW to twice less
// GROUP_LOW as steep as the mean, their crests bent by GROUP_BEND of a turn at most.
const GROUP: f32 = 2.7;
const GROUP_LOW: f32 = 0.45;
const GROUP_BEND: f32 = 0.35;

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

// Ripples on still water at world `xz`, `t` s in: RIPPLES capillary-gravity waves in drifting
// groups, the first `longest` m, each next 0.62 as long, 0.85 as steep, turned by the golden
// angle, about `steep` at most; fading into roughness as a pixel (`foot`) nears a quarter of one.
fn water_ripples(xz: vec2<f32>, t: f32, longest: f32, steep: f32, foot: f32) -> Ripples {
    var r: Ripples;
    r.slope = vec2<f32>(0.0);
    r.lost = 0.0;
    var len = longest;
    var s = steep * 0.3;
    let wide = max(longest * GROUP, 1e-3);
    let ga = cloud_noise(xz / wide + vec2<f32>(t * 0.031, 7.3 - t * 0.017));
    let gb = cloud_noise(xz / (wide * 0.61) + vec2<f32>(41.7 + t * 0.023, t * 0.029));
    for (var k = 0u; k < RIPPLES; k = k + 1u) {
        let a = f32(k) * 2.39996 + 0.7;
        let dir = vec2<f32>(cos(a), sin(a));
        let wk = 2.0 * PI / len;
        let omega = sqrt(9.81 * wk + 7.4e-5 * wk * wk * wk);
        let keep = 1.0 - smoothstep(0.1, 0.25, foot / len);
        // Its group: each wave weighs the two noises its own way.
        let share = fract(f32(k) * 0.618 + 0.2);
        let group = mix(ga, gb, share);
        let high = s * (GROUP_LOW + 2.0 * (1.0 - GROUP_LOW) * group);
        let bend = GROUP_BEND * (mix(gb, ga, share) - 0.5) * 2.0;
        // Counted in turns and kept to the last one, so cos is never asked for an angle of
        // thousands of radians far along her or late in a match.
        let turns = dot(dir, xz) / len - omega / (2.0 * PI) * t + f32(k) * 0.27 + bend;
        r.slope += dir * (high * keep * cos(2.0 * PI * fract(turns)));
        r.lost += 0.5 * high * high * (1.0 - keep);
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
    return f0 + (max(1.0 - a, f0) - f0) * pow(saturate(1.0 - nv), 5.0);
}

// The most steps water's reflection marches across the screen.
const WATER_MIRROR_STEPS: u32 = 48u;

// What water mirrors on the screen (ADR 0036): its reflection marched through the nearest-depth
// pyramid and read from the lit pass's colour (rgb, as lit, not pre-exposed), and how far to
// believe it (a); none off the screen, on the sky or with the transparent reflections off.
fn water_screen_mirror(world: vec3<f32>, r: vec3<f32>) -> vec4<f32> {
    if (ss.clear.x <= 0.0 || capturing()) {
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
    return vec4<f32>(c, met.w * ss.clear.x);
}

// Flowing water (ADR 0055; lib.rs's `Flow`): a flow map's two copies, each carried downstream
// for FLOW_PERIOD s then restarted while it weighs nothing, never faster than
// FLOW_CARRIED_MOST m/s (faster water only chops more), so neither is carried far.
const FLOW_PERIOD: f32 = 1.6;
const FLOW_CARRIED_MOST: f32 = 2.5;
// At FLOW_CHOPPY m/s and over, its ripples are half as long as still water's and FLOW_STEEPER
// times as steep.
const FLOW_CHOPPY: f32 = 2.0;
const FLOW_STEEPER: f32 = 3.0;
// Whitewater: its colour (linear); on a body how wide its patches are and the lace they break
// into (metres), on a sheet how wide and how long its streaks.
const WHITEWATER: vec3<f32> = vec3<f32>(0.80, 0.84, 0.84);
const FOAM_PATCH: f32 = 1.1;
const FOAM_LACE: f32 = 0.16;
const STREAK: vec2<f32> = vec2<f32>(0.09, 1.2);
// The most of a face whitewater covers, froth's own cover, and the softness of its edges.
const FOAM_MOST: f32 = 0.7;
const FROTH_COVER: f32 = 0.62;
const FOAM_SOFT: f32 = 0.12;
// How far the view through a falling sheet is followed to find what it bends to, metres.
const SHEET_BEND_REACH: f32 = 0.5;

struct Face {
    // Its normal, rippled; the variance of the slopes too fine for the pixel.
    n: vec3<f32>,
    lost: f32,
    // How much of it whitewater covers (0..1), and how much of it there is (1 but at a sheet's
    // ragged edges and past a round froth's rim).
    white: f32,
    keep: f32,
};

// Whitewater's pattern at `p` (metres on its face's axes), in [0, 1]: patches `wide` across
// broken into lace `lace` across (each scaled per axis, for a sheet's streaks).
fn foam_noise(p: vec2<f32>, wide: vec2<f32>, lace: vec2<f32>) -> f32 {
    let coarse = cloud_noise(p / wide);
    let fine = 0.6 * cloud_noise(p / lace + vec2<f32>(17.1, 5.3))
        + 0.4 * cloud_noise(p / (lace * 0.45) + vec2<f32>(3.7, 29.1));
    return 0.55 * coarse + 0.45 * fine;
}

// A water's face at a fragment: rippled, still or as it flows (`see_flow`), and its
// whitewater. Still water's ripples run on the world's level, as they always have.
fn water_face(i: VsOut, geo: vec3<f32>, foot: f32) -> Face {
    let shape = mat.see_shape;
    let kind = mat.see_flow.x;
    let t = g.clock.x;
    var f: Face;
    f.white = 0.0;
    f.keep = 1.0;
    if (kind < 0.5) {
        let rip = water_ripples(i.world.xz, t, shape.z, shape.y, foot);
        f.n = normalize(geo + vec3<f32>(-rip.slope.x, 0.0, -rip.slope.y));
        f.lost = rip.lost;
        return f;
    }
    let sheet = kind > 1.5 && kind < 2.5;
    let froth = kind > 2.5;
    let speed = max(i.tangent.w, 0.0);

    // The axes its pattern lies on: a level face the world's x and z, its flow a vector in
    // them; a sheet its own, across it and down it, its flow straight down it.
    var across = vec3<f32>(1.0, 0.0, 0.0);
    var along = vec3<f32>(0.0, 0.0, 1.0);
    var flow = vec2<f32>(0.0);
    if (sheet) {
        let down = i.tangent.xyz - geo * dot(i.tangent.xyz, geo);
        along = select(normalize(cross(geo, vec3<f32>(1.0, 0.0, 0.0))), normalize(down), dot(down, down) > 1e-8);
        across = cross(along, geo);
        flow = vec2<f32>(0.0, speed);
    } else {
        let level = vec2<f32>(i.tangent.x, i.tangent.z);
        let l = length(level);
        flow = select(vec2<f32>(0.0), level / max(l, 1e-6) * speed, l > 1e-4);
    }
    let p = vec2<f32>(dot(i.world, across), dot(i.world, along));

    // The two copies, where each has been carried from, and how much each weighs.
    let carried = flow * min(1.0, FLOW_CARRIED_MOST / max(length(flow), 1e-4));
    let phase0 = fract(t / FLOW_PERIOD);
    let phase1 = fract(t / FLOW_PERIOD + 0.5);
    let w0 = 1.0 - abs(2.0 * phase0 - 1.0);
    let w1 = 1.0 - w0;
    let q0 = p - carried * (phase0 * FLOW_PERIOD);
    let q1 = p - carried * (phase1 * FLOW_PERIOD) + vec2<f32>(0.37, 0.71) * shape.z;

    // Its ripples, choppier the faster it goes.
    let fast = clamp(length(flow) / FLOW_CHOPPY, 0.0, 1.0);
    let len = shape.z * (1.0 - 0.5 * fast);
    let steep = shape.y * (1.0 + (FLOW_STEEPER - 1.0) * fast);
    let r0 = water_ripples(q0, t, len, steep, foot);
    let r1 = water_ripples(q1, t, len, steep, foot);
    let slope = r0.slope * w0 + r1.slope * w1;
    f.n = normalize(geo - across * slope.x - along * slope.y);
    f.lost = r0.lost * w0 + r1.lost * w1;

    // Its whitewater: lacy patches on a body, streaks down a sheet, carried with the ripples.
    let wide = select(vec2<f32>(FOAM_PATCH), STREAK * 3.0, sheet);
    let lace = select(vec2<f32>(FOAM_LACE), STREAK, sheet);
    let s = foam_noise(q0, wide, lace) * w0
        + foam_noise(q1 + vec2<f32>(31.7, 11.3), wide, lace) * w1;
    var amount = 0.0;
    if (froth) {
        amount = FROTH_COVER;
    } else if (mat.see_flow.y > 0.0) {
        amount = clamp(0.5 * speed / mat.see_flow.y, 0.0, FOAM_MOST);
    }
    // Finer than a few pixels its lace is seen as what it covers on the whole.
    let blur = clamp(foot / min(lace.x, lace.y) * 0.5 - 0.25, 0.0, 1.0);
    let sharp = smoothstep(1.0 - amount, 1.0 - amount + FOAM_SOFT, s);
    f.white = mix(sharp, amount * 0.6, blur) * step(1e-4, amount);

    // A sheet thins out to ragged edges, its rags falling with it; froth fades short of its
    // round, raggedly.
    if (sheet) {
        let edge = min(i.uv.x, 1.0 - i.uv.x);
        f.keep = smoothstep(0.0, 0.06 + 0.2 * s, edge);
    } else if (froth && mat.see_flow.w > 0.5) {
        let r = length(i.uv - vec2<f32>(0.5)) * 2.0;
        f.keep = 1.0 - smoothstep(0.35 + 0.4 * s, 1.0, r);
    }
    return f;
}

// Froth alone over other water (`Flow::Froth`): its whitewater lit, blended over what is drawn.
fn froth_out(i: VsOut, face: Face) -> vec4<f32> {
    let cover = clamp(face.white * face.keep, 0.0, 1.0);
    if (cover <= 0.002) { discard; }
    let geo = normalize(i.normal);
    let v = normalize(g.camera_pos.xyz - i.world);
    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    let sun = clear_sun(i.world, geo, i.view_z);
    let l = normalize(g.sun_dir.xyz);
    let room = clear_room(i.world, geo, reflect(-v, face.n), inside);
    let falling = mix(sh_irradiance(geo) * sky, room.irr, room.w) / PI + g.sun_color.rgb * max(dot(geo, l), 0.0) * sun / PI;
    var lit = WHITEWATER * falling;
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, face.n, geo, v, vec3<f32>(WATER_F0), WHITEWATER, 0.9, i.layers);
    lit += mat.emissive.rgb;
    let fog = fog_lit(i.world, sky);
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a;
    return vec4<f32>(min(own * pre_exposure(), vec3<f32>(60000.0)) * cover, cover);
}

// The lit scene at `uv` for the murk's blur; `mid` where what is drawn there stands in front
// of the water's face (nearer than `face_z`, reverse Z): a hand out of it is not smeared in.
fn murk_tap(uv: vec2<f32>, face_z: f32, mid: vec3<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(scene_depth));
    let px = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - vec2<i32>(1));
    if (textureLoad(scene_depth, px, 0) > face_z) {
        return mid;
    }
    return textureSampleLevel(scene_color, scene_sampler, uv, 0.0).rgb;
}

// `wx`, `wy`: how far the face's point moves in the world from this pixel to the next across
// and down.
fn water_out(i: VsOut, front: bool, foot: f32, wx: vec3<f32>, wy: vec3<f32>) -> vec4<f32> {
    // Seen from under its face (an eye under water): not drawn, as before.
    if (!front) { discard; }
    let geo = normalize(i.normal);
    let to_eye = g.camera_pos.xyz - i.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let absorb = mat.see_absorb.rgb;
    let scatter = mat.see_scatter.rgb;
    let shape = mat.see_shape;

    // Its face: the ripples on the match's clock, carried as it flows, their lost slopes
    // widening the roughness, and its whitewater.
    let face = water_face(i, geo, foot);
    if (mat.see_flow.x > 2.5) {
        return froth_out(i, face);
    }
    let sheet = mat.see_flow.x > 1.5;
    if (face.keep <= 0.002) { discard; }
    let n = face.n;
    let still = clamp(mat.params.y, 0.02, 1.0);
    let rough = clamp(sqrt(sqrt(still * still * still * still + 2.0 * face.lost)), 0.02, 1.0);

    // What lies behind it straight on, and how much water the view crosses to it: a sheet's
    // own thickness.
    let uv0 = i.clip.xy * g.screen.zw;
    let straight = scene_at(uv0);
    let thick0 = select(WATER_DEEPEST, min(distance(i.world, straight.xyz), WATER_DEEPEST), straight.w > 0.5);
    // The view bent at the face and followed as far as the water it crosses straight on, found
    // again on the screen; where what lies there stands in front of the water (a leg out of
    // it) or off the screen, half as far, then a quarter, then straight on.
    let bent = normalize(mix(-v, refract(-v, n, 1.0 / WATER_IOR), shape.x));
    let far = min(thick0, select(WATER_BEND_REACH, SHEET_BEND_REACH, sheet));
    var uv = uv0;
    var behind = straight;
    var share = 1.0;
    for (var k = 0u; k < BEND_TRIES; k = k + 1u) {
        let reach = screen_of(i.world + bent * (far * share));
        if (reach.z > 0.5 && all(reach.xy >= vec2<f32>(0.0)) && all(reach.xy <= vec2<f32>(1.0))) {
            let there = scene_at(reach.xy);
            if (there.w < 0.5 || distance(g.camera_pos.xyz, there.xyz) > dist) {
                uv = reach.xy;
                behind = there;
                break;
            }
        }
        share *= 0.5;
    }
    var thick = select(WATER_DEEPEST, min(distance(i.world, behind.xyz), WATER_DEEPEST), behind.w > 0.5);
    if (sheet) {
        thick = mat.see_flow.z / max(abs(dot(v, geo)), 0.2);
    }
    let through = exp(-absorb * thick);

    // What is behind, blurred by the murk over as many metres as the water it crosses scatters
    // it, seen at its distance (the focal length from view_proj's second row, as pbr.wgsl's).
    let focal = length(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
    let px = min(mat.see_scatter.w * thick * focal * 0.5 * g.screen.y / max(dist + thick, 0.1), WATER_MURK_PX);
    let o = px * g.screen.zw;
    let mid = textureSampleLevel(scene_color, scene_sampler, uv, 0.0).rgb;
    var bg = mid * 0.4;
    bg += murk_tap(uv + vec2<f32>(o.x, 0.5 * o.y), i.clip.z, mid) * 0.15;
    bg += murk_tap(uv - vec2<f32>(o.x, 0.5 * o.y), i.clip.z, mid) * 0.15;
    bg += murk_tap(uv + vec2<f32>(-0.5 * o.x, o.y), i.clip.z, mid) * 0.15;
    bg += murk_tap(uv + vec2<f32>(0.5 * o.x, -o.y), i.clip.z, mid) * 0.15;

    // Its edge: where the scene straight behind lies within `contact` under its face (a wall,
    // a leg, a floor coming out of it), a broken line of scum; none on a falling sheet. Over
    // it, its whitewater.
    let edged = straight.w > 0.5 && !sheet;
    let under = select(WATER_DEEPEST, dot(i.world - straight.xyz, geo), edged);
    // How much deeper it gets a pixel on (the next across, the next down), so the scum is a
    // line SCUM_WIDE wide on a floor that comes out of it gently, not a plate over all of it.
    var step_px = 0.0;
    if (edged && under < shape.w + 2.0 * EDGE_STEP_MOST) {
        let sx = scene_at(uv0 + vec2<f32>(g.screen.z, 0.0));
        let sy = scene_at(uv0 + vec2<f32>(0.0, g.screen.w));
        let ux = select(under, dot(i.world + wx - sx.xyz, geo), sx.w > 0.5);
        let uy = select(under, dot(i.world + wy - sy.xyz, geo), sy.w > 0.5);
        step_px = min(max(abs(ux - under), abs(uy - under)), EDGE_STEP_MOST);
    }
    let band = clamp(max(step_px / max(foot, 1e-5) * SCUM_WIDE, step_px * SCUM_PX), 1e-4, max(shape.w, 1e-4));
    let edge = 1.0 - smoothstep(0.0, band, max(under, 0.0));
    let broken = cloud_noise(i.world.xz * 14.0 + vec2<f32>(0.0, g.clock.x * 0.05));
    let scum = SCUM_COVER * edge * (0.4 + 0.6 * broken) * (1.0 - face.white);
    let cover = scum + face.white;
    // Its edge thinned to nothing where it meets what comes out of it.
    let thin = select(1.0, smoothstep(0.0, max(band * EDGE_THIN, step_px * EDGE_PX), max(under, 0.0)), edged);

    // Its light: the room and sky it mirrors, the sun's and the lamps' glints, and its body
    // (and the scum and whitewater) lit by the sky's irradiance, the sun and the lamps.
    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    let nv = max(dot(n, v), 1e-4);
    let fv = clear_fresnel(WATER_F0, nv, rough) * (1.0 - face.white);
    let r = reflect(-v, n);
    let body = scatter * (vec3<f32>(1.0) - through) * (1.0 - cover) + SCUM * scum + WHITEWATER * face.white;
    let sun = clear_sun(i.world, geo, i.view_z);
    let l = normalize(g.sun_dir.xyz);
    let room = clear_room(i.world, geo, r, inside);
    let falling = mix(sh_irradiance(geo) * sky, room.irr, room.w) / PI + g.sun_color.rgb * max(dot(geo, l), 0.0) * sun / PI;
    let on_screen = water_screen_mirror(i.world, r);
    var lit = mix(clear_mirrored(i.world, r, geo, rough, i.layers, room), on_screen.rgb, on_screen.a) * fv;
    lit += clear_glint(n, v, vec3<f32>(WATER_F0), rough) * sun * (1.0 - face.white);
    lit += body * falling * (1.0 - fv);
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, n, geo, v, vec3<f32>(WATER_F0), body, rough, i.layers);
    lit += mat.emissive.rgb;

    // What comes through from behind, already lit, fogged and pre-exposed; the fog in front of
    // the water lies over the rest. A sheet's ragged edges let what is drawn already show.
    let passed = through * (1.0 - fv) * (1.0 - cover);
    let fog = fog_lit(i.world, sky);
    let hidden = 1.0 - dot(passed, vec3<f32>(0.2126, 0.7152, 0.0722));
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a * hidden;
    let keep = face.keep * thin;
    if (sheet && behind.w < 0.5) {
        // The sky behind a sheet is not in the copy of the scene: what is drawn behind it shows
        // through instead, unbent, as through glass.
        let cover = keep * (1.0 - dot(passed, vec3<f32>(0.2126, 0.7152, 0.0722)));
        return vec4<f32>(min(own * pre_exposure(), vec3<f32>(60000.0)) * keep, cover);
    }
    return vec4<f32>(min(own * pre_exposure() + bg * passed, vec3<f32>(60000.0)) * keep, keep);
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
    let wx = dpdx(i.world);
    let wy = dpdy(i.world);
    let foot = max(length(wx), length(wy));
    let base = textureSample(t_base, s_mat, i.uv) * mat.base_color;
    let aa_rough = spec_aa_roughness(normalize(i.normal), mat.params.y);
    var c: vec4<f32>;
    if (mat.see_absorb.w > SEE_WATER - 0.5) {
        c = water_out(i, front, foot, wx, wy);
    } else {
        c = glass_out(i, front, base, aa_rough);
    }
    return ClearOut(c, vec4<f32>(c.a));
}
