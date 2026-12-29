// See-through surfaces (ADR 0028), back to front, premultiplied, depth tested.

#import pbr
#import common
#import lights
#import lit
#import material
#import motion
#import probe
#import rooms
#import screen
#import shadows

@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_depth: texture_depth_2d;
@group(2) @binding(2) var scene_sampler: sampler;
// sea_foam.rs's, as the sea's.
@group(2) @binding(3) var foam_picture: texture_2d<f32>;
// foam_veil.rs's: x how late it tears, y how deep in a bubble, zw how x climbs.
@group(2) @binding(6) var foam_veil: texture_2d<f32>;

// The kinds in Material.see_absorb.w (lib.rs's `Surface::packed`).
const SEE_WATER: f32 = 2.0;

// Ripples: her water's own waves and foam near the eye (ADR 0312, ripples.rs).
const RIPPLE_SIZE: i32 = 512;
const RIPPLE_TEXEL: f32 = 0.04;
const RIPPLE_DECKS: u32 = 3u;
const RIPPLE_SIDE: f32 = 20.48;
// Metres from a window's rim over which the pattern of far water takes over.
const RIPPLE_RIM: f32 = 1.8;
const RIPPLE_LEVELS: f32 = 4.0;
struct RipplesSeen {
    to_local: mat4x4<f32>,
    // Each window's low corner (x, z), its floor and its top.
    decks: array<vec4<f32>, RIPPLE_DECKS>,
    // x how far its waves have gathered, 0 none held; y the share of its foam's first drift.
    gathered: array<vec4<f32>, RIPPLE_DECKS>,
};
// Height, its slopes, foam; past the finest level x is the slopes' mean square; then the drifts.
@group(2) @binding(4) var ripple_face: texture_2d_array<f32>;
@group(2) @binding(5) var<storage, read> ripples_seen: RipplesSeen;

// xy its place on a window, z the window, w how far it holds here, 0 to 1.
fn rippled_at(world: vec3<f32>) -> vec4<f32> {
    let p = (ripples_seen.to_local * vec4<f32>(world, 1.0)).xyz;
    var found = vec4<f32>(0.0);
    var floor_ = -1e9;
    for (var k = 0u; k < RIPPLE_DECKS; k = k + 1u) {
        let deck = ripples_seen.decks[k];
        let gathered = ripples_seen.gathered[k].x;
        // The highest floor it stands over: a hall's water comes up through more than one level.
        if (gathered <= 0.0 || p.y < deck.z - 0.3 || p.y >= deck.w || deck.z <= floor_) { continue; }
        let in_ = p.xz - deck.xy;
        let rim = min(min(in_.x, in_.y), RIPPLE_SIDE - max(in_.x, in_.y));
        if (rim <= 0.0) { continue; }
        found = vec4<f32>(in_ / RIPPLE_SIDE, f32(k), gathered * smoothstep(0.0, RIPPLE_RIM, rim));
        floor_ = deck.z;
    }
    return found;
}

