// See-through surfaces (ADR 0028), back to front, premultiplied, depth tested, never written.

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

const WATER_IOR: f32 = 1.333;
const WATER_F0: f32 = 0.02;
// The most water a view is taken to cross, metres: past it only the body shows.
const WATER_DEEPEST: f32 = 30.0;
// How far the bent view is followed under the face to find what it sees, at most, metres.
const WATER_BEND_REACH: f32 = 4.0;
const WATER_MURK_PX: f32 = 8.0;
// How many times the bent view is looked for behind the water, each half as far as the last.
const BEND_TRIES: u32 = 3u;
const RIPPLES: u32 = 5u;
const RIPPLE_SOFTER: f32 = 0.85;
// The scum along its edge, and how much of the pixel it covers at its edge at most.
const SCUM: vec3<f32> = vec3<f32>(0.42, 0.45, 0.40);
const SCUM_COVER: f32 = 0.6;
// Scum width on a gently rising floor (m), its least (px); the most depth step believed (m).
const SCUM_WIDE: f32 = 0.05;
const SCUM_PX: f32 = 2.0;
const EDGE_STEP_MOST: f32 = 0.05;
// The edge thins out over this share of the scum's band, never fewer pixels: no hard cut.
const EDGE_THIN: f32 = 0.5;
const EDGE_PX: f32 = 1.5;
// Ripple groups: GROUP times the longest across, steepness GROUP_LOW to 2 - GROUP_LOW, crest bend.
const GROUP: f32 = 2.7;
const GROUP_LOW: f32 = 0.45;
const GROUP_BEND: f32 = 0.35;

// xyz the opaque scene's world point and w 1, or w 0 on the sky (reverse Z clears to 0).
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

// xy the screen uv, z 1 when in front of the eye.
fn screen_of(p: vec3<f32>) -> vec3<f32> {
    let c = g.view_proj * vec4<f32>(p, 1.0);
    if (c.w <= 1e-4) {
        return vec3<f32>(0.0);
    }
    return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, 1.0);
}

struct Ripples {
    // d height / d x, d height / d z.
    slope: vec2<f32>,
    // The variance of the slopes too fine for the pixel, for the roughness.
    lost: f32,
};

// Capillary-gravity waves in drifting groups, each next 0.62 as long, less steep, golden-turned.
fn water_ripples(xz: vec2<f32>, t: f32, longest: f32, steep: f32, softer: f32, foot: f32) -> Ripples {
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
        let share = fract(f32(k) * 0.618 + 0.2);
        let group = mix(ga, gb, share);
        let high = s * (GROUP_LOW + 2.0 * (1.0 - GROUP_LOW) * group);
        let bend = GROUP_BEND * (mix(gb, ga, share) - 0.5) * 2.0;
        // In turns, kept to the last one, so cos never gets thousands of radians late in a match.
        let turns = dot(dir, xz) / len - omega / (2.0 * PI) * t + f32(k) * 0.27 + bend;
        r.slope += dir * (high * keep * cos(2.0 * PI * fract(turns)));
        r.lost += 0.5 * high * high * (1.0 - keep);
        len *= 0.62;
        s *= softer;
    }
    return r;
}

// The sky (dimmed inside her), and inside her the room lit through its openings and its probe.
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