// Metres its waves raise the water there; by hand, as a corner has no sampler of the scene's.
fn ripple_height(at: vec4<f32>) -> f32 {
    let t = at.xy * f32(RIPPLE_SIZE) - 0.5;
    let i = vec2<i32>(floor(t));
    let f = t - floor(t);
    let last = vec2<i32>(RIPPLE_SIZE - 1);
    let k = i32(at.z);
    let a = textureLoad(ripple_face, clamp(i, vec2<i32>(0), last), k, 0).x;
    let b = textureLoad(ripple_face, clamp(i + vec2<i32>(1, 0), vec2<i32>(0), last), k, 0).x;
    let c = textureLoad(ripple_face, clamp(i + vec2<i32>(0, 1), vec2<i32>(0), last), k, 0).x;
    let d = textureLoad(ripple_face, clamp(i + vec2<i32>(1, 1), vec2<i32>(0), last), k, 0).x;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Metres of water uv1.y tells apart, and how far a wave falls and rises of what water it has.
const RIPPLE_DEEP: f32 = 0.5;
const RIPPLE_SHOALS: vec2<f32> = vec2<f32>(-0.45, 0.8);

// Beaten water past the ripples' mesh: metres off the eye it comes in over, and how high it heaps.
const CHOP_FROM: vec2<f32> = vec2<f32>(5.5, 9.0);
const CHOP_HIGH: f32 = 0.3;
const CHOP_BEATEN: vec2<f32> = vec2<f32>(0.4, 1.0);
const CHOP_STEP: f32 = 0.15;

// Her decks' water read off a field, and water simulated whole.
fn flows_as_field() -> bool {
    return mat.see_flow.x > 3.5 && mat.see_flow.x < 4.5;
}
fn flows_whole() -> bool {
    return mat.see_flow.x > 4.5;
}

// Round 0, in metres of `CHOP_HIGH`: ridges running over lumps.
fn chop_at(p: vec2<f32>) -> f32 {
    let t = g.clock.x;
    let ridge = 1.0 - abs(2.0 * cloud_noise(p / 1.15 + vec2<f32>(1.1 * t, -0.5 * t)) - 1.0);
    let lumps = cloud_noise(p / 0.6 + vec2<f32>(7.3 - 0.8 * t, 1.4 * t));
    return 0.6 * ridge * ridge + 0.4 * lumps - 0.48;
}

// How high a tumbling front heaps over its own slope (m), in lumps a hand and an arm wide.
const NOSE_HIGH: f32 = 0.11;
const NOSE_STEP: f32 = 0.06;
fn nose_at(p: vec2<f32>) -> f32 {
    let t = g.clock.x;
    let wide = cloud_noise(p / 0.42 + vec2<f32>(1.9 * t, 0.7 * t));
    let hand = cloud_noise(p / 0.17 + vec2<f32>(5.1 - 2.3 * t, 2.9 * t));
    return 0.3 + 0.8 * wide + 0.35 * hand;
}

// Running water's corner stands as high as its waves; uv1.x how much its mesh can show.
fn clear_corner(v: VsIn, ii: u32) -> VsOut {
    var o = placed(v, ii);
    if (mat.see_absorb.w > SEE_WATER - 0.5 && flows_as_field()) {
        let most = RIPPLE_SHOALS * (v.uv1.y * RIPPLE_DEEP);
        let away = length(o.world.xz - g.camera_pos.xz);
        let chop = CHOP_HIGH * smoothstep(CHOP_FROM.x, CHOP_FROM.y, away) * smoothstep(CHOP_BEATEN.x, CHOP_BEATEN.y, v.uv.y);
        var up = 0.0;
        if (chop > 0.0) {
            let p = o.world.xz;
            let high = chop_at(p);
            let lean = vec2<f32>(chop_at(p + vec2<f32>(CHOP_STEP, 0.0)), chop_at(p + vec2<f32>(0.0, CHOP_STEP))) - high;
            let share = chop * saturate(2.0 * v.uv1.y);
            up = high * share;
            o.normal -= vec3<f32>(lean.x, 0.0, lean.y) * (share / CHOP_STEP * o.normal.y);
        }
        if (v.uv1.x > 0.0) {
            let here = rippled_at(o.world);
            if (here.w > 0.0) { up += ripple_height(here) * here.w * v.uv1.x; }
        }
        up = clamp(up, most.x, most.y);
        let nose = NOSE_HIGH * saturate(v.uv.y - 1.0) * v.uv1.x;
        if (nose > 0.0) {
            let p = o.world.xz;
            let high = nose_at(p);
            let lean = vec2<f32>(nose_at(p + vec2<f32>(NOSE_STEP, 0.0)), nose_at(p + vec2<f32>(0.0, NOSE_STEP))) - high;
            up += nose * high;
            o.normal -= vec3<f32>(lean.x, 0.0, lean.y) * (nose / NOSE_STEP * o.normal.y);
        }
        if (up != 0.0) {
            o.world.y += up;
            o.clip = g.view_proj * vec4<f32>(o.world, 1.0);
            o.view_z = -(g.view * vec4<f32>(o.world, 1.0)).z;
        }
    }
    if (mat.see_absorb.w > SEE_WATER - 0.5 && flows_whole()) {
        let came = o.tangent.xyz * (o.tangent.w * g.clock.z);
        o.was = motion.prev_view_proj * vec4<f32>(o.world - came, 1.0);
    }
    return o;
}

@vertex
fn vs_clear(v: VsIn, @builtin(instance_index) ii: u32) -> VsOut {
    return clear_corner(v, ii);
}

// Metres past her water's face that spray is hidden from: less, and each drop leaving it is cut.
const HIDES_PAST: f32 = 0.15;

// Her water's depth alone, for what is drawn after it; all else is put off the screen.
@vertex
fn vs_hides(v: VsIn, @builtin(instance_index) ii: u32) -> VsOut {
    var o = clear_corner(v, ii);
    let to = o.world - g.camera_pos.xyz;
    let past = g.view_proj * vec4<f32>(o.world + to * (HIDES_PAST / max(length(to), 1e-3)), 1.0);
    // Not water simulated whole: mist hangs through it.
    let field = mat.see_absorb.w > SEE_WATER - 0.5 && flows_as_field();
    o.clip = select(vec4<f32>(2.0, 2.0, 0.0, 1.0), past, field);
    return o;
}

struct Ripple {
    // The way up its waves lean, to be taken off the normal.
    lean: vec3<f32>,
    lost: f32,
    foam: f32,
    // How far it stands in the pattern's place, 0 to 1.
    holds: f32,
    // Its place on a window and the window, as `rippled_at` found it.
    at: vec3<f32>,
};

// The world's ways to the decks' own; from the right, back.
fn ripple_turn() -> mat3x3<f32> {
    return mat3x3<f32>(ripples_seen.to_local[0].xyz, ripples_seen.to_local[1].xyz, ripples_seen.to_local[2].xyz);
}

fn ripple_seen(world: vec3<f32>, foot: f32) -> Ripple {
    let here = rippled_at(world);
    if (here.w <= 0.0) { return Ripple(vec3<f32>(0.0), 0.0, 0.0, 0.0, vec3<f32>(0.0)); }
    let turn = ripple_turn();
    let along = (turn * vec3<f32>(pixel_x.x, 0.0, pixel_x.y)).xz / RIPPLE_SIDE;
    let down = (turn * vec3<f32>(pixel_y.x, 0.0, pixel_y.y)).xz / RIPPLE_SIDE;
    let face = textureSampleGrad(ripple_face, s_mat, here.xy, i32(here.z), along, down);
    // What the pixel's whole length holds: along a low look its waves run together.
    let level = log2(max(foot / RIPPLE_TEXEL, 1e-3));
    let wide = textureSampleLevel(ripple_face, scene_sampler, here.xy, i32(here.z), clamp(level, 1.0, RIPPLE_LEVELS));
    let lost = max(wide.x - dot(wide.yz, wide.yz), 0.0) * smoothstep(-0.5, 1.5, level);
    let lean = vec3<f32>(face.y, 0.0, face.z) * turn;
    return Ripple(lean, lost, face.w, here.w, here.xyz);
}

const WATER_IOR: f32 = 1.333;
const WATER_F0: f32 = 0.02;
// Seen as through a polarising filter: the mirror's share left looked down on, from which cosines.
const POLARISED: f32 = 0.4;
const POLARISED_FROM: f32 = 0.2;
const POLARISED_FULL: f32 = 0.55;
// Through how little and how much light left it is none and whole: nothing is seen in opaque water.
const POLARISED_CLEAR: vec2<f32> = vec2<f32>(0.1, 0.5);
// The most water a view is taken to cross, metres: past it only the body shows.
const WATER_DEEPEST: f32 = 30.0;
// How far the bent view is followed under the face to find what it sees, at most, metres.
const WATER_BEND_REACH: f32 = 4.0;
const WATER_MURK_PX: f32 = 4.0;
const MURK_TAPS: u32 = 12u;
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

// Where ripples `len` long are read, so their crests bend and break off as real ones do.
fn wandered(p: vec2<f32>, t: f32, len: f32) -> vec2<f32> {
    let q = p / (len * FINE_WANDERS.y);
    let off = vec2<f32>(cloud_noise(q + vec2<f32>(0.9 * t, 4.1)), cloud_noise(q.yx + vec2<f32>(9.7, -0.8 * t))) - 0.5;
    return p + off * (len * FINE_WANDERS.x);
}

// As steep as `water_ripples`, but of noise: straight waves on torn water line up as a comb.
fn torn_ripples(p: vec2<f32>, t: f32, longest: f32, steep: f32, foot: f32) -> Ripples {
    var r = Ripples(vec2<f32>(0.0), 0.0);
    var cell = longest * 0.5;
    var s = steep * TORN_STEEP;
    let e = 0.25;
    for (var k = 0u; k < 3u; k = k + 1u) {
        let runs = t * 0.35 / cell;
        let a = p / cell + vec2<f32>(0.6 * runs, 11.3 * f32(k) - 0.8 * runs);
        let b = p.yx / (cell * 1.19) + vec2<f32>(5.7 - 0.7 * runs, 0.5 * runs + 3.1);
        let ha = cloud_noise(a);
        let hb = cloud_noise(b);
        let ga = vec2<f32>(cloud_noise(a + vec2<f32>(e, 0.0)) - ha, cloud_noise(a + vec2<f32>(0.0, e)) - ha) / e;
        let gb = vec2<f32>(cloud_noise(b + vec2<f32>(0.0, e)) - hb, cloud_noise(b + vec2<f32>(e, 0.0)) - hb) / e;
        let keep = 1.0 - smoothstep(0.1, 0.25, foot / (2.0 * cell));
        r.slope += (ga + gb) * (s * keep);
        r.lost += 0.5 * s * s * (1.0 - keep);
        cell *= 0.54;
        s *= 0.75;
    }
    return r;
}

fn glints_of(q: vec2<f32>, t: f32, cell: f32) -> f32 {
    let runs = t * GLINT_RUNS / cell;
    let a = cloud_noise(q / cell + vec2<f32>(runs, 17.3 - 0.6 * runs));
    let b = cloud_noise(q.yx / (cell * 1.3) + vec2<f32>(3.9 - 0.8 * runs, 0.7 * runs));
    return smoothstep(0.3, 0.6, a * b);
}

// What a broken face throws back, bright bits and dull between: it averages 1, and adds no light.
fn broken_glints(q: vec2<f32>, t: f32, foot: f32) -> f32 {
    let level = max(log2(max(foot * GLINT_FEET / GLINT_CELL, 1e-3)), 0.0);
    let cell = GLINT_CELL * exp2(floor(level));
    let bits = mix(glints_of(q, t, cell), glints_of(q + vec2<f32>(7.1, 2.3), t, 2.0 * cell), fract(level));
    return 1.0 + GLINT_PARTS * (bits / GLINT_MEAN - 1.0);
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

fn clear_room(i: VsOut, geo: vec3<f32>, r: vec3<f32>, inside: bool) -> RoomLit {
    if (inside) {
        return room_lit(i.world, geo, geo, r, rooms_near(i.clip.xy, i.view_z));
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
const MIRROR_BEHIND: f32 = 0.85;
// How fast a look out of the frame is trusted less, and the shares of it that eases over.
const MIRROR_OVER: f32 = 1.5;
const MIRROR_UNDER_TOP: f32 = 0.25;
const MIRROR_IN_SIDE: f32 = 0.15;
// Least slopes a look is spread by (rad), taps up and down, most of the screen's height.
const MIRROR_WIDE: f32 = 0.008;
const MIRROR_TAPS: i32 = 9;
const MIRROR_ASIDE: i32 = 4;
const MIRROR_BRIGHT: f32 = 12.0;
const MIRROR_MOST: f32 = 0.03;
const AIRY_MIRROR: f32 = 0.85;
const AIRY_DOWN: vec2<f32> = vec2<f32>(0.15, 0.45);
// Metres from the eye within which it goes at any look: a wall's wood lay on each crest as hair.
const AIRY_NEAR: vec2<f32> = vec2<f32>(4.0, 8.0);

// From which m/s water rushes, and how rough it is then to a lamp.
const RUSHES: vec2<f32> = vec2<f32>(0.3, 1.0);
const RUSH_SHEEN: f32 = 0.42;
// Close by, a ripple is many pixels: its lamp is a wet glint, and spread, smoke under the water.
const NEAR_SHEEN: f32 = 0.2;
const NEAR_SHEEN_TO: vec2<f32> = vec2<f32>(1.6, 4.0);
const SHOAL_SHEEN: f32 = 0.3;

// The nearest place to the side that is as far as a look gone behind something had come.
fn beside_it(uv: vec2<f32>, far: f32) -> vec2<f32> {
    let own = ss_depth(vec2<i32>(uv * ss.size.xy));
    if (own <= 0.0 || ss_view_depth(own) > 0.8 * far) { return uv; }
    for (var k = 1; k <= MIRROR_ASIDE; k = k + 1) {
        let off = 0.008 * f32(k * k);
        for (var side = -1.0; side < 2.0; side += 2.0) {
            let at = vec2<f32>(uv.x + off * side, uv.y);
            if (at.x < 0.004 || at.x > 0.996) { continue; }
            let z = ss_depth(vec2<i32>(at * ss.size.xy));
            if (z > 0.0 && ss_view_depth(z) > 0.9 * far) { return at; }
        }
    }
    return uv;
}

// Water's screen-space reflection (ADR 0036): rgb as lit, not pre-exposed; a how far to believe it.
fn water_screen_mirror(world: vec3<f32>, r: vec3<f32>, lost: f32, frag: vec2<f32>) -> vec4<f32> {
    if (ss.clear.x <= 0.0 || capturing()) {
        return vec4<f32>(0.0);
    }
    let s0 = ss_project(world);
    let end = ss_segment(world, r, 1.0);
    if (s0.w < 0.5 || end.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let hit = past_the_near(end.xyz - s0.xyz, ss_trace(s0.xyz, end.xyz - s0.xyz, 0, WATER_MIRROR_STEPS, 1e30), WATER_MIRROR_STEPS);
    // Gone off the frame's sides or top it keeps the colour it left by: none cuts the look off square.
    let gone_off = max(max(-hit.x, hit.x - 1.0), 0.0);
    var at_uv = vec2<f32>(clamp(hit.x, 0.004, 0.996), max(hit.y, 0.004));
    if (hit.y > 1.0 || hit.z <= 0.0) {
        return vec4<f32>(0.0);
    }
    var met = 0.0;
    if (hit.w > 0.5) { met = ss_hit(hit.xyz, s0.xy, ss.ssr.x + ss.ssr.y * ss_view_depth(hit.z)).w; }
    if (met < 0.5) { at_uv = beside_it(at_uv, ss_view_depth(hit.z)); }
    // Gone behind something, or out of steps along its edge, it is given what stands beside that.
    let border = smoothstep(0.0, 0.08, 1.0 - hit.y);
    let focal = length(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
    // How far over or beside the frame it points, in its heights: just within, it eases to the same.
    let way = (g.view * vec4<f32>(r, 0.0)).xyz;
    let points = 0.5 * focal * vec2<f32>(abs(way.x), way.y) / max(-way.z, 1e-4);
    let past = max(points - 0.5 * vec2<f32>(g.screen.x / g.screen.y, 1.0), vec2<f32>(0.0));
    let within = smoothstep(0.0, MIRROR_UNDER_TOP, hit.y) * smoothstep(0.0, MIRROR_IN_SIDE, min(hit.x, 1.0 - hit.x));
    let rises = mix(exp(-MIRROR_OVER * length(past)), 1.0, within);
    let sure = max(met, MIRROR_BEHIND * border * exp(-8.0 * gone_off)) * rises;
    if (sure <= 0.0) {
        return vec4<f32>(0.0);
    }
    // As wide as the slopes smear it, up and down most, or it tears where rays side by side part.
    let gone = distance(world, ss_world(at_uv, hit.z));
    let lean = sqrt(MIRROR_WIDE * MIRROR_WIDE + lost);
    let wide = min(lean * gone / max(ss_view_depth(hit.z), 0.2) * focal, MIRROR_MOST);
    let off = shadow_turn(frag) / 6.2831853 - 0.5;
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < MIRROR_TAPS; k = k + 1) {
        let s = (f32(k) + 0.5 + off) / f32(MIRROR_TAPS) * 2.0 - 1.0;
        let at = at_uv + vec2<f32>(0.25 * s * g.screen.y / g.screen.x, s) * wide;
        // A lamp's edge, a hundred times what is beside it, speckles: white is enough.
        var c = textureSampleLevel(scene_color, scene_sampler, at, 0.0).rgb;
        c *= min(1.0, MIRROR_BRIGHT / max(max(c.r, max(c.g, c.b)), 1e-4));
        sum += vec4<f32>(c, 1.0) * (exp(-2.0 * s * s) / (1.0 + max(c.r, max(c.g, c.b))));
    }
    return vec4<f32>(sum.rgb / (sum.a * pre_exposure()), sure * ss.clear.x);
}

// Flowing water (ADR 0055): two flow-map copies, each restarted every FLOW_PERIOD s.
const FLOW_PERIOD: f32 = 1.6;
const FLOW_CARRIED_MOST: f32 = 2.5;
// Its own where the flow turns within metres: carried further, its picture shears.
const FIELD_PERIOD: f32 = 0.5;
// From FLOW_CHOPPY m/s, ripples half as long as still water's and FLOW_STEEPER times as steep.
const FLOW_CHOPPY: f32 = 2.0;
const FLOW_STEEPER: f32 = 3.0;
// Whitewater (linear), and how ragged froth's round is (m).
const WHITEWATER: vec3<f32> = vec3<f32>(0.80, 0.84, 0.84);
// Light lost a metre from which water stains its foam and by which it has, and a thin one's share.
const STAINS: vec2<f32> = vec2<f32>(0.8, 2.6);
const STAINED: vec2<f32> = vec2<f32>(0.7, 0.4);
// How much a slope of murky water darkens or lights its body looked down on, at most each.
const MURK_SHAPES: f32 = 3.4;
const MURK_SHAPED: vec2<f32> = vec2<f32>(0.22, 0.35);
const MURK_ASIDE: f32 = 0.6;
// Metres of murky water seen as before a wall, its shade there (m, share), its line's more light.
const SILT_AT_WALLS: f32 = 0.25;
const AIR_AT_WALLS: f32 = 0.8;
// Metres above its floor from which what lies under water is no part of that floor.
const PROUD: vec2<f32> = vec2<f32>(0.08, 0.22);
// Metres off the floor from which an upright face is a wall's, and the water over it that asks.
const LEDGE: vec2<f32> = vec2<f32>(0.02, 0.04);
const LEDGE_UNDER: vec2<f32> = vec2<f32>(0.05, 0.1);
// Metres each way of a door over which its two rooms' light runs together on the water.
const DOORS_BLEND: f32 = 0.9;
const SHADE_AT_WALLS: vec2<f32> = vec2<f32>(0.05, 0.4);
// The least her water's normal leans to the eye, as a cosine: level water has it 30 m off.
const FACES_LEAST: f32 = 0.05;
const TOUCH_MURKY: f32 = 0.5;
// A fall's strands: the picture's tile across (m) and down (s of falling), then the finer ones'.
const STRANDS: vec2<f32> = vec2<f32>(0.62, 1.9);
const STRANDS_FINE: vec2<f32> = vec2<f32>(0.23, 0.9);
// It tears from its lip (m/s) to where it is most in rags, and the share then torn away.
const FALL_WHOLE: f32 = 0.8;
const FALL_RAGS: f32 = 5.5;
const FALL_TORN: f32 = 0.2;
const FALL_RELIEF: f32 = 0.014;
const FALL_ENDS: f32 = 0.08;
// How softly a strand ends, the spray between strands, and the most white a strand is.
const FALL_SOFT: f32 = 0.3;
const FALL_VEIL: f32 = 0.86;
const FALL_BODY: f32 = 0.8;
const FALL_WHITENS: f32 = 3.2;
const FALL_WHITE: f32 = 0.92;
// Metres from what it strikes it goes to spray in.
const FALL_FOOT: f32 = 0.3;
// Water flung out of a side: the m/s of uv1.x at 1, and the metres round it of uv1.y at 1.
const FLUNG_MOST: f32 = 40.0;
const FLUNG_ROUND: f32 = 3.2;
// How far it is turned from the eye where its outline goes to rags, and how ragged that is.
const FLUNG_SOFT: f32 = 0.45;
const FLUNG_RAGS: f32 = 0.55;
// The share of its way it comes out of the hole over, and the strands left green at its mouth.
const FLUNG_MOUTH: f32 = 0.07;
const FLUNG_GREEN: f32 = 0.4;
const FLUNG_CLOTS: f32 = 0.6;
// A thrown sheet's grain: metres of its water at rest to one of uv1, across and down.
const THROWN_RIDES: vec2<f32> = vec2<f32>(8.0, 2.0);
// Its water gathers in strands: their width and length (m), the share it is uneven by.
const THROWN_STRANDS: vec2<f32> = vec2<f32>(0.05, 0.08);
const THROWN_UNEVEN: f32 = 0.8;
// Metres its two faces ripple together by, finely and broadly: what they mirror moves.
const THROWN_RIPPLE: f32 = 0.007;
const THROWN_SWELL: f32 = 0.012;
// A hole's edge draws up into a cord, half round: its radius (m), beaded, and its steepest lean.
const THROWN_CORD: f32 = 0.0035;
const THROWN_CORD_STEEP: f32 = 3.0;
const THROWN_SOFT: f32 = 0.25;
// Metres its lean is read over; how much steeper its face is drawn than it leans, and the most.
const THROWN_STEP: f32 = 0.003;
const THROWN_RELIEF: f32 = 3.0;
const THROWN_STEEPEST: f32 = 1.5;
// White where it is churned, thick still at its foot (m, from and to); air in the rest.
const THROWN_WHITE: f32 = 0.7;
const THROWN_CHURNED: vec2<f32> = vec2<f32>(0.002, 0.008);
const THROWN_MILK: f32 = 0.15;
const THROWN_MILKY: vec2<f32> = vec2<f32>(0.002, 0.008);
// What its faces mirror looked at straight: two of them.
const THROWN_F0: f32 = 0.1;
// A cord of water mirrors the room all round it: so much, from and to this lean (m a metre).
const THROWN_LENS: f32 = 0.7;
const THROWN_GATHERS: f32 = 0.5;
const THROWN_LENSED: vec2<f32> = vec2<f32>(0.25, 1.2);
// How far its wedge throws the view through it, of what a prism of water would; its ripple's share.
const THROWN_BENDS: f32 = 5.0;
const THROWN_WOBBLE: f32 = 0.6;
const THROWN_BEND_MOST: f32 = 0.6;
// Light up through a pocket's water: its net's depth and width (m), what is between and on it.
const RISEN_DEEP: f32 = 0.5;
const RISEN_NET: f32 = 0.42;
const RISEN_LEAST: f32 = 0.6;
const RISEN_MORE: f32 = 0.4;
// What light loses on its way down to what is drowned, of what it loses on its way to the eye.
const WATER_DOWN: f32 = 0.7;
const FROTH_RAGGED: f32 = 0.16;
// It churns where it lands: carried its whole way out, its foam is combed into rings.
const FROTH_CARRIED: f32 = 0.09;
// Her decks' water: ripples' steepness where calm and where broken, times the material's.
const FIELD_LEANS_LOST: f32 = 0.006;
// Streaks on fast water: from and to (m/s), a metre's worth across, times as long, metres high.
const STREAKS_FROM: f32 = 0.5;
const STREAKS_FULL: f32 = 1.6;
const STREAK_ACROSS: f32 = 9.0;
const STREAK_LONG: f32 = 6.0;
const STREAK_HIGH: f32 = 0.014;
const STREAK_LOST: f32 = 0.003;
const FAST_FLATTER: f32 = 0.4;
const FAST_FINER: f32 = 1.2;
const FAST_LOST: f32 = 0.0002;
// Fast water breaks smaller by its depth (m), most in shoals: as steep in the deep, it is flecks.
const DEEP_FINER: f32 = 1.6;
const DEEP_LOST: f32 = 0.0028;
const DEEP_FROM: vec2<f32> = vec2<f32>(0.2, 0.45);
const SHOAL_FINER: f32 = 5.5;
const SHOAL_FROM: vec2<f32> = vec2<f32>(0.05, 0.18);
// Metres from the eye: nearer, each ripple is a grain by itself.
const SHOAL_NEAR: vec2<f32> = vec2<f32>(1.5, 2.8);
// The share of its bending left out: what is seen through fine fast ripples would be torn apart.
const FAST_STEADY: f32 = 0.6;
const BODY_STEADY: f32 = 0.85;
const FIELD_CALM: f32 = 0.35;
const FIELD_CHOPPY: f32 = 2.6;
// Its ripples run longer than still water's, and each next one is this much less steep.
const FIELD_LONGER: f32 = 1.5;
const FIELD_SOFTER: f32 = 0.6;
const FINE_LENGTH: f32 = 0.17;
const FINE_STEEP: f32 = 0.065;
const TORN_STEEP: f32 = 0.3;
// How beaten water is torn however slowly it runs: on straight waves its lamps lie in combs.
const TORN_BEATEN: vec2<f32> = vec2<f32>(0.08, 0.3);
const FINE_SOFTER: f32 = 0.75;
// Close by it is at least so steep: flatter, lamps lie in a few curled worms on bare dark water.
const TORN_LEAST: vec2<f32> = vec2<f32>(2.6, 1.2);

// How far their crests wander, and over what, in their lengths: straight, glints lie in rows.
const FINE_WANDERS: vec2<f32> = vec2<f32>(1.1, 1.7);
// Under what its own waves can hold, of the pattern's fine ripples: their length and steepness.
const RIPPLE_FINER: f32 = 0.55;
const RIPPLE_ROUGH: f32 = 0.7;
const RIPPLE_ROUGHER: f32 = 2.0;
// The most its foam covers: past it white water is a blank slab.
const RIPPLE_WHITEST: f32 = 0.64;
// Foam gathers on crests and thins in troughs: its share a metre of height, and the most.
const FOAM_CRESTS: f32 = 4.5;
const FOAM_CRESTS_MOST: f32 = 0.08;
// Its rafts: metres across, and what is left of it between them.
const RAFTS_WIDE: f32 = 0.85;
const RAFTS_BARE: f32 = 0.35;
// Its foam: patches, the milk's tile under it (m), how far it is drawn out (s), its relief (m).
const FIELD_PATCH: f32 = 0.9;
const FIELD_STREETS: f32 = 2.3;
const FIELD_RAFTS: f32 = 2.6;
// The veil's two tiles (m), the first's share, and its bubbles' two.
const VEIL_WIDE: f32 = 1.3;
const VEIL_FINE: f32 = 0.53;
const VEIL_MOSTLY: f32 = 0.72;
// The share of a tile its climbs are told over (foam_veil.rs's `CLIMB`).
const VEIL_CLIMB: f32 = 0.015625;
const BUBBLES_WIDE: f32 = 0.23;
const BUBBLES_FINE: f32 = 0.13;
// How high foam stands from first film to whole, and from first lumps; how far bubbles open it.
const FILMS: vec2<f32> = vec2<f32>(-0.52, 0.08);
const LUMPS: vec2<f32> = vec2<f32>(-0.08, 0.4);
const BUBBLES_OPEN: f32 = 0.85;
// Foam under this much is dying.
const FOAM_LAST: f32 = 0.35;
const FOAM_TEXELS: f32 = 512.0;
// Metres the water's point moves to the next pixel across and down, and on the pattern's plane.
var<private> world_x: vec3<f32>;
var<private> world_y: vec3<f32>;
// How tightly its face turns there, 1 over metres, and how unevenly it leans within the pixel.
var<private> curved: f32;
var<private> uneven: f32;
var<private> pixel_x: vec2<f32>;
var<private> pixel_y: vec2<f32>;
// How far this pixel is froth near the eye that faces it.
var<private> froth_faces: f32 = 0.0;
// How far a torrent breaks there on what stands in it, 0 to 1.
var<private> lapped: f32 = 0.0;
const FIELD_DRAWN: f32 = 0.07;
const FIELD_RELIEF: f32 = 0.045;
const FIELD_BUMP: f32 = 0.012;
const HEAP_BUMP: f32 = 0.05;
const HEAP_RELIEF: f32 = 0.09;
const FOAM_ROUGH: f32 = 0.75;
// How rough the wet film on it is, what it shines in a lamp to water's 1, and of the room about it.
const FOAM_WET: f32 = 0.3;
const FOAM_SHINES: f32 = 14.0;
const FOAM_MIRRORS: f32 = 2.0;
const FOAM_BY_EYE: f32 = 0.35;
const FOAM_LEANS: vec2<f32> = vec2<f32>(0.6, 1.05);
const FOAM_RELIEF: f32 = 0.9;
// Less foam than this is none: a few flakes over a mirror are scratches on it.
const FOAM_LEAST: vec2<f32> = vec2<f32>(0.1, 0.34);
const RIPPLE_FOAM: vec2<f32> = vec2<f32>(0.12, 0.62);
// The most its film and its lumps cover, and how dark it lies in its dips.
const FOAM_FILM: f32 = 0.6;
const FOAM_RAFT: f32 = 0.96;
const FOAM_DIPS: f32 = 0.62;
// How far ahead and aside of overhead the light on foam falls from, and its least and most.
const FORM_AHEAD: f32 = 0.8;
const FORM_ASIDE: f32 = 0.6;
const FORM_LIT: vec2<f32> = vec2<f32>(0.5, 1.5);
// Waves lean from the light more than to it: without this foam is greyer on the whole.
const FORM_GAIN: f32 = 1.15;
// How much higher old foam must stand to lie whole.
const FOAM_THINS: f32 = 0.35;
// Air beaten into the water under foam: what it scatters, its share at most, how deep it seems (m).
const MILK: vec3<f32> = vec3<f32>(0.34, 0.42, 0.38);
const MILK_MOST: f32 = 0.24;
const MILK_DEEP: f32 = 0.04;
const MILK_SOFT: f32 = 3.0;
// Pale water round foam: its share, in fouled water, by how much foam, read at what level.
const HALO_MOST: f32 = 0.38;
const HALO_FOULED: f32 = 0.03;
const HALO_FOAM: vec2<f32> = vec2<f32>(0.15, 0.7);
const HALO_LEVEL: f32 = 2.0;
const HALO_BARE: f32 = 0.2;
const HALO_SHAPED: f32 = 0.5;
// Air all through beaten water: what it hides a metre, its hue, from what stir, m/s and metres.
const AIR_HIDES: f32 = 4.5;
// Scattered by it, light goes this many times the depth to reach her floor.
const AIR_DOWN: f32 = 2.0;
const AIR_SPARES: f32 = 0.9;
const FOAM_SPARES: f32 = 0.93;
// Metres past a limb over which that eases, and from its feet a body's middle may be.
const BODY_SOFT: f32 = 0.16;
const BODY_SPAN: f32 = 1.1;
const AIR_HUE: vec3<f32> = vec3<f32>(0.021, 0.031, 0.028);
const AIR_BEATEN: vec2<f32> = vec2<f32>(0.1, 0.6);
const AIR_FAST: vec2<f32> = vec2<f32>(0.1, 0.9);
// So stirred, slow water has its air still.
const AIR_KEPT: vec2<f32> = vec2<f32>(0.35, 0.75);
const AIR_DEEP: vec2<f32> = vec2<f32>(0.02, 0.14);
// The same where it races, and from what m/s and stir it does.
const AIR_RACES: vec2<f32> = vec2<f32>(0.008, 0.045);
const RACES: vec2<f32> = vec2<f32>(0.5, 1.1);
const RACES_BEATEN: vec2<f32> = vec2<f32>(0.5, 0.85);
const AIR_THIN: vec2<f32> = vec2<f32>(6.0, 0.2);
// Its hue from where it is thinnest to thickest: one all over is paint.
const AIR_PALES: vec2<f32> = vec2<f32>(0.65, 1.15);
// Metres its thicker drifts are across, and how far they part from its mean: more is holes.
const AIR_DRIFTS: f32 = 0.6;
const AIR_UNEVEN: f32 = 0.45;
// Its share where no foam lies over it, and how far a wave's lean shades it.
const AIR_BARE: f32 = 0.45;
const AIR_SHAPED: f32 = 0.7;
const AIR_FOILS: f32 = 0.35;
const AIR_LOW: vec2<f32> = vec2<f32>(0.2, 0.5);
const AIR_LOST: f32 = 0.05;
const AIR_DIMS: f32 = 0.3;
// Past these metres it is whole again: a far reach mirrors the lit end of the room.
const AIR_FAR: vec2<f32> = vec2<f32>(9.0, 15.0);
// Its glints: how wide (m, and in pixels' footprints), how fast they turn (m/s), their share of it.
const GLINT_CELL: f32 = 0.04;
const GLINT_FEET: f32 = 1.5;
const GLINT_RUNS: f32 = 0.25;
const GLINT_PARTS: f32 = 0.45;
const GLINT_MEAN: f32 = 0.144;
// Its leading edge: how deep it is whole (m), how ragged, and the scum left of still water's.
const FIELD_EDGE: f32 = 0.012;
const LIP_LIGHT: f32 = 0.08;
// Metres water is drawn to by what it meets.
const TOUCH: f32 = 0.025;
const TOUCH_LEAN: f32 = 0.55;
// Metres of water that climb nothing, and that climb all they meet.
const TOUCH_DEEP: vec2<f32> = vec2<f32>(0.015, 0.06);
// m/s from which running water is torn off a wall, however shallow; slower, it keeps a wet rim.
const TOUCH_RUNS: vec2<f32> = vec2<f32>(0.35, 0.8);
const TOUCH_LIGHT: f32 = 0.9;
// What is left of the line where it is a pixel's width or less.
const TOUCH_FAR: f32 = 0.45;
// Foam a body beats up, of what its churn asks.
const CHURN_FOAM: f32 = 0.85;
// How much whiter foam beaten hardest is: white right through, and lace only round that.
const FOAM_CORE: f32 = 0.06;
// Depths (m) between which water on a floor comes to carry its foam.
const FOAM_FILM_DEEP: vec2<f32> = vec2<f32>(0.004, 0.04);
// A running front's lip: how wide (m), the speeds and slopes it swells between, its lean.
const LIP_WIDE: f32 = 0.08;
const LIP_RUNS: vec2<f32> = vec2<f32>(0.08, 0.4);
const LIP_STEEP: vec2<f32> = vec2<f32>(0.03, 0.09);
const LIP_LEAN: f32 = 0.7;
const LIP_BARE: f32 = 0.1;
// How deep (m) running water is whole: its front does not fade out as a still edge does.
const LIP_THIN: f32 = 0.0022;
// A fast front's slope, metres of its foot in its own shade, how dark that is, and its foam.
const ROLLS_SLOPE: f32 = 0.2;
const ROLLS_FOOT: f32 = 0.035;
const ROLLS_SHADE: f32 = 0.65;
const ROLLS_WHITE: f32 = 0.85;
// A running film, by its depths (m), and how many times over it bends the floor.
const FILM_DEEP: vec3<f32> = vec3<f32>(0.012, 0.03, 0.12);
const FILM_BENDS: f32 = 5.0;
// Metres off a wall foam is frayed.
const WALL_FRAYED: f32 = 0.04;
// Metres of look before a wall over which rough water's own edge is torn, from what m/s and stir.
const EDGE_TORN: f32 = 0.09;
const EDGE_RUNS: vec2<f32> = vec2<f32>(0.7, 1.4);
const EDGE_TORN_BY: vec2<f32> = vec2<f32>(0.35, 0.8);
// Pixels round it a face is looked at to be called flat, and metres it may stray.
const EDGE_FLAT_PX: f32 = 16.0;
const EDGE_FLAT: vec2<f32> = vec2<f32>(0.02, 0.05);
// Metres off a wall beaten water froths, and how much of its bright line that breaks.
const WALL_LAPS: f32 = 0.13;
const WALL_FROTH: f32 = 0.7;
const TOUCH_BROKEN: f32 = 0.85;
const TOUCH_SEEN: f32 = 1.5;
// Metres its edge is torn back along a floor, and the steepest front so torn.
const FIELD_FRINGE: f32 = 0.14;
const FIELD_FRONT: f32 = 0.7;
const FIELD_RAGGED: f32 = 0.14;
const FIELD_SCUM: f32 = 0.12;
const FIELD_BEND_NEAR: f32 = 0.8;
const FOAM_MOST: f32 = 0.7;
const FAR_COVERS: f32 = 0.85;
// Froth's foam where a pour lands, and at its round.
const FROTH_MOST: f32 = 0.95;
const FROTH_RIM: f32 = 0.35;
// How far the view through a falling sheet is followed to find what it bends to, metres.
const SHEET_BEND_REACH: f32 = 0.5;

struct Face {
    n: vec3<f32>,
    lost: f32,
    // keep: how much face there is (1 but at a sheet's ragged edges and past a froth's rim).
    white: f32,
    keep: f32,
    // Its foam's tone, and the share of air in the water under it.
    tone: f32,
    milk: f32,
    // How full of air all of it is, 0 to 1.
    air: f32,
    // How it glints, about 1, where it holds air and is seen low; elsewhere unset, and unread.
    glints: f32,
    // What its foam's relief adds to its normal: light on it, not the view through the water.
    bump: vec3<f32>,
    // The share of its bending the view through it is spared, 0 unless set.
    steady: f32,
    // How far the rings of what touches it are still to be drawn on it: its own waves run by them.
    ringed: f32,
    // Of the light on its far side, the share that comes through it, 0 unless set.
    soft: f32,
    // Running water's normal by its waves alone, without its wrinkles; elsewhere unset, and unread.
    wave: vec3<f32>,
    // A thrown sheet's alone: how its water thickens along its face (m a metre), and its metres.
    wedge: vec3<f32>,
    thick: f32,
    bends: vec3<f32>,
};

// Foam drifts together: streets of it and open water between, the more broken the more there is.
fn gathered(p: vec2<f32>, amount: f32) -> f32 {
    let streets = smoothstep(0.3, 0.7, cloud_noise(p / FIELD_STREETS + vec2<f32>(3.1, 8.7)));
    return amount * (0.5 + cloud_noise(p / FIELD_PATCH)) * mix(mix(0.2, 1.2, streets), mix(0.72, 1.12, streets), smoothstep(0.75, 1.0, amount));
}

const VEIL_TURN: mat2x2<f32> = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
const VEIL_LEVEL: mat2x2<f32> = mat2x2<f32>(1.0, 0.0, 0.0, 1.0);

// The veil by the pixel's own footprint: along a low look it is long and thin, not wide.
fn veil_seen(at: vec2<f32>, turn: mat2x2<f32>, size: f32) -> vec2<f32> {
    return textureSampleGrad(foam_veil, s_mat, turn * at / size, turn * pixel_x / size, turn * pixel_y / size).rg;
}

// How late the veil tears at `p`, round 0: two tiles of it, or its lumps repeat.
fn foam_at(p: vec2<f32>, drawn: vec2<f32>) -> f32 {
    return VEIL_MOSTLY * veil_seen(p + drawn, VEIL_LEVEL, VEIL_WIDE).x + (1.0 - VEIL_MOSTLY) * veil_seen(p - drawn, VEIL_TURN, VEIL_FINE).x - 0.5;
}

// A flow followed by two pictures half a lap apart: how far each is, and the first's weight.
fn two_laps(turns: f32) -> vec3<f32> {
    let phase0 = fract(turns);
    return vec3<f32>(phase0, fract(turns + 0.5), 1.0 - abs(2.0 * phase0 - 1.0));
}

// Bubbles' holes in the veil: past the eye's reach their mean, so foam far off is as white.
fn bubbles_at(q0: vec2<f32>, q1: vec2<f32>, w0: f32, w1: f32) -> f32 {
    let one = veil_seen(q0, VEIL_LEVEL, BUBBLES_WIDE).y * w0 + veil_seen(q1, VEIL_LEVEL, BUBBLES_WIDE).y * w1;
    let two = veil_seen(q0, VEIL_TURN, BUBBLES_FINE).y * w0 + veil_seen(q1, VEIL_TURN, BUBBLES_FINE).y * w1;
    return 1.0 - (1.0 - one) * (1.0 - 0.8 * two);
}

// How high foam `dense` so much stands over what it leaves bare, of its picture's two copies.
fn foam_stands(q0: vec2<f32>, q1: vec2<f32>, w0: f32, w1: f32, drawn: vec2<f32>, dense: f32) -> f32 {
    // Two pictures' mean is flatter than either: without this foam blurs at each half period.
    let sharp = 1.0 / sqrt(w0 * w0 + w1 * w1);
    // The last of it shrinks into its clots: at none, no part of the picture reaches a film.
    let last = FILMS.x * (1.0 - smoothstep(0.0, FOAM_LAST, dense));
    return 0.5 + (foam_at(q0, drawn) * w0 + foam_at(q1, drawn) * w1) * sharp - (1.0 - 1.02 * dense) + last;
}

// The veil, and how it climbs over a step of FIELD_BUMP each way along its plane.
fn veil_climbs(at: vec2<f32>, turn: mat2x2<f32>, size: f32) -> vec3<f32> {
    let seen = textureSampleGrad(foam_veil, s_mat, turn * at / size, turn * pixel_x / size, turn * pixel_y / size);
    return vec3<f32>(seen.x, ((seen.zw - 0.5) * turn) * (FIELD_BUMP / (size * VEIL_CLIMB)));
}

// `foam_stands` and how it climbs, off one look at each of the veil's tiles rather than three.
fn foam_climbs(q0: vec2<f32>, q1: vec2<f32>, w0: f32, w1: f32, drawn: vec2<f32>, dense: f32) -> vec3<f32> {
    let sharp = 1.0 / sqrt(w0 * w0 + w1 * w1);
    let last = FILMS.x * (1.0 - smoothstep(0.0, FOAM_LAST, dense));
    let wide = veil_climbs(q0 + drawn, VEIL_LEVEL, VEIL_WIDE) * w0 + veil_climbs(q1 + drawn, VEIL_LEVEL, VEIL_WIDE) * w1;
    let fine = veil_climbs(q0 - drawn, VEIL_TURN, VEIL_FINE) * w0 + veil_climbs(q1 - drawn, VEIL_TURN, VEIL_FINE) * w1;
    let seen = (VEIL_MOSTLY * wide + (1.0 - VEIL_MOSTLY) * fine) * sharp;
    return vec3<f32>(seen.x - 0.5 * sharp - 0.5 + 1.02 * dense + last, seen.yz);
}

fn field_foam(q0: vec2<f32>, q1: vec2<f32>, w0: f32, w1: f32, drawn: vec2<f32>, amount: f32) -> f32 {
    return foam_stands(q0, q1, w0, w1, drawn, gathered(q0, amount) * w0 + gathered(q1, amount) * w1);
}

// Too far to see its lumps, foam covers what they would, streets and all.
fn far_foam(q0: vec2<f32>, q1: vec2<f32>, w0: f32, w1: f32, amount: f32) -> f32 {
    let dense = clamp(gathered(q0, amount) * w0 + gathered(q1, amount) * w1, 0.0, 1.0);
    return FAR_COVERS * dense * sqrt(dense);
}

// How far foam is beaten up there: old on calm water, or on a film, it is thin and seen through.
fn foam_body(i: VsOut) -> f32 {
    return mix(0.2, 1.0, smoothstep(0.12, 0.6, i.uv.y)) * mix(0.45, 1.0, smoothstep(0.03, 0.16, i.uv1.y * RIPPLE_DEEP));
}

// x how much foam covers, y its tone: a film of bubbles where it thins, whole on its lumps.
fn foam_lies(here: f32, bubbles: f32, body: f32) -> vec2<f32> {
    let lump = smoothstep(LUMPS.x, LUMPS.y, here - FOAM_THINS * (1.0 - body));
    let film = FOAM_FILM * mix(0.6, 1.0, body) * smoothstep(FILMS.x, FILMS.y, here) * (1.0 - BUBBLES_OPEN * bubbles);
    let whole = FOAM_RAFT * lump * (1.0 - bubbles * (0.6 - 0.42 * lump));
    return vec2<f32>(film + (1.0 - film) * whole, mix(FOAM_DIPS, 1.0, lump));
}

// A fall's strands, 0 to 1: water at speed v fell for v / g, so each rides down as it fell.
fn fall_strands(across: f32, fell: f32, foot: f32) -> f32 {
    let at = vec2<f32>(across, fell);
    // Strands wander and cross as they fall: ruled straight, they are a curtain of cloth.
    let sway = vec2<f32>(0.1 * (cloud_noise(vec2<f32>(across * 2.1, fell * 4.0)) - 0.5) + 0.035 * (cloud_noise(vec2<f32>(across * 8.0, fell * 13.0)) - 0.5), 0.0);
    let wide = textureSampleLevel(foam_picture, s_mat, (at + sway) / STRANDS, log2(max(foot * FOAM_TEXELS / STRANDS.x, 1.0)) + 0.7).r;
    let fine = textureSampleLevel(foam_picture, s_mat, (at + sway) / STRANDS_FINE + vec2<f32>(0.31, 0.77), log2(max(foot * FOAM_TEXELS / STRANDS_FINE.x, 1.0)) + 0.2).g;
    // It comes over its lip in lumps, and they ride down it.
    let gusts = cloud_noise(vec2<f32>(across * 1.3, fell * 5.0));
    let lumps = cloud_noise(vec2<f32>(across * 5.0 + 3.7, fell * 11.0));
    return clamp(0.5 + 1.7 * (wide * 0.4 + fine * 0.14 + gusts * 0.24 + lumps * 0.22 - 0.5), 0.0, 1.0);
}

// 1 mid of flung water as seen, 0 at its outline: as if round, for flat it ends in a blade.
fn flung_turned(i: VsOut) -> f32 {
    let way = normalize(i.tangent.xyz);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), way) + vec3<f32>(1e-6, 0.0, 0.0));
    let over = cross(way, right);
    let to_eye = g.camera_pos.xyz - i.world;
    let seen = vec2<f32>(dot(to_eye, right), dot(to_eye, over) * max(i.uv.x, 1.0));
    let turn = 6.2831853 * (i.uv1.y - 0.25);
    return max(dot(vec2<f32>(cos(turn), sin(turn)), normalize(seen + vec2<f32>(0.0, 1e-6))), 0.0);
}

// Share of air in the water under foam: the rafts' picture out of focus.
fn milk_under(p: vec2<f32>, dense: f32, foot: f32) -> f32 {
    let one = mat2x2<f32>(0.83, 0.56, -0.56, 0.83) * p;
    let raft = textureSampleLevel(foam_picture, s_mat, one / FIELD_RAFTS, max(log2(max(foot * FOAM_TEXELS / FIELD_RAFTS, 1.0)), MILK_SOFT)).r;
    return MILK_MOST * smoothstep(0.8, 1.5, raft + 1.1 * dense);
}

fn field_milk(p: vec2<f32>, amount: f32, foot: f32) -> f32 {
    return milk_under(p, gathered(p, amount), foot);
}

struct Lace {
    white: f32,
    tone: f32,
    milk: f32,
    // What its relief adds to the normal.
    bump: vec3<f32>,
};

// Metres its drift changes by in a metre where a copy of foam's picture is half given up.
const FOLDS: f32 = 0.45;

// How far each copy of foam's picture is still as it was laid, 1 whole, never quite 0.
fn unfolded(at: vec2<f32>, deck: i32) -> vec2<f32> {
    let d = vec2<f32>(1.5 / f32(RIPPLE_SIZE), 0.0);
    let k = deck + i32(RIPPLE_DECKS);
    let x = textureSampleLevel(ripple_face, scene_sampler, at + d, k, 0.0) - textureSampleLevel(ripple_face, scene_sampler, at - d, k, 0.0);
    let z = textureSampleLevel(ripple_face, scene_sampler, at + d.yx, k, 0.0) - textureSampleLevel(ripple_face, scene_sampler, at - d.yx, k, 0.0);
    let bends = vec2<f32>(dot(x.xy, x.xy) + dot(z.xy, z.xy), dot(x.zw, x.zw) + dot(z.zw, z.zw)) / pow(2.0 * d.x * RIPPLE_SIDE * FOLDS, 2.0);
    return 1.0 / (1.0 + bends * bends) + 1e-4;
}

// Foam near the eye rides the water its waves run on, picture and all (ADR 0312).
fn lace_carried(own: Ripple, world: vec3<f32>, foot: f32, body: f32, front: f32) -> Lace {
    var amount = min(max(own.foam * smoothstep(RIPPLE_FOAM.x, RIPPLE_FOAM.y, own.foam), ROLLS_WHITE * front), RIPPLE_WHITEST);
    let about = textureSampleLevel(ripple_face, scene_sampler, own.at.xy, i32(own.at.z), HALO_LEVEL).w;
    var halo = HALO_MOST * smoothstep(HALO_FOAM.x, HALO_FOAM.y, about) * (1.0 - clamp(foot * 10.0 - 0.25, 0.0, 1.0));
    if (amount <= 0.01 && halo <= 0.0) { return Lace(0.0, 1.0, 0.0, vec3<f32>(0.0)); }
    let crest = clamp(ripple_height(vec4<f32>(own.at, 1.0)) * FOAM_CRESTS, -FOAM_CRESTS_MOST, FOAM_CRESTS_MOST);
    let turn = ripple_turn();
    // The picture lies on her deck: so do the pixel's sides while it is read.
    let sides = array<vec2<f32>, 2>(pixel_x, pixel_y);
    pixel_x = (turn * vec3<f32>(sides[0].x, 0.0, sides[0].y)).xz;
    pixel_y = (turn * vec3<f32>(sides[1].x, 0.0, sides[1].y)).xz;
    let deck = i32(own.at.z);
    let p = own.at.xy * RIPPLE_SIDE + ripples_seen.decks[deck].xy;
    let drifts = textureSampleLevel(ripple_face, scene_sampler, own.at.xy, deck + i32(RIPPLE_DECKS), 0.0);
    // Folded by a current that shears, a copy of the picture gives way to the younger one.
    let whole = vec2<f32>(ripples_seen.gathered[deck].y, 1.0 - ripples_seen.gathered[deck].y) * unfolded(own.at.xy, deck);
    let w0 = whole.x / (whole.x + whole.y);
    let w1 = 1.0 - w0;
    let q0 = p + drifts.xy;
    let q1 = p + drifts.zw + vec2<f32>(31.7, 11.3);
    // Bare water a metre across between its rafts: one density all over is a hide, not foam.
    let raft = vec2<f32>(smoothstep(0.32, 0.62, cloud_noise(q0 / RAFTS_WIDE)), smoothstep(0.32, 0.62, cloud_noise(q1 / RAFTS_WIDE))) - 0.5;
    let parted = saturate(0.5 + (raft.x * w0 + raft.y * w1) / sqrt(w0 * w0 + w1 * w1));
    // But none over a front, which is all broken water.
    let rafts = mix(parted, 1.0, smoothstep(0.0, 0.4, front));
    // Pale where no foam is drawn, it is fog.
    halo *= mix(HALO_BARE, 1.0, rafts);
    amount = max(amount * mix(RAFTS_BARE, 1.2, rafts) + crest * smoothstep(0.0, 0.3, amount), 0.0);
    let core = FOAM_CORE * smoothstep(0.5, 0.85, amount);
    let none = vec2<f32>(0.0);
    let here = foam_stands(q0, q1, w0, w1, none, amount) + core;
    let far = clamp(foot * 10.0 - 0.25, 0.0, 1.0);
    var rise = vec2<f32>(0.0);
    let stands = smoothstep(-0.2, 0.1, here) * (1.0 - far);
    if (stands > 0.0) {
        let dx = vec2<f32>(FIELD_BUMP, 0.0);
        let ax = foam_stands(q0 + dx, q1 + dx, w0, w1, none, amount) + core;
        let az = foam_stands(q0 + dx.yx, q1 + dx.yx, w0, w1, none, amount) + core;
        rise = vec2<f32>(ax - here, az - here) * (FIELD_RELIEF / FIELD_BUMP * stands);
        // Its heaps too, or foam shades as a sheet with a grain.
        let wide = vec2<f32>(HEAP_BUMP, 0.0);
        let heap_x = foam_stands(q0 + wide, q1 + wide, w0, w1, none, amount) - foam_stands(q0 - wide, q1 - wide, w0, w1, none, amount);
        let heap_z = foam_stands(q0 + wide.yx, q1 + wide.yx, w0, w1, none, amount) - foam_stands(q0 - wide.yx, q1 - wide.yx, w0, w1, none, amount);
        rise += vec2<f32>(heap_x, heap_z) * (HEAP_RELIEF * body / (2.0 * HEAP_BUMP) * stands);
    }
    let lies = foam_lies(here, bubbles_at(q0, q1, w0, w1), body);
    pixel_x = sides[0];
    pixel_y = sides[1];
    let v = turn * normalize(g.camera_pos.xyz - world);
    let under = v.xz / max(v.y, 0.35) * MILK_DEEP;
    return Lace(
        mix(lies.x, FAR_COVERS * saturate(amount) * sqrt(saturate(amount)), far),
        mix(lies.y, 0.85, far),
        max(milk_under(q0 - under, amount, foot) * w0 + milk_under(q1 - under, amount, foot) * w1, halo),
        -vec3<f32>(rise.x, 0.0, rise.y) * turn,
    );
}

// A thrown sheet's water with its grain (m), its faces' ripple (m), and how beaded a cord is there.
fn thrown_water(thick: f32, q: vec2<f32>) -> vec3<f32> {
    let sway = 0.02 * (cloud_noise(q * vec2<f32>(7.0, 5.0)) - 0.5);
    let wide = cloud_noise((q + vec2<f32>(sway)) / THROWN_STRANDS);
    let fine = cloud_noise((q - vec2<f32>(sway)) / (0.4 * THROWN_STRANDS) + vec2<f32>(5.3, 1.7));
    let beads = cloud_noise(q / 0.011 + vec2<f32>(9.1, 3.3));
    // Squared: broad thin webs between narrow thick strands.
    let grain = (wide + 0.6 * fine + 0.4 * beads) * 0.5;
    let water = thick * (1.0 - THROWN_UNEVEN + THROWN_UNEVEN * 3.2 * grain * grain);
    return vec3<f32>(water, THROWN_SWELL * wide + THROWN_RIPPLE * (fine + 0.5 * beads), beads);
}

// Fast water drawn out along its way: its slope across x and z, in two set frames, so none shears.
fn streaks(q: vec2<f32>, ways: vec2<f32>) -> vec2<f32> {
    let d = vec2<f32>(0.25, 0.0);
    var s = vec2<f32>(0.0);
    if (ways.x > 0.05) {
        let u = vec2<f32>(q.y * STREAK_ACROSS, q.x * STREAK_ACROSS / STREAK_LONG);
        s.y = ways.x * (cloud_noise(u + d) - cloud_noise(u - d)) * 2.0 * STREAK_ACROSS;
    }
    if (ways.y > 0.05) {
        let u = vec2<f32>(q.x * STREAK_ACROSS + 17.3, q.y * STREAK_ACROSS / STREAK_LONG + 5.1);
        s.x = ways.y * (cloud_noise(u + d) - cloud_noise(u - d)) * 2.0 * STREAK_ACROSS;
    }
    return s;
}

// `across` the way its uv1 x grows: holes where its water is under what it tears at.
fn thrown_face(i: VsOut, geo: vec3<f32>, across: vec3<f32>, along: vec3<f32>) -> Face {
    let tears = mat.see_flow.z;
    let thick = max(i.tangent.w, 0.0);
    let q = i.uv1 * THROWN_RIDES;
    let water = thrown_water(thick, q);
    let beside = thrown_water(thick + i.uv.x * THROWN_STEP, q + vec2<f32>(THROWN_STEP, 0.0));
    let below = thrown_water(thick + i.uv.y * THROWN_STEP, q + vec2<f32>(0.0, THROWN_STEP));
    let slope = (vec2<f32>(beside.x, below.x) - vec2<f32>(water.x)) / THROWN_STEP;
    let ripple = (vec2<f32>(beside.y, below.y) - vec2<f32>(water.y)) / THROWN_STEP;
    let steep = max(length(slope), 1e-4);
    // No fatter than the film about it can feed: its last threads go without an outline.
    let round = THROWN_CORD * (0.4 + 1.2 * water.z) * saturate(2.5 * (thick / tears - 1.0));
    // In from the nearest hole's edge, in cord radii: half round to 1, sunk back into the film by 3.
    let t = max(water.x - tears, 0.0) / max(steep * round, 1e-7);
    let u = saturate(1.0 - t);
    let back = saturate(0.5 * (t - 1.0));
    let cord = 2.0 * round * select(1.0 - back * back * (3.0 - 2.0 * back), sqrt(1.0 - u * u), t < 1.0);
    let rises = select(-6.0 * back * (1.0 - back), min(2.0 * u / sqrt(max(1.0 - u * u, 1e-4)), THROWN_CORD_STEEP), t < 1.0);
    let lean = slope + slope * (rises / steep);
    let here = water.x + cord;
    var f: Face;
    f.wedge = across * lean.x + along * lean.y;
    f.thick = here;
    let rippled = across * ripple.x + along * ripple.y;
    let bends = f.wedge * ((WATER_IOR - 1.0) * THROWN_BENDS) + rippled * THROWN_WOBBLE;
    f.bends = bends / max(1.0, length(bends) / THROWN_BEND_MOST);
    // Each of its two faces leans by half its wedge.
    let relief = f.wedge * (0.5 * THROWN_RELIEF) + rippled;
    f.n = normalize(geo - relief / max(1.0, length(relief) / THROWN_STEEPEST));
    f.keep = smoothstep(0.0, THROWN_SOFT * tears, water.x - tears);
    f.white = THROWN_WHITE * smoothstep(THROWN_CHURNED.x, THROWN_CHURNED.y, water.x);
    f.tone = 1.0;
    f.lost = 0.002;
    f.milk = THROWN_MILK * smoothstep(THROWN_MILKY.x, THROWN_MILKY.y, here);
    f.bump = vec3<f32>(0.0);
    return f;
}

// Simulated water (`Flow::Torrent`): no map lies on it, so its picture rides it in the round.
const TORRENT_PERIOD: f32 = 0.14;
// Its foam's relief (m), and how much finer than a flood's its picture is.
const TORRENT_RELIEF: f32 = 0.016;
const TORRENT_FINER: f32 = 2.7;
// Its ripples: the longest (m), and how steep where calm and where beaten.
const TORRENT_LONGEST: f32 = 0.31;
const TORRENT_STEEP: vec2<f32> = vec2<f32>(0.05, 0.40);
// Where calm, the longest of what still stirs it (m), and the m/s between which that is lost.
const STIRS_LONGEST: f32 = 0.85;
const STIRS_LOST: vec2<f32> = vec2<f32>(0.4, 1.8);
// Air beaten into it: how white the water under its foam is, and how rough its face.
const TORRENT_MILK: f32 = 0.85;
const TORRENT_PALE: vec3<f32> = vec3<f32>(0.50, 0.58, 0.56);
const TORRENT_LOST: f32 = 0.006;
// Fast water shows its strands: so many a metre, and metres from one tap along one to the next.
const STRANDS_AT: f32 = 62.0;
const STRANDS_LONG: f32 = 0.014;
const STRAND_TAPS: i32 = 6;
// The m/s they are whole at, their tone between them and on one, and what one adds to foam.
const STRANDS_PACE: f32 = 2.5;
const STRANDS_TONE: vec2<f32> = vec2<f32>(0.60, 1.60);
const STRANDS_FOAM: f32 = 0.45;
// Metres a pixel by which one is too fine to be seen.
const STRANDS_FAR: vec2<f32> = vec2<f32>(0.003, 0.009);
// A thin sheet of it is torn to lace, between how beaten: its holes' edges, and how many a metre.
const TEARS: vec2<f32> = vec2<f32>(0.25, 0.70);
const LACE: vec2<f32> = vec2<f32>(0.36, 0.52);
const LACE_FINE: f32 = 16.0;
// Of the planes its picture lies on, one it turns from this far is left out.
const TORRENT_LEAST: f32 = 0.12;
// Its faces lie many deep: its lamps' shadows take fewer taps, its mirror only where it is seen.
const TORRENT_TAPS: u32 = 2u;
const TORRENT_MIRRORS: vec2<f32> = vec2<f32>(0.012, 0.04);
// How much of what is about it is water (a level face's is half): in hollows its foam darkens.
const TORRENT_HOLLOW: vec2<f32> = vec2<f32>(0.40, 0.74);
const TORRENT_DARK: f32 = 0.68;
// Of the light on its far side, what beaten water lets through; and how wet its froth shines.
const TORRENT_SOFT: f32 = 0.55;
const TORRENT_SHINES: f32 = 0.38;
const TORRENT_UNEVEN: f32 = 0.4;
// Near the eye froth opens, between these metres off, by so much: more where little water is about.
const TORRENT_OPENS: vec2<f32> = vec2<f32>(1.0, 5.0);
const TORRENT_OPEN: vec2<f32> = vec2<f32>(0.18, 0.55);
const TORRENT_THIN: vec2<f32> = vec2<f32>(0.20, 0.44);
const TORRENT_SHEET: f32 = 0.42;
// The air in it lies in drifts, so many a metre, so little to so much of it: even, it is silk.
const TORRENT_DRIFTS: f32 = 2.6;
const TORRENT_DRIFTED: vec2<f32> = vec2<f32>(0.30, 1.25);
// Froth told to gathers and parts, so many patches a metre, by how much: even, it is marble.
const GATHERS_AT: f32 = 2.4;
const GATHERED: f32 = 3.4;
const GATHERS: vec2<f32> = vec2<f32>(0.25, 2.0);
// Metres of it over what stands in it that are clear: cut off at its mesh, someone is in tiles.
const TORRENT_CLEARS: f32 = 0.075;
// And so where it is told to break on who wades in it, and how much denser its froth is there.
const TORRENT_BREAKS: f32 = 0.36;
const BREAKS_FOAM: f32 = 0.5;
// Froth on what stands in a torrent: the least of it, how many times a wall's as wide, how dense.
const LAPS_LEAST: f32 = 0.7;
const LAPS_WIDE: f32 = 2.8;
const LAPS_FOAM: f32 = 2.4;
const LAPS_SEEN: f32 = 0.5;
const LAPS_BITES: f32 = 0.045;
const LAPS_CORNER: f32 = 0.14;
// Froth frays as it turns from the eye, where its face is as curved (1/m) as an outline's is.
const TORRENT_FRAYS: f32 = 0.42;
const TORRENT_ROUND: vec2<f32> = vec2<f32>(2.0, 9.0);
// A sea's froth is streaked with water, darker and thinner there: all one white, it is cotton wool.
const STREAKS: f32 = 5.0;
const STREAKED: vec2<f32> = vec2<f32>(0.34, 0.62);
const STREAKS_DARK: f32 = 0.45;
const STREAKS_THIN: f32 = 0.55;
// Metres off between which its lumps come to be lit as one, and how much of their lean is kept.
const LUMPED: vec2<f32> = vec2<f32>(60.0, 190.0);
const LUMPED_LEANS: f32 = 0.4;
// It is torn as finely however far off: so many pixels a tear, so much of the way in for one up.
const TATTERS_PX: f32 = 8.0;
const TATTERS_IN: f32 = 0.16;
// Metres a pixel from which it is so, and by which it is so whole.
const TATTERS_FROM: vec2<f32> = vec2<f32>(0.0015, 0.0060);
const TATTERED: vec2<f32> = vec2<f32>(0.43, 0.65);
const TATTERS_DARK: f32 = 0.22;
const TATTERS_COVER: f32 = 0.95;
const TATTERS_LEAN: f32 = 2.4;

fn laid(p: vec3<f32>, k: u32) -> vec2<f32> {
    if (k == 0u) { return p.zy; }
    return select(p.xy, p.xz, k == 1u);
}
fn stood(p: vec2<f32>, k: u32) -> vec3<f32> {
    if (k == 0u) { return vec3<f32>(0.0, p.y, p.x); }
    return select(vec3<f32>(p.x, p.y, 0.0), vec3<f32>(p.x, 0.0, p.y), k == 1u);
}

// About nought: how much of a strand lies there, by its noise evened out along the way it goes.
fn strand_at(q: vec2<f32>, along: vec2<f32>) -> f32 {
    var sum = 0.0;
    for (var j = 0; j < STRAND_TAPS; j = j + 1) {
        let p = (q + along * (f32(j) - 0.5 * f32(STRAND_TAPS - 1))) * STRANDS_AT;
        sum += 0.7 * cloud_noise(p) + 0.3 * cloud_noise(p * 2.3 + 7.1);
    }
    return sum / f32(STRAND_TAPS) - 0.5;
}

fn tatter(q: vec2<f32>, between: f32) -> f32 {
    let finer = 0.55 * cloud_noise(q) + 0.45 * cloud_noise(q * 2.13 + 5.7);
    let coarser = 0.55 * cloud_noise(q * 0.5) + 0.45 * cloud_noise(q * 1.065 + 5.7);
    return mix(finer, coarser, between);
}

// x how whole a sea's froth is there, yz its lean across the view and up it; laid flat it is silk.
fn tatters(p0: vec3<f32>, p1: vec3<f32>, w0: f32, w1: f32, pixel: f32) -> vec3<f32> {
    let right = vec3<f32>(g.view[0][0], g.view[1][0], g.view[2][0]);
    let up = vec3<f32>(0.0, 1.0, 0.0) + TATTERS_IN * normalize(vec3<f32>(right.z, 0.0, -right.x));
    let size = log2(max(pixel * TATTERS_PX, 1e-4));
    let between = fract(size);
    let often = exp2(-floor(size));
    let q0 = vec2<f32>(dot(p0, right), dot(p0, up)) * often;
    let q1 = vec2<f32>(dot(p1, right), dot(p1, up)) * often;
    // Two pictures of one evened out are flat: as uneven half way between as at either.
    let sharp = 1.0 / sqrt(w0 * w0 + w1 * w1);
    let e = vec2<f32>(0.3, 0.0);
    let here = (tatter(q0, between) - 0.5) * w0 + (tatter(q1, between) - 0.5) * w1;
    let beside = (tatter(q0 + e, between) - 0.5) * w0 + (tatter(q1 + e, between) - 0.5) * w1;
    let over = (tatter(q0 + e.yx, between) - 0.5) * w0 + (tatter(q1 + e.yx, between) - 0.5) * w1;
    return vec3<f32>(0.5 + here * sharp, vec2<f32>(beside - here, over - here) * (sharp / e.x));
}

// About nought: whether a torrent's froth is gathered there or has parted, patch by patch.
fn gathering(q0: vec2<f32>, q1: vec2<f32>, w0: f32, w1: f32) -> f32 {
    let great = (cloud_noise(q0 * GATHERS_AT) - 0.5) * w0 + (cloud_noise(q1 * GATHERS_AT) - 0.5) * w1;
    let small = (cloud_noise(q0 * GATHERS_AT * 2.9) - 0.5) * w0 + (cloud_noise(q1 * GATHERS_AT * 2.9) - 0.5) * w1;
    return (0.62 * great + 0.38 * small) / sqrt(w0 * w0 + w1 * w1);
}

fn torrent_face(i: VsOut, geo: vec3<f32>, foot_m: f32) -> Face {
    let t = g.clock.x;
    // A sea's picture is a room's, so many times as large and as slow as so much water is.
    let grows = max(mat.see_flow.y, 1.0);
    let period = TORRENT_PERIOD * sqrt(grows);
    let foot = foot_m / grows;
    let at = i.world / grows;
    let goes = i.tangent.xyz * (i.tangent.w / grows);
    let to_eye = g.camera_pos.xyz - i.world;
    let off = max(length(to_eye), 1e-3);
    let near = 1.0 - smoothstep(TORRENT_OPENS.x, TORRENT_OPENS.y, off / grows);
    let thin = 1.0 - smoothstep(TORRENT_THIN.x, TORRENT_THIN.y, i.uv1.x);
    let opens = max(near * mix(TORRENT_OPEN.x, TORRENT_OPEN.y, thin), TORRENT_SHEET * thin);
    // Broken on who wades in it, it is white: seen through, it is a statue of them in glass.
    let breaks = select(i.uv1.y, 0.0, grows > 1.5);
    let amount = max(max(clamp(i.uv.x, 0.0, 1.0) * (1.0 - opens), lapped), breaks);
    let beaten = clamp(i.uv.y, 0.0, 1.0);
    let laps = two_laps(t / period);
    let phase0 = laps.x;
    let phase1 = laps.y;
    let w0 = laps.z;
    let w1 = 1.0 - w0;
    let c0 = at - goes * (phase0 * period);
    let c1 = at - goes * (phase1 * period) + vec3<f32>(31.7, 11.3, 5.9);
    let drawn = goes * FIELD_DRAWN;
    let steep = mix(TORRENT_STEEP.x, TORRENT_STEEP.y, beaten);
    let turned = pow(abs(geo), vec3<f32>(6.0));
    var all = 0.0;
    var foam = vec2<f32>(0.0);
    var rise = vec3<f32>(0.0);
    var lean = vec3<f32>(0.0);
    var lost = 0.0;
    var streaks = 0.0;
    var drifts = 0.0;
    var grains = 0.0;
    var lace = 0.0;
    let fine = select(0.0, 1.0 - smoothstep(STRANDS_FAR.x, STRANDS_FAR.y, foot_m), grows < 1.5);
    let tears = select(0.0, thin * smoothstep(TEARS.x, TEARS.y, beaten), grows < 1.5);
    for (var k = 0u; k < 3u; k = k + 1u) {
        let share = turned[k] / (turned.x + turned.y + turned.z);
        if (share < TORRENT_LEAST) { continue; }
        all += share;
        pixel_x = laid(world_x / grows, k);
        pixel_y = laid(world_y / grows, k);
        let q0 = laid(c0, k);
        let q1 = laid(c1, k);
        let r0 = water_ripples(q0, t, TORRENT_LONGEST, steep, RIPPLE_SOFTER, foot);
        let r1 = water_ripples(q1, t, TORRENT_LONGEST, steep, RIPPLE_SOFTER, foot);
        lean += stood(r0.slope * w0 + r1.slope * w1, k) * share;
        lost += (r0.lost * w0 + r1.lost * w1) * share;
        if (tears > 0.0) {
            let h0 = 0.6 * cloud_noise(q0 * LACE_FINE) + 0.4 * cloud_noise(q0 * LACE_FINE * 3.1);
            let h1 = 0.6 * cloud_noise(q1 * LACE_FINE) + 0.4 * cloud_noise(q1 * LACE_FINE * 3.1);
            lace += (h0 * w0 + h1 * w1) * share;
        }
        if (amount > 0.02 && fine > 0.0) {
            let along = laid(i.tangent.xyz, k) * (STRANDS_LONG * saturate(i.tangent.w / STRANDS_PACE));
            let sharp = 1.0 / sqrt(w0 * w0 + w1 * w1);
            grains += (strand_at(q0, along) * w0 + strand_at(q1, along) * w1) * sharp * share;
        }
        if (amount > 0.02) {
            pixel_x *= TORRENT_FINER;
            pixel_y *= TORRENT_FINER;
            let f0 = q0 * TORRENT_FINER;
            let f1 = q1 * TORRENT_FINER;
            let by = laid(drawn, k);
            var gathers = 0.72 + 0.6 * (cloud_noise(q0 / FIELD_PATCH) * w0 + cloud_noise(q1 / FIELD_PATCH) * w1);
            if (mat.see_flow.w > 0.0) {
                let parted = clamp(1.0 + GATHERED * gathering(q0, q1, w0, w1), GATHERS.x, GATHERS.y);
                gathers = mix(gathers, parted, mat.see_flow.w * (1.0 - breaks));
            }
            let dense = amount * gathers + BREAKS_FOAM * breaks;
            let here = foam_climbs(f0, f1, w0, w1, by, dense);
            foam += vec2<f32>(here.x, bubbles_at(f0, f1, w0, w1)) * share;
            rise += stood(here.yz, k) * share;
            let broad = cloud_noise(q0 * TORRENT_DRIFTS) * w0 + cloud_noise(q1 * TORRENT_DRIFTS) * w1;
            let small_air = cloud_noise(q0 * TORRENT_DRIFTS * 3.3) * w0 + cloud_noise(q1 * TORRENT_DRIFTS * 3.3) * w1;
            drifts += (0.62 * broad + 0.38 * small_air) * share;
            if (grows > 1.5) {
                // Drawn long down a heap's sides, as what runs off it is.
                let long = select(vec2<f32>(STREAKS, 0.4 * STREAKS), vec2<f32>(STREAKS), k == 1u);
                let great = cloud_noise(q0 * long) * w0 + cloud_noise(q1 * long) * w1;
                let small = cloud_noise(q0 * long * 2.7) * w0 + cloud_noise(q1 * long * 2.7) * w1;
                streaks += (0.6 * great + 0.4 * small) * share;
            }
        }
    }
    // In the room and not on the water: two pictures of one that barely goes would flicker by turns.
    let stirs = mat.see_flow.z * geo.y * (1.0 - smoothstep(STIRS_LOST.x, STIRS_LOST.y, i.tangent.w));
    if (stirs > 0.0) {
        let runs = water_ripples(at.xz, t, STIRS_LONGEST, 0.5 * stirs, RIPPLE_SOFTER, foot);
        let torn = torn_ripples(at.xz, t, STIRS_LONGEST, stirs, foot);
        let slope = runs.slope + torn.slope;
        lean += vec3<f32>(slope.x, 0.0, slope.y) * all;
        lost += (runs.lost + torn.lost) * all;
    }
    var f: Face;
    f.n = normalize(geo - lean / all);
    f.keep = 1.0;
    f.tone = 1.0;
    f.lost = lost / all + TORRENT_LOST * beaten;
    if (amount > 0.02) {
        let here = foam.x / all + STRANDS_FOAM * fine * clamp(grains / all * 3.0, -1.0, 1.0);
        let far = clamp(foot * 10.0 - 0.25, 0.0, 1.0);
        let lies = foam_lies(here, foam.y / all, 1.0);
        let shade = 1.0 - TORRENT_DARK * smoothstep(TORRENT_HOLLOW.x, TORRENT_HOLLOW.y, i.uv1.x);
        f.white = mix(lies.x, FAR_COVERS * amount * sqrt(amount), far);
        f.tone = mix(lies.y, 0.85, far) * shade;
        f.tone *= mix(1.0, mix(STRANDS_TONE.x, STRANDS_TONE.y, smoothstep(-0.2, 0.24, grains / all)), fine);
        let drifted = mix(TORRENT_DRIFTED.x, TORRENT_DRIFTED.y, smoothstep(0.34, 0.66, drifts / all));
        f.milk = TORRENT_MILK * smoothstep(0.05, 0.60, amount) * shade * mix(drifted, 1.0, far);
        f.bump = -rise * (TORRENT_RELIEF / FIELD_BUMP * (1.0 - far) / all);
        f.soft = TORRENT_SOFT * f.white;
        if (grows > 1.5) {
            let lumped = smoothstep(LUMPED.x, LUMPED.y, off);
            let airy = mix(smoothstep(STREAKED.x, STREAKED.y, streaks / all), 0.8, lumped);
            f.tone *= mix(STREAKS_DARK, 1.0, airy);
            f.white *= mix(STREAKS_THIN, 1.0, airy);
            f.n = normalize(mix(f.n, vec3<f32>(0.0, 1.0, 0.0), (1.0 - LUMPED_LEANS) * lumped * f.white));
            let right = vec3<f32>(g.view[0][0], g.view[1][0], g.view[2][0]);
            let pixel = max(abs(dot(world_x, right)), 1e-4);
            let torn_so = smoothstep(TATTERS_FROM.x, TATTERS_FROM.y, pixel);
            if (torn_so > 0.0) {
                let torn = tatters(c0 * grows, c1 * grows, w0, w1, pixel);
                let whole = smoothstep(TATTERED.x, TATTERED.y, torn.x + 0.22 * (amount - 0.62));
                f.tone *= mix(1.0, mix(TATTERS_DARK, 1.15, whole), torn_so);
                // Dark between, not open: what lies within it is as pale, for the sea to mirror.
                f.white = mix(f.white, max(f.white, TATTERS_COVER * smoothstep(0.2, 0.5, amount)), torn_so * (1.0 - whole));
                f.bump -= (right * torn.y + vec3<f32>(0.0, torn.z, 0.0)) * (TATTERS_LEAN * torn_so);
            }
        }
        // A sea's heaps are thick to their edges: frayed as a sheet is, each is ringed in black.
        if (grows < 1.5) {
            let faces = abs(dot(to_eye / off, geo));
            let holds = smoothstep(0.0, 0.5 * TORRENT_FRAYS, faces - TORRENT_FRAYS * clamp(0.55 - here, 0.0, 1.0));
            f.keep = mix(1.0, holds, smoothstep(TORRENT_ROUND.x, TORRENT_ROUND.y, curved) * smoothstep(0.15, 0.6, amount));
        }
    }
    if (tears > 0.0) {
        f.keep *= mix(1.0, smoothstep(LACE.x, LACE.y, lace / all), tears * (1.0 - lapped));
    }
    if (grows > 1.5) { f.keep *= 1.0 - i.uv1.y; }
    return f;
}

fn shoaling(depth: f32, dist: f32) -> f32 {
    return smoothstep(SHOAL_FROM.x, SHOAL_FROM.y, depth) * (1.0 - smoothstep(DEEP_FROM.x, DEEP_FROM.y, depth)) * smoothstep(SHOAL_NEAR.x, SHOAL_NEAR.y, dist);
}

// Still water's ripples run on the world's level, as they always have.
fn water_face(i: VsOut, geo: vec3<f32>, foot: f32, side: f32) -> Face {
    let shape = mat.see_shape;
    let kind = mat.see_flow.x;
    let t = g.clock.x;
    if (flows_whole()) { return torrent_face(i, geo, foot); }
    var f: Face;
    f.white = 0.0;
    f.keep = 1.0;
    f.tone = 1.0;
    f.milk = 0.0;
    f.bump = vec3<f32>(0.0);
    f.ringed = 1.0;
    if (kind < 0.5) {
        let rip = water_ripples(i.world.xz, t, shape.z, shape.y, RIPPLE_SOFTER, foot);
        f.n = normalize(geo + vec3<f32>(-rip.slope.x, 0.0, -rip.slope.y));
        f.lost = rip.lost;
        // Still water foams too where a body beats it.
        let churn = CHURN_FOAM * water_churn(i.world);
        if (churn > 0.01) {
            let q1 = i.world.xz + vec2<f32>(31.7, 11.3);
            let lies = foam_lies(field_foam(i.world.xz, q1, 0.5, 0.5, vec2<f32>(0.0), churn), bubbles_at(i.world.xz, q1, 0.5, 0.5), 1.0);
            f.white = lies.x;
            f.tone = lies.y;
        }
        return f;
    }
    let sheet = kind > 1.5 && kind < 2.5;
    let field = flows_as_field();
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
        if (i.uv.y >= 2.0 && mat.see_flow.w < 0.5) {
            // A step's fall carries the way across it: read off its lumps, its strands would coil.
            across = i.tangent.xyz;
            along = normalize(cross(geo, across));
            along *= select(1.0, -1.0, along.y > 0.0);
        }
        flow = vec2<f32>(0.0, speed);
    } else {
        let level = vec2<f32>(i.tangent.x, i.tangent.z);
        let l = length(level);
        flow = select(vec2<f32>(0.0), level / max(l, 1e-6) * speed, l > 1e-4);
    }
    let p = vec2<f32>(dot(i.world, across), dot(i.world, along));

    if (sheet && mat.see_flow.w > 0.5) { return thrown_face(i, geo, across * side, along); }
    if (sheet) {
        // A stair's falls are told apart by the twos in their v, or each repeats the last.
        let one = floor(i.uv.y * 0.5);
        let down = i.uv.y - 2.0 * one;
        // Water flung out of a side: round, so no place in the world tells how far across it a point is.
        let flung = i.uv1.x * FLUNG_MOST;
        let body = flung > 0.0;
        let fast = max(speed, flung);
        let by = select(p.x, i.uv1.y * FLUNG_ROUND, body);
        let fell = t - speed / 9.81 + 0.37 * one;
        let strands = fall_strands(by, fell, foot);
        let step = max(0.006, foot);
        let lean = fall_strands(by + step, fell, foot) - strands;
        var here = strands;
        if (body) {
            // Broken into clots that ride down it: strands whole from hole to floor are combed hair.
            let ridden = vec2<f32>(by, fell * flung);
            let clots = 0.6 * cloud_noise(ridden * vec2<f32>(4.5, 2.2)) + 0.4 * cloud_noise(ridden * vec2<f32>(12.0, 6.0));
            here = clamp(mix(strands, 0.5 + 1.6 * (clots - 0.5), FLUNG_CLOTS), 0.0, 1.0);
        }
        f.n = normalize(geo - across * (lean * FALL_RELIEF / step));
        let torn = smoothstep(FALL_WHOLE, FALL_RAGS, fast);
        let hole = mix(-0.4, FALL_TORN, torn);
        let edge = min(i.uv.x, 1.0 - i.uv.x);
        let strand = smoothstep(hole - FALL_SOFT, hole + FALL_SOFT, here);
        f.keep = mix(strand, 1.0, FALL_VEIL);
        if (body) {
            // Its outline is rags and spray wherever it turns from the eye, never one clean curve.
            let turned = flung_turned(i);
            f.keep *= smoothstep(0.0, FLUNG_SOFT, turned - FLUNG_RAGS * (1.0 - here));
            f.keep *= smoothstep(0.0, FLUNG_MOUTH, sqrt(down) - FLUNG_MOUTH * (1.0 - here));
        } else {
            f.keep *= smoothstep(0.0, 0.2, edge - 0.12 * (1.0 - here) * (0.3 + torn));
            // Its lip runs out of the water over it, and its foot breaks up in what it lands in.
            f.keep *= smoothstep(0.0, 0.1, down + 0.06 * (here - 0.5));
        }
        // Metres left to fall: by its share of the height, a tall one's rags end in the air.
        let rags = select(speed * speed / 19.62 / max(down, 0.05) * (1.0 - down), 1.0 - down, body);
        // A step's fall strikes wood just under it, and is whole to its foot.
        let left = select(rags, 1.5 * FALL_ENDS + rags, one > 0.0);
        let frays = cloud_noise(vec2<f32>(by * 2.6, t * 0.7)) * 1.1 + cloud_noise(vec2<f32>(by * 11.0, t * 1.9)) * 0.7;
        f.keep *= smoothstep(0.0, FALL_ENDS, left - FALL_ENDS * (frays - 0.5 * here));
        let amount = clamp(0.3 + 0.6 * fast / max(mat.see_flow.y, 0.1), 0.0, 1.0);
        // Glassy off its lip, and white once it has fallen some.
        f.white = FALL_WHITE * smoothstep(FALL_WHOLE, FALL_WHITENS, fast + 0.8 * (here - 0.5)) * max(smoothstep(0.9 - amount, 1.5 - amount, here), FALL_BODY * amount * smoothstep(0.1, 0.45, here));
        // Thick as it is, green water shows between the strands it whitens in on its way.
        if (body) { f.white *= smoothstep(FLUNG_GREEN, FLUNG_GREEN + 0.4, here + 0.45 * sqrt(down)); }
        f.white = max(f.white, FALL_WHITE * amount * (1.0 - smoothstep(FALL_ENDS, 4.0 * FALL_ENDS, left)) * smoothstep(0.15, 0.6, here) * smoothstep(0.35, 0.9, frays));
        f.tone = mix(0.45, 1.0, smoothstep(0.2, 0.85, here));
        f.lost = 0.01 * torn;
        return f;
    }

    let carried = flow * min(1.0, FLOW_CARRIED_MOST / max(length(flow), 1e-4)) * select(1.0, FROTH_CARRIED, froth);
    let period = select(FLOW_PERIOD, FIELD_PERIOD, field || froth);
    let laps = two_laps(t / period);
    let phase0 = laps.x;
    let phase1 = laps.y;
    let w0 = laps.z;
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
    var own = Ripple(vec3<f32>(0.0), 0.0, 0.0, 0.0, vec3<f32>(0.0));
    if (field) { own = ripple_seen(i.world, foot); }
    var slope = vec2<f32>(0.0);
    if (own.holds < 1.0) {
        let r0 = water_ripples(q0, t, len, steep, softer, foot);
        let r1 = water_ripples(q1, t, len, steep, softer, foot);
        slope = (r0.slope * w0 + r1.slope * w1) * (1.0 - own.holds);
        f.lost = (r0.lost * w0 + r1.lost * w1) * (1.0 - own.holds);
    }
    f.lost += own.lost * own.holds;
    if (field) {
        // Small ripples in drifting patches: without them still water is a pane of plastic.
        let patches = smoothstep(0.25, 0.75, cloud_noise(p * 0.8 + vec2<f32>(t * 0.11, -t * 0.07)));
        let fast = smoothstep(STREAKS_FROM, STREAKS_FULL, speed);

        // Fast water is broken small: less of the broad swell, more of the fine, nothing mirrored whole.
        slope *= 1.0 - FAST_FLATTER * fast;
        let finer = mix(1.0, RIPPLE_FINER, own.holds);
        // Beaten water is rough all over: without it, waves near the eye are poured glass.
        let rough = 1.0 + own.holds * (RIPPLE_ROUGH + RIPPLE_ROUGHER * clamp(i.uv.y, 0.0, 1.0));
        let short = len * FINE_LENGTH * finer;
        let shoals = own.holds * shoaling(i.uv1.y * RIPPLE_DEEP, distance(g.camera_pos.xyz, i.world));
        let deeply = own.holds * smoothstep(DEEP_FROM.x, DEEP_FROM.y, i.uv1.y * RIPPLE_DEEP);
        let torn = own.holds * max(fast, smoothstep(TORN_BEATEN.x, TORN_BEATEN.y, i.uv.y));
        let by_eye = torn * (1.0 - smoothstep(NEAR_SHEEN_TO.x, NEAR_SHEEN_TO.y, distance(g.camera_pos.xyz, i.world)));
        let high = 0.25 + patches + (FAST_FINER + DEEP_FINER * deeply + SHOAL_FINER * shoals) * fast;
        let steeply = finer * rough * FINE_STEEP * max(high, by_eye * (TORN_LEAST.x + TORN_LEAST.y * patches));
        var fine = Ripples(vec2<f32>(0.0), 0.0);
        if (torn < 1.0) { fine = water_ripples(wandered(p, t, short), t, short, steeply, FINE_SOFTER, foot); }
        if (torn > 0.0) {
            let own_way = torn_ripples(q0, t, short, steeply, foot);
            fine = Ripples(mix(fine.slope, own_way.slope, torn), mix(fine.lost, own_way.lost, torn));
        }
        slope += fine.slope;
        f.lost += fine.lost + (FAST_LOST + DEEP_LOST * (deeply + shoals)) * fast;
        f.steady = FAST_STEADY * fast;
        if (fast > 0.01) {
            let way = flow / max(speed, 1e-4);
            let ways = way * way;
            let seen = 1.0 - smoothstep(0.2, 0.5, foot * STREAK_ACROSS);
            slope += (streaks(q0, ways) * w0 + streaks(q1, ways) * w1) * (STREAK_HIGH * fast * seen);
            f.lost += STREAK_LOST * fast * (1.0 - seen);
        }
        // Water standing steep is broken water: it mirrors nothing sharply.
        f.lost += FIELD_LEANS_LOST * smoothstep(0.12, 0.5, length(geo.xz) / max(geo.y, 0.2));
    }
    f.n = normalize(geo - across * slope.x - along * slope.y - own.lean * own.holds);
    f.ringed = 1.0 - own.holds;
    f.wave = normalize(geo - own.lean * own.holds);

    if (field) {
        var amount = 0.0;
        if (own.holds < 1.0) { amount = max(i.uv.x * smoothstep(FOAM_LEAST.x, FOAM_LEAST.y, i.uv.x), CHURN_FOAM * water_churn(i.world)); }
        if (amount > 0.01) {
            let drawn = carried * FIELD_DRAWN;
            let shift = vec2<f32>(31.7, 11.3);
            let q2 = q1 + shift;
            let core = FOAM_CORE * smoothstep(0.5, 0.85, amount);
            let here = field_foam(q0, q2, w0, w1, drawn, amount) + core;
            let dx = vec2<f32>(FIELD_BUMP, 0.0);
            let ax = field_foam(q0 + dx, q2 + dx, w0, w1, drawn, amount) + core;
            let az = field_foam(q0 + dx.yx, q2 + dx.yx, w0, w1, drawn, amount) + core;
            let far = clamp(foot * 10.0 - 0.25, 0.0, 1.0);
            let lies = foam_lies(here, bubbles_at(q0, q2, w0, w1), foam_body(i));
            f.white = mix(lies.x, far_foam(q0, q2, w0, w1, amount), far);
            f.tone = mix(lies.y, 0.85, far);
            let v =normalize(g.camera_pos.xyz - i.world);
            let under = v.xz / max(v.y, 0.35) * MILK_DEEP;
            f.milk = field_milk(q0 - under, amount, foot) * w0 + field_milk(q1 + shift - under, amount, foot) * w1;
            let rise = smoothstep(-0.2, 0.1, here) * vec2<f32>(ax - here, az - here) * (FIELD_RELIEF / FIELD_BUMP * (1.0 - far));
            f.bump = -across * rise.x - along * rise.y;
        }
        if (own.holds > 0.0) {
            let lace = lace_carried(own, i.world, foot, foam_body(i), saturate(i.uv.y - 1.0));
            f.white = mix(f.white, lace.white, own.holds);
            f.tone = mix(f.tone, lace.tone, own.holds);
            f.milk = mix(f.milk, lace.milk, own.holds);
            f.bump = mix(f.bump, lace.bump, own.holds);
        }
        // Thin water that rushes is beaten white to its floor: calm, as thin, it is clear.
        let races = smoothstep(RACES.x, RACES.y, speed) * smoothstep(RACES_BEATEN.x, RACES_BEATEN.y, i.uv.y);
        let shoal = mix(AIR_DEEP, AIR_RACES, races);
        let deep = smoothstep(shoal.x, shoal.y, i.uv1.y * RIPPLE_DEEP);
        // A slow pocket beside a torrent is full of its air: by its own pace alone it is glass.
        let holds_air = max(smoothstep(AIR_FAST.x, AIR_FAST.y, speed), smoothstep(AIR_KEPT.x, AIR_KEPT.y, i.uv.y));
        // Its foam as the mesh has it, smooth: by the foam's picture it has holes, as smoke has.
        f.air = deep * smoothstep(AIR_BEATEN.x, AIR_BEATEN.y, i.uv.y) * holds_air * mix(AIR_BARE, 1.0, saturate(i.uv.x));
        if (f.air > 0.0) {
            let drifts = cloud_noise(q0 / AIR_DRIFTS) * w0 + cloud_noise(q1 / AIR_DRIFTS) * w1;
            f.air *= mix(1.0 - AIR_UNEVEN, 1.0 + AIR_UNEVEN, smoothstep(0.25, 0.75, drifts));
            let to_eye = g.camera_pos.xyz - i.world;
            let dist = length(to_eye);
            if (dist < AIR_FAR.y && abs(dot(geo, to_eye)) < AIR_LOW.y * dist) {
                f.glints = broken_glints(q0, t, foot) * w0 + broken_glints(q1, t, foot) * w1;
            }
        }
        return f;
    }

    if (froth) {
        let out = select(0.0, length(i.uv - vec2<f32>(0.5)) * 2.0, mat.see_flow.w > 0.5);
        let amount = mix(FROTH_MOST, FROTH_RIM, smoothstep(0.1, 1.0, out));
        let q2 = q1 + vec2<f32>(31.7, 11.3);
        let lies = foam_lies(field_foam(q0, q2, w0, w1, vec2<f32>(0.0), amount), bubbles_at(q0, q2, w0, w1), 1.0);
        f.white = lies.x;
        f.tone = lies.y;
        f.keep = 1.0 - smoothstep(0.6, 1.0, out + 0.5 * (cloud_noise(p / FROTH_RAGGED) - 0.5) * out);
        return f;
    }
    let run = select(0.0, clamp(0.5 * speed / max(mat.see_flow.y, 1e-3), 0.0, FOAM_MOST), mat.see_flow.y > 0.0);
    let amount = max(run, CHURN_FOAM * water_churn(i.world));
    if (amount > 0.01) {
        let drawn = carried * FIELD_DRAWN;
        let q2 = q1 + vec2<f32>(31.7, 11.3);
        let lies = foam_lies(field_foam(q0, q2, w0, w1, drawn, amount), bubbles_at(q0, q2, w0, w1), 1.0);
        let far = clamp(foot * 10.0 - 0.25, 0.0, 1.0);
        f.white = mix(lies.x, amount * amount * 0.6, far);
        f.tone = mix(lies.y, 0.85, far);
    }
    return f;
}

// Froth alone over other water (`Flow::Froth`): its whitewater lit, blended over what is drawn.
fn froth_out(i: VsOut, face: Face) -> vec4<f32> {
    let geo = normalize(i.normal);
    let v = normalize(g.camera_pos.xyz - i.world);
    // Flat on its water, edge-on it is but a line, drawn over the waves before it.
    let cover = clamp(face.white * face.keep, 0.0, 1.0) * smoothstep(0.03, 0.12, abs(dot(v, geo)));
    if (cover <= 0.002) { discard; }
    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    let sun = clear_sun(i.world, geo, i.view_z);
    let l = normalize(g.sun_dir.xyz);
    let room = clear_room(i, geo, reflect(-v, face.n), inside);
    let falling = mix(sh_irradiance(geo) * sky, room.irr, room.w) / PI + g.sun_color.rgb * max(dot(geo, l), 0.0) * sun / PI;
    let white = WHITEWATER * face.tone;
    var lit = white * falling;
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, face.n, geo, v, vec3<f32>(WATER_F0), white, 0.9, i.layers);
    lit += mat.emissive.rgb;
    let fog = fog_lit(i.world, sky);
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a;
    return vec4<f32>(min(own * pre_exposure(), vec3<f32>(60000.0)) * cover, cover);
}

// How near a look on to `to` passes somebody's limbs, 0 to 1: soft, or foam has their outline cut.
fn somebody_seen(at: vec3<f32>, to: vec3<f32>) -> f32 {
    let look = to - at;
    let far = max(length(look), 1e-4);
    let way = look / far;
    var there = 0.0;
    for (var b = 0u; b < u32(lgrid.origin.z); b = b + 1u) {
        let first = u32(lgrid.origin.w) + b * (BODY_LIMBS + 1u);
        let ball = shadow_slots[first].rot0;
        let along = clamp(dot(ball.xyz - at, way), 0.0, far);
        if (distance(at + way * along, ball.xyz) > ball.w + BODY_SOFT || !water_body_near(ball.xyz, BODY_SPAN)) { continue; }
        for (var k = 1u; k <= BODY_LIMBS; k = k + 1u) {
            let limb = shadow_slots[first + k];
            let off = passes(at, way, far + BODY_SOFT, limb.rot0.xyz, limb.rot1.xyz).y - limb.rot0.w;
            there = max(there, 1.0 - smoothstep(0.0, BODY_SOFT, off));
        }
    }
    return there;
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

// The sea's light up through a pocket's water: the net under.wgsl draws, bent as the face bends it.
fn risen(world: vec3<f32>, refracted: vec3<f32>) -> f32 {
    let t = g.clock.x;
    let p = (world.xz + refracted.xz / max(-refracted.y, 0.3) * RISEN_DEEP) / RISEN_NET;
    let warp = vec2<f32>(cloud_noise(p * 1.7 + t * 0.31), cloud_noise(p * 1.7 + vec2<f32>(5.2, 1.3) - t * 0.27));
    let a = cloud_noise(p + warp * 0.9 + vec2<f32>(t * 0.43, -t * 0.21));
    let b = cloud_noise(p * 1.31 - warp * 0.8 + vec2<f32>(17.0 - t * 0.33, 17.0 + t * 0.37));
    let threads = (1.0 - abs(2.0 * a - 1.0)) * (1.0 - abs(2.0 * b - 1.0));
    return RISEN_LEAST + RISEN_MORE * threads * threads * threads;
}

// How far back along a floor the field's front is torn there, about 0 to 1.5.
fn field_torn(at: vec2<f32>) -> f32 {
    return 1.35 * cloud_noise(at / (FIELD_RAGGED * 1.6)) + 0.12 * cloud_noise(at / (FIELD_RAGGED * 0.3));
}

// A running front's: round tongues, as a wave leaves on a beach, and how round the bays between.
const LOBES_MEET: f32 = 0.04;
fn field_lobes(at: vec2<f32>) -> f32 {
    let a = abs(2.0 * cloud_noise(at / 0.34 + vec2<f32>(0.0, g.clock.x * 0.4)) - 1.0);
    let b = abs(2.0 * cloud_noise(at / 0.13 + vec2<f32>(4.1, g.clock.x * 0.7)) - 1.0);
    // Rounded where two lobes meet: a root's crease there bites a spike into the edge.
    return 1.3 - 1.1 * sqrt(sqrt(a * a + LOBES_MEET)) - 0.3 * sqrt(sqrt(b * b + LOBES_MEET));
}

// xyz the way out of the wall, leg or post the water meets here, w 1 at it to 0 TOUCH metres off.
fn water_touch(world: vec3<f32>, uv: vec2<f32>, straight: vec4<f32>, field: bool, foot: f32) -> vec4<f32> {
    let none = vec4<f32>(0.0);
    if (!field || straight.w < 0.5 || distance(world, straight.xyz) > TOUCH_SEEN) { return none; }
    let east = scene_at(uv + vec2<f32>(g.screen.z, 0.0)).xyz - straight.xyz;
    let west = straight.xyz - scene_at(uv - vec2<f32>(g.screen.z, 0.0)).xyz;
    let south = scene_at(uv + vec2<f32>(0.0, g.screen.w)).xyz - straight.xyz;
    let north = straight.xyz - scene_at(uv - vec2<f32>(0.0, g.screen.w)).xyz;
    // The nearer neighbour each way, or a silhouette's leap passes for a wall; none off the frame.
    let last = vec2<f32>(1.0) - g.screen.zw;
    let x = select(west, east, uv.x < g.screen.z || (uv.x < last.x && dot(east, east) < dot(west, west)));
    let y = select(north, south, uv.y < g.screen.w || (uv.y < last.y && dot(south, south) < dot(north, north)));
    var out = cross(x, y);
    out = out / max(length(out), 1e-9);
    out *= select(-1.0, 1.0, dot(out, g.camera_pos.xyz - straight.xyz) > 0.0);
    let stands = 1.0 - smoothstep(0.5, 0.8, abs(out.y));
    let laps = 0.55 + 0.9 * cloud_noise(world.xz * 9.0 + vec2<f32>(g.clock.x * 0.35, -g.clock.x * 0.2));
    let off = max(dot(world - straight.xyz, out), 0.0);
    // More here than there along the wall: else a ruled line.
    let some = 0.4 + 0.6 * smoothstep(0.3, 0.7, cloud_noise(world.xz * 1.7 + vec2<f32>(-g.clock.x * 0.16, g.clock.x * 0.12)));
    // A line, never a band: a pixel and a half wide at the least, and the fainter for it.
    let wide = max(TOUCH * laps, 1.5 * foot);
    let seen = max(min(TOUCH / (1.5 * foot), 1.0), TOUCH_FAR);
    let near = saturate(1.0 - off / wide);
    return vec4<f32>(out, stands * some * seen * near * near);
}

// How hard her water beats on what it runs by there, 0 to 1.
fn wall_beaten(i: VsOut) -> f32 {
    return smoothstep(0.4, 0.85, i.uv.y) * smoothstep(0.8, 2.0, i.tangent.w) * smoothstep(0.25, 0.48, i.uv1.y * RIPPLE_DEEP);
}

// A room's torrent, on whatever stands in it, walls and people: by its foam, or by its pace alone.
fn torrent_beaten(i: VsOut) -> f32 {
    return step(mat.see_flow.y, 1.5) * max(smoothstep(0.1, 0.5, i.uv.y), smoothstep(0.35, 1.3, i.tangent.w));
}

// Froth against a wall `off` metres away, 0 to 1: in patches, as white all along it is a slab.
fn wall_laps(world: vec3<f32>, off: f32, whole: f32) -> f32 {
    let t = g.clock.x;
    let some = max(smoothstep(0.35, 0.65, cloud_noise(world.xz * 1.6 + vec2<f32>(-0.5 * t, 0.4 * t))), whole);
    let ragged = cloud_noise(world.xz * 8.0 + vec2<f32>(1.1 * t, 3.7 - 0.9 * t));
    let frayed = cloud_noise(world.xz * 27.0 + vec2<f32>(5.9 - 2.3 * t, 2.1 * t));
    let wide = WALL_LAPS * some * max(1.6 * ragged + 0.9 * frayed - 0.55, 0.0);
    return some * (0.35 + 0.65 * frayed) * (1.0 - smoothstep(0.1 * wide, wide + 1e-4, off));
}

// `wx`, `wy`: how far the face's point moves in the world to the next pixel across and down.
fn water_out(i: VsOut, front: bool, foot: f32, wx: vec3<f32>, wy: vec3<f32>) -> vec4<f32> {
    let thrown = mat.see_flow.x > 1.5 && mat.see_flow.x < 2.5 && mat.see_flow.w > 0.5;
    // Seen from under its face (an eye under water): not drawn, as before; a thrown sheet has two.
    if (!front && !thrown) { discard; }
    let side = select(-1.0, 1.0, front);
    var geo = normalize(i.normal) * side;
    let to_eye = g.camera_pos.xyz - i.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    // A crest's smooth normal may look away from an eye that sees its face: no depth, a black slit.
    if (flows_as_field()) { geo = normalize(geo + v * max(FACES_LEAST - dot(geo, v), 0.0)); }
    let absorb = mat.see_absorb.rgb;
    let scatter = mat.see_scatter.rgb;
    let shape = mat.see_shape;

    let torrent = flows_whole();
    let field = flows_as_field();
    let uv0 = i.clip.xy * g.screen.zw;
    let straight = scene_at(uv0);
    var touch = water_touch(i.world, uv0, straight, field || torrent, dist * g.screen.w);
    let stood_off = max(dot(i.world - straight.xyz, touch.xyz), 0.0);
    let upright = select(0.0, 1.0 - smoothstep(0.5, 0.8, abs(touch.y)), dot(touch.xyz, touch.xyz) > 0.0);
    var bitten = 1.0;
    if (torrent && upright > 0.0) {
        // As far as the lens sees into it at the least: a face it runs by in one plane is not met.
        let off = max(stood_off, LAPS_SEEN * distance(i.world, straight.xyz));
        let t = g.clock.x;
        let p = i.world.xz + 0.7 * i.world.y;
        let lumps = 0.6 * cloud_noise(p * 21.0 + vec2<f32>(1.7 * t, -1.3 * t)) + 0.4 * cloud_noise(p * 58.0 - vec2<f32>(2.9 * t, 0.0));
        // Beside a post's corner it thins out raggedly, or a slab as wide as the post stands there.
        let aside = vec2<f32>(max(LAPS_CORNER * (2.0 * lumps - 0.4), 0.0) / max(dist * g.screen.w, 1e-5) * g.screen.z, 0.0);
        let left = abs(dot(scene_at(uv0 - aside).xyz - straight.xyz, touch.xyz));
        let right = abs(dot(scene_at(uv0 + aside).xyz - straight.xyz, touch.xyz));
        let holds = 1.0 - smoothstep(0.06, 0.16, max(left, right));
        lapped = saturate(LAPS_FOAM * torrent_beaten(i) * wall_laps(i.world, off / LAPS_WIDE, LAPS_LEAST)) * upright * holds;
        // Its edge is torn there: whole, someone wading is cut off at it by a knife.
        bitten = mix(1.0, smoothstep(0.6, 1.0, off / max(LAPS_BITES * (2.0 * lumps - 0.5), 1e-4)), upright);
    }
    if (torrent && straight.w > 0.5 && mat.see_flow.y < 1.5) {
        let ragged = cloud_noise((i.world.xz + 0.7 * i.world.y) * 17.0 + vec2<f32>(1.9 * g.clock.x, 4.0));
        let clears = mix(TORRENT_CLEARS, TORRENT_BREAKS, i.uv1.y);
        bitten *= smoothstep(0.0, clears * (0.4 + 1.3 * ragged), distance(i.world, straight.xyz));
    }
    var face = water_face(i, geo, foot, side);
    face.keep *= bitten;
    if (mat.see_flow.x > 2.5 && mat.see_flow.x < 3.5) {
        return froth_out(i, face);
    }
    let sheet = mat.see_flow.x > 1.5 && mat.see_flow.x < 2.5;
    if (face.keep <= 0.002) { discard; }
    if (torrent) { lamp_taps = TORRENT_TAPS; }
    // Scum where the scene behind lies just under its face (a wall, leg, floor); none on a sheet.
    let edged = straight.w > 0.5 && !sheet && !torrent;
    let under = select(WATER_DEEPEST, dot(i.world - straight.xyz, geo), edged);
    // The depth step a pixel on, so a gently rising floor gets a line of scum, not a plate.
    var step_px = 0.0;
    var lies = 0.0;
    // The way the water deepens along its face.
    var deepens = vec3<f32>(0.0);
    if (edged && under < shape.w + 2.0 * EDGE_STEP_MOST) {
        // The nearer neighbour each way: past a sill's edge, one pixel of floor passes for a wall.
        let last = vec2<f32>(1.0) - g.screen.zw;
        var sx = scene_at(uv0 + vec2<f32>(g.screen.z, 0.0));
        var sy = scene_at(uv0 + vec2<f32>(0.0, g.screen.w));
        var on = vec2<f32>(1.0);
        if (field) {
            let west = scene_at(uv0 - vec2<f32>(g.screen.z, 0.0));
            let north = scene_at(uv0 - vec2<f32>(0.0, g.screen.w));
            if (uv0.x > g.screen.z && west.w > 0.5 && (uv0.x > last.x || distance(west.xyz, straight.xyz) < distance(sx.xyz, straight.xyz))) { sx = west; on.x = -1.0; }
            if (uv0.y > g.screen.w && north.w > 0.5 && (uv0.y > last.y || distance(north.xyz, straight.xyz) < distance(sy.xyz, straight.xyz))) { sy = north; on.y = -1.0; }
        }
        let ux = select(under, dot(i.world + wx * on.x - sx.xyz, geo), sx.w > 0.5);
        let uy = select(under, dot(i.world + wy * on.y - sy.xyz, geo), sy.w > 0.5);
        step_px = min(max(abs(ux - under), abs(uy - under)), EDGE_STEP_MOST);
        let floor_n = cross(sx.xyz - straight.xyz, sy.xyz - straight.xyz) + vec3<f32>(1e-9, 0.0, 0.0);
        lies = smoothstep(0.75, 0.95, abs(normalize(floor_n).y));
        deepens = wx * (on.x * (ux - under) / max(dot(wx, wx), 1e-12)) + wy * (on.y * (uy - under) / max(dot(wy, wy), 1e-12));
    }
    if (field) { doors_blend = DOORS_BLEND; }
    // Where it runs, its front comes on in lobes, swells to a lip and pushes its foam before it.
    let runs = select(0.0, lies * smoothstep(LIP_RUNS.x, LIP_RUNS.y, i.tangent.w), field);
    // A still film on a floor is too thin to carry foam: white on it lies there as a picture.
    let films = mix(smoothstep(FOAM_FILM_DEEP.x, FOAM_FILM_DEEP.y, under), 1.0, runs);
    face.white *= mix(1.0, films, select(0.0, lies, field));
    var n = face.n;
    var deep = max(under, 0.0);
    var undercut = 0.0;
    var fronts = 0.0;
    if (field) {
        // Torn along the floor: a front that comes on steep is torn as far back as a shallow one.
        let rolls = lies * saturate(i.uv.y - 1.0);
        let steep = lies * min(step_px / max(foot, 1e-5), FIELD_FRONT);
        let torn = mix(field_torn(i.world.xz), field_lobes(i.world.xz), runs);
        deep = max(deep - max(FIELD_EDGE * 0.6, steep * FIELD_FRINGE) * torn, 0.0);
        // By a front's usual slope: a triangle's own leaps at its sides, and shows it as a tile.
        let behind_edge = mix(deep / max(steep, 0.02), deep / ROLLS_SLOPE, smoothstep(0.0, 0.25, rolls));
        undercut = rolls * (1.0 - smoothstep(0.0, ROLLS_FOOT, behind_edge));
        // A flat film has no lip: its triangles would each show one.
        let lip = runs * smoothstep(LIP_STEEP.x, LIP_STEEP.y, steep) * (1.0 - smoothstep(0.0, LIP_WIDE, deep / max(steep, 0.02)));
        n = normalize(n - deepens / max(length(deepens), 1e-6) * (LIP_LEAN * lip));
        // Clear water leads, its foam behind it: white to the very edge is paper laid on the floor.
        face.white *= mix(1.0, smoothstep(0.0, mix(LIP_BARE, ROLLS_FOOT, rolls), behind_edge), runs);
        // Against a wall it breaks up unevenly: whole to the last pixel, it is a slab sawn off there.
        let ragged = cloud_noise(i.world.xz * 11.0 + vec2<f32>(g.clock.x * 0.9, 3.0));
        let off = distance(i.world, straight.xyz) + WALL_FRAYED * (1.0 - 1.6 * ragged);
        // Not a tumbling front, which ends there as if sliced.
        fronts = smoothstep(0.0, 0.5, i.uv.y - 1.0);
        face.white *= 1.0 - select(0.0, (1.0 - lies) * (1.0 - fronts) * (1.0 - smoothstep(0.0, WALL_FRAYED, off)), edged);
    }
    if (!sheet && face.ringed > 0.0) {
        let rings = water_rings(i.world, foot) * ((1.0 - 0.7 * face.white) * face.ringed);
        n = normalize(n - vec3<f32>(rings.x, 0.0, rings.y));
    }
    // Torn small, its face hides behind itself at a low look: mirrored whole, a room is foil on it.
    let nearer = 1.0 - smoothstep(AIR_FAR.x, AIR_FAR.y, dist);
    let grazed = nearer * smoothstep(0.0, AIR_FOILS, face.air) * (1.0 - smoothstep(AIR_LOW.x, AIR_LOW.y, abs(dot(geo, v))));
    face.lost += AIR_LOST * grazed;
    // Far off a pixel holds a whole lump of froth: each of its faces shining by itself is foil.
    if (torrent) { face.lost += min(uneven, TORRENT_UNEVEN); }
    let still = clamp(mat.params.y, 0.02, 1.0);
    let wet = clamp(sqrt(sqrt(still * still * still * still + 2.0 * face.lost)), 0.02, 1.0);
    let rough = mix(wet, max(wet, select(FOAM_ROUGH, TORRENT_SHINES, torrent)), face.white);

    // Too thin to climb: lit there, the film before a front is a wire along the skirting.
    if (field) { touch.w *= smoothstep(TOUCH_DEEP.x, TOUCH_DEEP.y, i.uv1.y * RIPPLE_DEEP) * (1.0 - smoothstep(TOUCH_RUNS.x, TOUCH_RUNS.y, i.tangent.w)); }
    // It climbs what it meets, so its face leans off the wall there and mirrors another way.
    n = normalize(n + touch.xyz * (TOUCH_LEAN * touch.w));
    let beats = select(0.0, wall_beaten(i), field);
    if (beats > 0.0 && upright > 0.0) {
        let lap = beats * wall_laps(i.world, stood_off, 0.0) * upright;
        if (lap > 0.0) {
            let p = i.world.xz;
            // Finer than its picture's lumps: between a post and a door one of them is all there is.
            let crumbs = 0.8 * (cloud_noise(p * 45.0) + cloud_noise(p * 97.0 + 3.1) - 1.0);
            let froth = foam_lies(foam_at(p, vec2<f32>(0.0)) + 0.5 * lap - 0.2 + crumbs, bubbles_at(p, p, 0.5, 0.5), 1.0);
            face.tone = mix(froth.y, face.tone, saturate(face.white));
            face.white = max(face.white, WALL_FROTH * froth.x * smoothstep(0.0, 0.5, lap));
        }
    }
    let thick0 = select(WATER_DEEPEST, min(distance(i.world, straight.xyz), WATER_DEEPEST), straight.w > 0.5);
    // Steep chop would tear whoever is under it to pieces.
    if (field && straight.w > 0.5) { face.steady = max(face.steady, BODY_STEADY * water_body(straight.xyz)); }
    // Less what a level face would bend it: that steady shift throws the view off the screen.
    var bend = (refract(-v, n, 1.0 / WATER_IOR) - refract(-v, geo, 1.0 / WATER_IOR)) * (shape.x * (1.0 - face.steady));
    // A sheet with two faces bends as a prism does, toward where it is thicker.
    if (thrown) { bend = face.bends; }
    // Bent by its own centimetre a film shows nothing, and its foam seems to lie on a dry floor.
    let film = runs * smoothstep(0.0, FILM_DEEP.x, deep) * (1.0 - smoothstep(FILM_DEEP.y, FILM_DEEP.z, deep));
    bend *= 1.0 + FILM_BENDS * film;
    // Close to the eye a whole bend leaps across the view and breaks on whatever stands there.
    let near = select(1e9, dist * FIELD_BEND_NEAR, field || torrent);
    let far = min(min(thick0, near), select(WATER_BEND_REACH, SHEET_BEND_REACH, sheet));
    var uv = uv0;
    var behind = straight;
    var share = 1.0;
    // Where what is behind the bent view stands in front (a leg out of it) or off screen: halve.
    for (var k = 0u; k < BEND_TRIES; k = k + 1u) {
        let reach = screen_of(i.world + (bend - v) * (far * share));
        if (reach.z > 0.5 && all(reach.xy >= vec2<f32>(0.0)) && all(reach.xy <= vec2<f32>(1.0))) {
            let there = scene_at(reach.xy);
            if (there.w < 0.5 || distance(g.camera_pos.xyz, there.xyz) > dist) {
                uv = reach.xy;
                behind = there;
                break;
            }
        }
        share *= 0.35 + 0.3 * shadow_turn(i.clip.xy + vec2<f32>(17.0, 5.0)) / 6.2831853;
    }
    var thick = select(WATER_DEEPEST, min(distance(i.world, behind.xyz), WATER_DEEPEST), behind.w > 0.5);
    if (sheet) {
        thick = select(mat.see_flow.z, face.thick, thrown) / max(abs(dot(v, geo)), 0.2);
    }
    // Silt lies up to the wall itself: by the few centimetres looked through there it fades into it.
    let murky = smoothstep(STAINS.x, STAINS.y, absorb.g);
    let above = i.uv1.y * RIPPLE_DEEP - (i.world.y - straight.y);
    // A door sill's few millimetres are no wall: hidden as one, they rule a dark line through a flood.
    let ledge = select(0.0, (1.0 - smoothstep(LEDGE.x, LEDGE.y, above)) * smoothstep(LEDGE_UNDER.x, LEDGE_UNDER.y, i.uv1.y * RIPPLE_DEEP), field);
    let stands = dot(touch.xyz, touch.xyz) * (1.0 - smoothstep(0.5, 0.8, abs(touch.y))) * (1.0 - ledge);
    let beside = 1.0 - smoothstep(0.5 * TOUCH_SEEN, 0.95 * TOUCH_SEEN, distance(i.world, straight.xyz));
    let by_wall = stands * beside;
    let aired = smoothstep(0.0, 0.5, face.air);
    let walled = max(murky, aired) * by_wall;
    // A rail's top lies level and is no floor: far above the floor, it is hidden as its wall is.
    var proud = 0.0;
    if (field && aired > 0.0 && straight.w > 0.5) {
        proud = smoothstep(PROUD.x, PROUD.y, above) * (1.0 - smoothstep(0.0, 0.3, somebody_seen(i.world, straight.xyz)));
    }
    thick += max(SILT_AT_WALLS * murky * stands, AIR_AT_WALLS * aired * max(stands, proud)) * beside;
    // Thin water is beaten through to the floor: by the metre alone it is glass beside a torrent.
    var hides = AIR_HIDES * face.air * (1.0 + AIR_THIN.x * exp(-thick / AIR_THIN.y));
    if (field) { face.milk = min(face.milk, mix(1.0, HALO_FOULED, murky)); }
    // Whoever is in it is still to be seen, whatever it hides of the floor.
    if (field && hides + face.white + face.milk > 0.0 && behind.w > 0.5) {
        let someone = somebody_seen(i.world, behind.xyz);
        hides *= 1.0 - AIR_SPARES * someone;
        face.milk *= 1.0 - FOAM_SPARES * someone;
        face.white *= 1.0 - FOAM_SPARES * someone;
    }
    let through = exp(-(absorb + hides) * thick);

    // Murk blur over the metres the water scatters, at its distance (focal length as pbr.wgsl's).
    let focal = length(vec3<f32>(g.view_proj[0].y, g.view_proj[1].y, g.view_proj[2].y));
    let px = min(mat.see_scatter.w * thick * focal * 0.5 * g.screen.y / max(dist + thick, 0.1), WATER_MURK_PX);
    let o = px * g.screen.zw;
    let mid = textureSampleLevel(scene_color, scene_sampler, uv, 0.0).rgb;
    var bg = mid;
    let shows = max(through.r, max(through.g, through.b)) * (1.0 - face.white);
    if (px > 0.5 && !(torrent && shows < 0.02)) {
        // Taps wound out over a disc: a few set ones show a bright edge as so many copies of it.
        var sum = 1.0;
        for (var k = 0u; k < MURK_TAPS; k = k + 1u) {
            let out = sqrt((f32(k) + 0.5) / f32(MURK_TAPS));
            let turn = f32(k) * 2.39996;
            let w = exp(-2.0 * out * out);
            bg += murk_tap(uv + vec2<f32>(cos(turn), sin(turn)) * out * 1.4 * o, i.clip.z, mid) * w;
            sum += w;
        }
        bg /= sum;
    }

    let band = clamp(max(step_px / max(foot, 1e-5) * SCUM_WIDE, step_px * SCUM_PX), 1e-4, max(shape.w, 1e-4));
    let edge = 1.0 - smoothstep(0.0, band, max(under, 0.0));
    let broken = cloud_noise(i.world.xz * 14.0 + vec2<f32>(0.0, g.clock.x * 0.05));
    let scum = SCUM_COVER * edge * (0.4 + 0.6 * broken) * (1.0 - face.white) * select(1.0, FIELD_SCUM, field);
    let cover = scum + face.white;
    var whole = max(band * EDGE_THIN, step_px * EDGE_PX);
    if (field) { whole = max(whole, mix(1.6 * FIELD_EDGE, LIP_THIN, runs)); }
    // Thinned out over a floor it runs onto; against a wall it stands whole, or it stops short of it.
    let onto = select(1.0, lies, field);
    let thin = select(1.0, mix(1.0, smoothstep(0.0, whole, deep), onto), edged);

    let inside = (i.layers & 2u) != 0u;
    let sky = select(1.0, g.sky_params.w, inside);
    let nv = max(dot(n, v), 1e-4);
    if (field) {
        froth_faces = smoothstep(CRISP_FOAM.x, CRISP_FOAM.y, face.white) * smoothstep(CRISP_FACES.x, CRISP_FACES.y, dot(geo, v)) * (1.0 - smoothstep(CRISP_FAR.x, CRISP_FAR.y, dist));
    }
    let lens = select(0.0, THROWN_LENS * smoothstep(THROWN_LENSED.x, THROWN_LENSED.y, length(face.wedge)), thrown);
    let f0 = max(select(WATER_F0, THROWN_F0, thrown), lens);
    let left = smoothstep(POLARISED_CLEAR.x, POLARISED_CLEAR.y, dot(through, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let polarised = select(mix(1.0, POLARISED, left), 1.0, thrown);
    let dimmed = 1.0 - AIR_DIMS * grazed;
    let glinting = mix(1.0, face.glints, grazed);
    let fv = clear_fresnel(f0, nv, rough) * (1.0 - face.white) * mix(1.0, polarised, smoothstep(POLARISED_FROM, POLARISED_FULL, nv)) * dimmed;
    let r = reflect(-v, n);
    // No more air than there is water to hold it.
    let milk = face.milk * max(1.0 - exp(-8.0 * max(under, 0.0)), 0.4 * film) * (1.0 - cover);
    // A bubble's side toward the eye is the lighter, whatever lights it.
    let relief = clamp(1.0 + FOAM_RELIEF * dot(face.bump, v), 0.55, 1.25);
    let foamed = normalize(n + face.bump * face.white);
    // Foam is made of the water it lies on: murky water's is stained, thin foam's more than heaped.
    let own_hue = scatter / max(max(scatter.r, max(scatter.g, scatter.b)), 1e-4);
    let heaped = smoothstep(0.4, 0.95, face.white);
    let stain = mix(vec3<f32>(1.0), own_hue * 0.85, murky * mix(STAINED.x, STAINED.y, heaped));
    // The side of a wave turned to the eye shows its murk, the other hides it: flat, none is seen.
    let across = cross(v, geo);
    let eyeward = normalize(cross(geo, across) + across * MURK_ASIDE + vec3<f32>(1e-6, 0.0, 0.0));
    let hugs = walled * exp(-max(dot(i.world - straight.xyz, touch.xyz), 0.0) / SHADE_AT_WALLS.x);
    let shaped = (1.0 - SHADE_AT_WALLS.y * hugs) * (1.0 + murky * clamp(MURK_SHAPES * nv * dot(n - geo, eyeward), -MURK_SHAPED.x, MURK_SHAPED.y));
    let airy = hides / (hides + absorb.g + 1e-4);
    let leans = clamp(MURK_SHAPES * nv * dot(n - geo, eyeward), -AIR_SHAPED, AIR_SHAPED);
    let leant = 1.0 + airy * leans;
    // Under the sky it is the sea's: in a room's hue it is mud beside it by day, black by night.
    let paled = select(AIR_HUE, scatter, field && !torrent && !inside) * mix(AIR_PALES.x, AIR_PALES.y, saturate(face.air));
    // Lit as from the lamps ahead and over it, by its waves: by the mesh alone foam is a sheet.
    let ahead = normalize(vec3<f32>(-v.x, 0.0, -v.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let lamp = normalize(ahead * FORM_AHEAD + cross(ahead, vec3<f32>(0.0, 1.0, 0.0)) * FORM_ASIDE + vec3<f32>(0.0, 1.0, 0.0));
    let form = select(1.0, clamp(FORM_GAIN * max(dot(face.wave, lamp), 0.0) / max(dot(geo, lamp), 0.3), FORM_LIT.x, FORM_LIT.y), field);
    let body = mix(scatter, paled, airy) * (shaped * leant) * (vec3<f32>(1.0) - through) * (1.0 - cover - milk) + (SCUM * scum + WHITEWATER * (face.tone * face.white * relief * form) + select(MILK, TORRENT_PALE, torrent) * (milk * (1.0 + HALO_SHAPED * leans))) * stain;
    let sun = clear_sun(i.world, geo, i.view_z);
    let l = normalize(g.sun_dir.xyz);
    if (field && !torrent) { lining_told = 1.0 - smoothstep(AIRY_NEAR.x, AIRY_NEAR.y, dist); }
    let room = clear_room(i, geo, r, inside);
    let falling = mix(sh_irradiance(geo) * sky, room.irr, room.w) / PI + g.sun_color.rgb * max(dot(geo, l), 0.0) * sun / PI;
    // Thrown a little aside, another way each frame: what parts rays side by side then blurs.
    let turn = shadow_turn(i.clip.xy);
    let aside = vec3<f32>(cos(turn), 0.0, sin(turn)) * (MIRROR_WIDE * fract(turn * 7.31));
    // Looked down on, torn water's looks are met or not from one ripple to the next: hard flakes.
    let rushes = select(0.0, smoothstep(RUSHES.x, RUSHES.y, i.tangent.w) * smoothstep(AIR_DEEP.x, AIR_DEEP.y, i.uv1.y * RIPPLE_DEEP), field && !torrent);
    let looked_down = AIRY_MIRROR * smoothstep(AIRY_DOWN.x, AIRY_DOWN.y, nv);
    let flakes = max(smoothstep(0.0, 0.4, face.air), rushes) * mix(1.0, looked_down, smoothstep(AIRY_NEAR.x, AIRY_NEAR.y, dist));
    let mirrors = select(1.0 - flakes, smoothstep(TORRENT_MIRRORS.x, TORRENT_MIRRORS.y, fv), torrent);
    var on_screen = vec4<f32>(0.0);
    if (mirrors > 0.0) {
        on_screen = water_screen_mirror(i.world, reflect(-v, normalize(n + aside)), face.lost, i.clip.xy);
    }
    var lit = mix(clear_mirrored(i.world, r, geo, rough, i.layers, room), on_screen.rgb, on_screen.a * mirrors) * (fv * glinting);
    // A crest's lip, thin against the light behind it.
    lit += falling * ((LIP_LIGHT * pow(saturate(1.0 - nv), 6.0) + THROWN_GATHERS * lens) * (1.0 - face.white));
    lit += clear_glint(n, v, vec3<f32>(f0), rough) * sun * (1.0 - face.white);
    lit += (body * (1.0 - fv) + (TOUCH_LIGHT + TOUCH_MURKY * murky) * (1.0 - TOUCH_BROKEN * max(beats, rushes)) * (1.0 - fronts) * touch.w * touch.w * (1.0 - face.white) * (0.5 + broken)) * falling;
    // A lamp is seen in every ripple of a rapid at once: each alone, they are chips strewn on it.
    let far_sheen = mix(RUSH_SHEEN, SHOAL_SHEEN, select(0.0, shoaling(i.uv1.y * RIPPLE_DEEP, dist), field));
    let rush_sheen = mix(NEAR_SHEEN, far_sheen, smoothstep(NEAR_SHEEN_TO.x, NEAR_SHEEN_TO.y, dist));
    var sheen = mix(rough, max(rough, rush_sheen), rushes);
    var shines = f0 * glinting;
    if (field && !torrent && face.white > 0.0) {
        // With no shine foam is chalk; with a whole one, not in bits, curling wires are drawn on it.
        let bits = cloud_noise(i.world.xz * 70.0) + cloud_noise(i.world.zx * 160.0 + 7.3);
        let leans_to = smoothstep(FOAM_LEANS.x, FOAM_LEANS.y, form);
        let glistens = leans_to * smoothstep(0.8, 1.25, bits) * mix(FOAM_BY_EYE, 1.0, smoothstep(0.8, 2.4, dist));
        sheen = mix(sheen, FOAM_WET, face.white * glistens);
        shines = mix(shines, WATER_F0 * mix(1.0, FOAM_SHINES, glistens), face.white);
        let film_v = max(dot(foamed, v), 1e-4);
        let mirrored = clear_fresnel(WATER_F0, film_v, FOAM_WET) * FOAM_MIRRORS * (0.35 + 0.65 * glistens);
        lit += clear_mirrored(i.world, reflect(-v, foamed), geo, FOAM_WET, i.layers, room) * (mirrored * face.white);
    }
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, foamed, geo, v, vec3<f32>(shines), body, sheen, i.layers);
    if (face.soft > 0.01) {
        lit += body * local_light_on_air(i.clip.xy, i.view_z, i.world, foamed, 0.0, face.soft, turn, i.layers);
        let away = max(-dot(geo, l), 0.0);
        if (away > 0.0) {
            lit += body * g.sun_color.rgb * (face.soft * away * clear_sun(i.world, -geo, i.view_z) / PI);
        }
    }
    if (mat.emissive.g > 0.0) {
        lit += mat.emissive.rgb * ((1.0 - fv) * risen(i.world, refract(-v, n, 1.0 / WATER_IOR)));
    }

    lit *= 1.0 - ROLLS_SHADE * undercut;

    // What comes through is lit, fogged and pre-exposed already; the fog in front covers the rest.
    let drowned = select(0.0, clamp(dot(i.world - behind.xyz, geo), 0.0, 4.0), behind.w > 0.5 && !sheet);
    let passed = through * (1.0 - 0.4 * touch.w) * exp(-(absorb * WATER_DOWN + hides * AIR_DOWN) * drowned) * (1.0 - fv) * (1.0 - cover - milk);
    let fog = fog_lit(i.world, sky);
    let hidden = 1.0 - dot(passed, vec3<f32>(0.2126, 0.7152, 0.0722));
    let own = lit * (1.0 - fog.a) + fog.rgb * fog.a * hidden;
    var keep = face.keep * thin;
    if (field && edged) {
        // A door's frame is built in steps: met to the pixel, rough water has their outline.
        let rough_there = (1.0 - lies) * smoothstep(EDGE_TORN_BY.x, EDGE_TORN_BY.y, i.uv.y) * smoothstep(EDGE_RUNS.x, EDGE_RUNS.y, i.tangent.w) * (1.0 - water_body(straight.xyz));
        let gap = distance(i.world, straight.xyz);
        if (rough_there > 0.0 && gap < EDGE_TORN) {
            let q = i.world.xz + vec2<f32>(0.7, 0.4) * i.world.y;
            let laps = 0.6 * cloud_noise(q * 13.0 + vec2<f32>(g.clock.x * 1.3, 5.0)) + 0.4 * cloud_noise(q * 41.0 - vec2<f32>(3.0, g.clock.x * 2.1));
            let torn_to = EDGE_TORN * smoothstep(0.3, 0.75, laps);
            // On a flat face alone: over a post's edge and a hinge's gap it leaves holes and loose bits.
            var stray = 0.0;
            for (var k = 0; k < 4; k = k + 1) {
                let on = select(vec2<f32>(0.0, f32(k * 2 - 5)), vec2<f32>(f32(k * 2 - 1), 0.0), k < 2) * EDGE_FLAT_PX;
                stray = max(stray, abs(dot(scene_at(uv0 + on * g.screen.zw).xyz - straight.xyz, touch.xyz)));
            }
            let flat_there = 1.0 - smoothstep(EDGE_FLAT.x, EDGE_FLAT.y, stray);
            keep *= mix(1.0, smoothstep(0.5 * torn_to, torn_to + 0.004, gap), rough_there * flat_there);
        }
    }
    if (sheet && straight.w > 0.5) {
        // Soft where it strikes what stands across it, whole where it hangs down a wall.
        let gap = distance(i.world, straight.xyz);
        if (gap < FALL_FOOT) {
            let ex = scene_at(uv0 + vec2<f32>(g.screen.z, 0.0)).xyz - straight.xyz;
            let ey = scene_at(uv0 + vec2<f32>(0.0, g.screen.w)).xyz - straight.xyz;
            let along = abs(dot(normalize(cross(ex, ey) + vec3<f32>(1e-9, 0.0, 0.0)), geo));
            // Flung water skims the floor it strikes: laid along it as it is, it hangs down nothing.
            let hangs = select(smoothstep(0.6, 0.9, along), 0.0, i.uv1.x > 0.0);
            keep *= mix(smoothstep(0.0, FALL_FOOT, gap), 1.0, hangs);
        }
    }
    if (thrown) {
        // What is behind stays as drawn, other water too: the bend adds only what it moves.
        let seen = dot(passed, vec3<f32>(0.2126, 0.7152, 0.0722));
        let flat = textureSampleLevel(scene_color, scene_sampler, uv0, 0.0).rgb;
        let shifted = select(vec3<f32>(0.0), (bg - flat) * passed, behind.w > 0.5);
        return vec4<f32>((min(own * pre_exposure(), vec3<f32>(60000.0)) + shifted) * keep, keep * (1.0 - seen));
    }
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
    let room = clear_room(i, geo, reflect(-v, geo), inside);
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

// Its cover keeps TAA's history short (ADR 0037); simulated water tells its own motion too.
struct ClearOut {
    @location(0) color: vec4<f32>,
    // x how much of the pixel it covers, y how much of it moves by itself.
    @location(1) reactive: vec4<f32>,
    @location(2) velocity: vec4<f32>,
};

// By what stir and pace (m/s) water counts as churned, and how reactive all else is.
const CHURNED: vec2<f32> = vec2<f32>(0.25, 0.6);
const CHURNED_RUNS: vec2<f32> = vec2<f32>(0.5, 1.4);
const CALM_REACTIVE: f32 = 0.88;
// Froth drawn anew: its cover, how far it faces the eye, metres off. A crest so drawn is stairs.
const CRISP_FOAM: vec2<f32> = vec2<f32>(0.15, 0.45);
const CRISP_FACES: vec2<f32> = vec2<f32>(0.25, 0.45);
const CRISP_FAR: vec2<f32> = vec2<f32>(2.5, 5.0);

// Simulated water's depth where its face is surely whole, so none behind it is shaded.
@fragment
fn fs_front(i: VsOut, @builtin(front_facing) front: bool) {
    let bent = vec2<f32>(length(dpdx(i.normal)), length(dpdy(i.normal)));
    let far = vec2<f32>(length(dpdx(i.world)), length(dpdy(i.world)));
    let turns = max(bent.x / max(far.x, 1e-5), bent.y / max(far.y, 1e-5));
    let faces = abs(dot(normalize(g.camera_pos.xyz - i.world), normalize(i.normal)));
    let frays = turns > TORRENT_ROUND.x && faces < 1.5 * TORRENT_FRAYS;
    let tears = i.uv1.x < TORRENT_THIN.y && i.uv.y > TEARS.x;
    if (!front || (mat.see_flow.y < 1.5 && (frays || tears)) || i.uv1.y > 0.002) { discard; }
}

@fragment
fn fs_hides() {}

@fragment
fn fs_clear(i: VsOut, @builtin(front_facing) front: bool) -> ClearOut {
    // Derivatives before any branch: the footprint (m a pixel), glass's picture and AA roughness.
    let wx = dpdx(i.world);
    let wy = dpdy(i.world);
    let foot = max(length(wx), length(wy));
    world_x = wx;
    world_y = wy;
    let bent = vec2<f32>(length(dpdx(i.normal)), length(dpdy(i.normal)));
    curved = max(bent.x / max(length(wx), 1e-5), bent.y / max(length(wy), 1e-5));
    uneven = 0.25 * dot(bent, bent);
    pixel_x = wx.xz;
    pixel_y = wy.xz;
    let base = textureSample(t_base, s_mat, i.uv) * mat.base_color;
    let aa_rough = spec_aa_roughness(normalize(i.normal), mat.params.y);
    var c: vec4<f32>;
    if (mat.see_absorb.w > SEE_WATER - 0.5) {
        c = water_out(i, front, foot, wx, wy);
    } else {
        c = glass_out(i, front, base, aa_rough);
    }
    if (mat.see_absorb.w > SEE_WATER - 0.5 && flows_whole()) {
        let runs = step(0.5, c.a);
        let went = vec4<f32>(velocity_of(i.now, i.was), 0.0, 1.0) * runs;
        return ClearOut(c, vec4<f32>(c.a, c.a * runs, 0.0, c.a), went);
    }
    // Churned froth is drawn anew each frame; calm, it would tremble with the frame's jitter.
    let churned = max(smoothstep(CHURNED.x, CHURNED.y, i.uv.y), smoothstep(CHURNED_RUNS.x, CHURNED_RUNS.y, i.tangent.w));
    let covers = c.a * mix(CALM_REACTIVE, 1.0, churned * froth_faces);
    return ClearOut(c, vec4<f32>(covers, 0.0, 0.0, covers), vec4<f32>(0.0));
}