fn clear_room(world: vec3<f32>, geo: vec3<f32>, r: vec3<f32>, inside: bool) -> RoomLit {
    if (inside) {
        return room_lit(world, geo, geo, r);
    }
    return RoomLit(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
}

// Past her shadows and the clouds.
fn clear_sun(world: vec3<f32>, geo: vec3<f32>, view_z: f32) -> f32 {
    var sh = shadow_factor(world, geo, view_z);
    if (sh > 0.0) { sh *= cloud_sun_shadow(world); }
    return sh;
}

fn clear_glint(n: vec3<f32>, v: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let l = normalize(g.sun_dir.xyz);
    let nl = max(dot(n, l), 0.0);
    if (nl <= 0.0) { return vec3<f32>(0.0); }
    let h = normalize(v + l);
    let a = rough * rough;
    let spec = d_ggx(max(dot(n, h), 0.0), a) * v_smith(max(dot(n, v), 1e-4), nl, a) * f_schlick(f0, max(dot(v, h), 0.0));
    return spec * g.sun_color.rgb * nl;
}

// Lagarde's rough Schlick, as the sea's.
fn clear_fresnel(f0: f32, nv: f32, rough: f32) -> f32 {
    let a = rough * rough;
    return f0 + (max(1.0 - a, f0) - f0) * pow(saturate(1.0 - nv), 5.0);
}

const WATER_MIRROR_STEPS: u32 = 48u;

// Water's screen-space reflection (ADR 0036): rgb as lit, not pre-exposed; a how far to believe it.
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

// Flowing water (ADR 0055): two flow-map copies, each restarted every FLOW_PERIOD s.
const FLOW_PERIOD: f32 = 1.6;
const FLOW_CARRIED_MOST: f32 = 2.5;
// Its own where the flow turns within metres: carried further, its picture shears.
const FIELD_PERIOD: f32 = 0.5;
// From FLOW_CHOPPY m/s, ripples half as long as still water's and FLOW_STEEPER times as steep.
const FLOW_CHOPPY: f32 = 2.0;
const FLOW_STEEPER: f32 = 3.0;
// Whitewater (linear), its patches and lace on a body and streaks on a sheet, metres.
const WHITEWATER: vec3<f32> = vec3<f32>(0.80, 0.84, 0.84);
const FOAM_PATCH: f32 = 1.1;
const FOAM_LACE: f32 = 0.16;
// Her decks' water: ripples' steepness where calm and where broken, times the material's.
const FIELD_CALM: f32 = 0.35;
const FIELD_CHOPPY: f32 = 2.6;
// Its ripples run longer than still water's, and each next one is this much less steep.
const FIELD_LONGER: f32 = 1.5;
const FIELD_SOFTER: f32 = 0.6;
// Its foam: patches, filaments and bubbles across (m), how far it is drawn out (s), its relief (m).
const FIELD_PATCH: f32 = 0.9;
const FIELD_LACE: f32 = 0.21;
const FIELD_BUBBLES: f32 = 0.055;
const FIELD_WARP: f32 = 0.31;
const FIELD_WARPED: f32 = 0.22;
const FIELD_HOLLOW: f32 = 1.1;
const FIELD_DRAWN: f32 = 0.07;
const FIELD_RELIEF: f32 = 0.012;
const FIELD_BUMP: f32 = 0.02;
const FOAM_ROUGH: f32 = 0.75;
// Its leading edge: how deep it is whole (m), how ragged, and the scum left of still water's.
const FIELD_EDGE: f32 = 0.012;
const FIELD_RAGGED: f32 = 0.14;
const FIELD_SCUM: f32 = 0.12;
const FIELD_BEND_NEAR: f32 = 0.8;
const STREAK: vec2<f32> = vec2<f32>(0.09, 1.2);
const FOAM_MOST: f32 = 0.7;
const FROTH_COVER: f32 = 0.62;
const FOAM_SOFT: f32 = 0.12;
// How far the view through a falling sheet is followed to find what it bends to, metres.
const SHEET_BEND_REACH: f32 = 0.5;

struct Face {
    n: vec3<f32>,
    lost: f32,
    // keep: how much face there is (1 but at a sheet's ragged edges and past a froth's rim).
    white: f32,
    keep: f32,
};

// In [0, 1]: patches `wide` across broken into lace `lace` across, per axis for a sheet's streaks.
fn foam_noise(p: vec2<f32>, wide: vec2<f32>, lace: vec2<f32>) -> f32 {
    let coarse = cloud_noise(p / wide);
    let fine = 0.6 * cloud_noise(p / lace + vec2<f32>(17.1, 5.3))
        + 0.4 * cloud_noise(p / (lace * 0.45) + vec2<f32>(3.7, 29.1));
    return 0.55 * coarse + 0.45 * fine;
}

// Filaments where `amount` is low, closing over the water as it nears 1.
fn field_foam(p: vec2<f32>, drawn: vec2<f32>, amount: f32) -> f32 {
    let patches = cloud_noise(p / FIELD_PATCH);
    // Each noise turned its own way and warped: on one lattice the lace closes into squares.
    let warp = vec2<f32>(
        cloud_noise(p / FIELD_WARP + vec2<f32>(4.7, 21.3)),
        cloud_noise(p / FIELD_WARP + vec2<f32>(37.9, 8.1)),
    ) - 0.5;
    let q = p + warp * FIELD_WARPED;
    let one = mat2x2<f32>(0.83, 0.56, -0.56, 0.83) * (q + drawn);
    let two = mat2x2<f32>(0.34, -0.94, 0.94, 0.34) * (q - drawn);
    let lace = 0.5 * (cloud_noise(one / FIELD_LACE) + cloud_noise(two / (FIELD_LACE * 0.8)));
    let bubbles = cloud_noise(two / FIELD_BUBBLES + vec2<f32>(9.1, 3.3));
    let threads = 0.68 * (1.0 - abs(2.0 * lace - 1.0)) + 0.32 * (1.0 - abs(2.0 * bubbles - 1.0));
    let dense = amount * (0.5 + patches);
    // Closed over, it is still a heap of bubbles, thinner in their hollows.
    let heaped = 1.0 - FIELD_HOLLOW * (1.0 - bubbles) * (1.0 - lace);
    return smoothstep(0.95 - dense, 1.25 - dense, threads) * (0.45 + 0.5 * min(dense, 1.0)) * heaped;
}

// Still water's ripples run on the world's level, as they always have.
fn water_face(i: VsOut, geo: vec3<f32>, foot: f32) -> Face {
    let shape = mat.see_shape;
    let kind = mat.see_flow.x;
    let t = g.clock.x;
    var f: Face;
    f.white = 0.0;
    f.keep = 1.0;
    if (kind < 0.5) {
        let rip = water_ripples(i.world.xz, t, shape.z, shape.y, RIPPLE_SOFTER, foot);
        f.n = normalize(geo + vec3<f32>(-rip.slope.x, 0.0, -rip.slope.y));
        f.lost = rip.lost;
        return f;
    }
    let sheet = kind > 1.5 && kind < 2.5;
    let field = kind > 3.5;
    let froth = kind > 2.5 && !field;
    let speed = max(i.tangent.w, 0.0);

    // A level face's pattern on the world's x and z; a sheet's across it and down it.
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

    let carried = flow * min(1.0, FLOW_CARRIED_MOST / max(length(flow), 1e-4));
    let period = select(FLOW_PERIOD, FIELD_PERIOD, field);
    let phase0 = fract(t / period);
    let phase1 = fract(t / period + 0.5);
    let w0 = 1.0 - abs(2.0 * phase0 - 1.0);
    let w1 = 1.0 - w0;
    let q0 = p - carried * (phase0 * period);
    let q1 = p - carried * (phase1 * period) + vec2<f32>(0.37, 0.71) * shape.z;

    let fast = clamp(length(flow) / FLOW_CHOPPY, 0.0, 1.0);
    let len = shape.z * select(1.0 - 0.5 * fast, FIELD_LONGER, field);
    let softer = select(RIPPLE_SOFTER, FIELD_SOFTER, field);
    var steep = shape.y * (1.0 + (FLOW_STEEPER - 1.0) * fast);
    if (field) {
        steep = shape.y * mix(FIELD_CALM, FIELD_CHOPPY, clamp(i.uv.y, 0.0, 1.0));
    }
    let r0 = water_ripples(q0, t, len, steep, softer, foot);
    let r1 = water_ripples(q1, t, len, steep, softer, foot);
    let slope = r0.slope * w0 + r1.slope * w1;
    f.n = normalize(geo - across * slope.x - along * slope.y);
    f.lost = r0.lost * w0 + r1.lost * w1;

    if (field) {
        let amount = i.uv.x;
        if (amount > 0.01) {
            let drawn = carried * FIELD_DRAWN;
            let shift = vec2<f32>(31.7, 11.3);
            let here = field_foam(q0, drawn, amount) * w0 + field_foam(q1 + shift, drawn, amount) * w1;
            let dx = vec2<f32>(FIELD_BUMP, 0.0);
            let ax = field_foam(q0 + dx, drawn, amount) * w0 + field_foam(q1 + shift + dx, drawn, amount) * w1;
            let az = field_foam(q0 + dx.yx, drawn, amount) * w0 + field_foam(q1 + shift + dx.yx, drawn, amount) * w1;
            let far = clamp(foot / FIELD_LACE * 2.0 - 0.25, 0.0, 1.0);
            f.white = mix(here, amount * amount * 0.7, far);
            let rise = vec2<f32>(ax - here, az - here) * (FIELD_RELIEF / FIELD_BUMP * (1.0 - far));
            f.n = normalize(f.n - across * rise.x - along * rise.y);
        }
        return f;
    }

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

    // A sheet thins out to ragged edges; froth fades raggedly short of its round.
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

// `mid` where what is drawn stands in front of the face: a hand out of it is not smeared in.
fn murk_tap(uv: vec2<f32>, face_z: f32, mid: vec3<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(scene_depth));
    let px = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - vec2<i32>(1));
    if (textureLoad(scene_depth, px, 0) > face_z) {
        return mid;
    }
    return textureSampleLevel(scene_color, scene_sampler, uv, 0.0).rgb;
}

// `wx`, `wy`: how far the face's point moves in the world to the next pixel across and down.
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

    let face = water_face(i, geo, foot);
    if (mat.see_flow.x > 2.5 && mat.see_flow.x < 3.5) {
        return froth_out(i, face);
    }
    let sheet = mat.see_flow.x > 1.5 && mat.see_flow.x < 2.5;
    if (face.keep <= 0.002) { discard; }
    let n = face.n;
    let still = clamp(mat.params.y, 0.02, 1.0);
    let wet = clamp(sqrt(sqrt(still * still * still * still + 2.0 * face.lost)), 0.02, 1.0);
    let rough = mix(wet, max(wet, FOAM_ROUGH), face.white);

    let uv0 = i.clip.xy * g.screen.zw;
    let straight = scene_at(uv0);
    let thick0 = select(WATER_DEEPEST, min(distance(i.world, straight.xyz), WATER_DEEPEST), straight.w > 0.5);
    // Where what is behind the bent view stands in front (a leg out of it) or off screen: halve.
    let bent = normalize(mix(-v, refract(-v, n, 1.0 / WATER_IOR), shape.x));
    // Close to the eye a whole bend leaps across the view and breaks on whatever stands there.
    let near = select(1e9, dist * FIELD_BEND_NEAR, mat.see_flow.x > 3.5);
    let far = min(min(thick0, near), select(WATER_BEND_REACH, SHEET_BEND_REACH, sheet));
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

    // Murk blur over the metres the water scatters, at its distance (focal length as pbr.wgsl's).
    let focal = length(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
    let px = min(mat.see_scatter.w * thick * focal * 0.5 * g.screen.y / max(dist + thick, 0.1), WATER_MURK_PX);
    let o = px * g.screen.zw;
    let mid = textureSampleLevel(scene_color, scene_sampler, uv, 0.0).rgb;
    var bg = mid * 0.4;
    bg += murk_tap(uv + vec2<f32>(o.x, 0.5 * o.y), i.clip.z, mid) * 0.15;
    bg += murk_tap(uv - vec2<f32>(o.x, 0.5 * o.y), i.clip.z, mid) * 0.15;
    bg += murk_tap(uv + vec2<f32>(-0.5 * o.x, o.y), i.clip.z, mid) * 0.15;
    bg += murk_tap(uv + vec2<f32>(0.5 * o.x, -o.y), i.clip.z, mid) * 0.15;

    // Scum where the scene behind lies just under its face (a wall, leg, floor); none on a sheet.
    let edged = straight.w > 0.5 && !sheet;
    let under = select(WATER_DEEPEST, dot(i.world - straight.xyz, geo), edged);
    // The depth step a pixel on, so a gently rising floor gets a line of scum, not a plate.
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
    let field = mat.see_flow.x > 3.5;
    let scum = SCUM_COVER * edge * (0.4 + 0.6 * broken) * (1.0 - face.white) * select(1.0, FIELD_SCUM, field);
    let cover = scum + face.white;
    var whole = max(band * EDGE_THIN, step_px * EDGE_PX);
    var deep = max(under, 0.0);
    if (field) {
        let torn = cloud_noise(i.world.xz / FIELD_RAGGED) + 0.5 * cloud_noise(i.world.xz / (FIELD_RAGGED * 0.3));
        whole = max(whole, FIELD_EDGE);
        deep = max(deep - FIELD_EDGE * 0.6 * torn, 0.0);
    }
    let thin = select(1.0, smoothstep(0.0, whole, deep), edged);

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

    // What comes through is lit, fogged and pre-exposed already; the fog in front covers the rest.
    let passed = through * (1.0 - fv) * (1.0 - cover);
    let fog = fog_lit(i.world, sky);
    let hidden = 1.0 - dot(passed, vec3<f32>(0.2126, 0.7152, 0.0722));
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a * hidden;
    let keep = face.keep * thin;
    if (sheet && behind.w < 0.5) {
        // The sky is not in the scene's copy: what is drawn behind shows through, unbent, as glass.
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
    // Its mirror is added on top of its body's cover, not scaled by it.
    let alpha = 1.0 - (1.0 - cover) * (1.0 - fv);
    let fog = fog_lit(i.world, sky);
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a * alpha;
    return vec4<f32>(min(own * pre_exposure(), vec3<f32>(60000.0)), alpha);
}

// reactive: how much of the pixel it covers, to keep TAA's history short there (ADR 0037).
struct ClearOut {
    @location(0) color: vec4<f32>,
    @location(1) reactive: vec4<f32>,
};

@fragment
fn fs_clear(i: VsOut, @builtin(front_facing) front: bool) -> ClearOut {
    // Derivatives before any branch: the footprint (m a pixel), glass's picture and AA roughness.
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
