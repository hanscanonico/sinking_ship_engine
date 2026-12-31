// The view with the eye in the open sea (ADR 0615): the day down in it, shafts, the waves over it.

#import common
#import dither
#import sea_contact
#import shadow_map
#import under_view

// Per cascade: the height's slope along x and z, the sideways shift's stretch along x and z.
@group(1) @binding(4) var leans: texture_2d_array<f32>;
// The frame's depth once the sea is drawn; `depth` is from before.
@group(1) @binding(5) var with_sea: texture_depth_2d;

const IOR: f32 = 1.333;
// Lost a metre: of a look, of the day on its way down; and sent on a metre, of the light there.
const SEEN: vec3<f32> = vec3<f32>(0.36, 0.100, 0.080);
const DOWN: vec3<f32> = vec3<f32>(0.30, 0.075, 0.052);
const SENT: vec3<f32> = vec3<f32>(0.0060, 0.0170, 0.0225);
// By night the water sends so much more, or a swimmer under it sees nothing at all.
const NIGHT_LIFT: f32 = 6.5;
const NIGHT_LUX: vec2<f32> = vec2<f32>(5.0, 300.0);
// Metres past which there is only the water.
const FARTHEST: f32 = 60.0;
// The sun's shafts: looks along the ray, and how the waves over it gather its light.
const SHAFT_STEPS: u32 = 14u;
const SHAFT_LOST: f32 = 0.16;
const SHAFT_GATHERS: f32 = 19.0;
// How many metres of water a mote sends on the light of.
const MOTE_LIGHT: f32 = 0.7;
const NEAR_FACE: f32 = 0.12;
// Metres her wash and her wake lift or sink the face by, at most.
const FACE_WITHIN: f32 = 1.2;
// Of the light a thing has in air, what it has under water, where less comes from beside it.
const LIT_UNDER: f32 = 0.6;
// The cosines over which the window ends.
const WINDOW_SOFT: f32 = 0.09;
// The share of the finest ripples' lean: whole, they broke the window's edge into flakes.
const RIPPLES_BEND: f32 = 0.55;
// How far over the face what is drawn there is looked for, metres.
const ABOVE: f32 = 4.0;

struct Sea {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) round: vec3<f32>,
    @location(2) @interpolate(flat) face: vec3<f32>,
    // The sun's light under the face, before pre-exposure, and the sky's.
    @location(3) @interpolate(flat) sun: vec3<f32>,
    @location(4) @interpolate(flat) day: vec3<f32>,
};

fn mip(foot: f32, c: u32) -> f32 {
    return clamp(log2(max(foot, 1e-6) / sea_contact.cascades[c].y), 0.0, CONTACT_LAST_MIP);
}

fn lying(water: vec2<f32>, c: u32) -> vec2<f32> {
    return water * sea_contact.cascades[c].x + CONTACT_HALF_TEXEL;
}

// The waves' slope over a place in the water, and how far they squeeze it there: a crest's sign.
fn leaning(water: vec2<f32>, foot: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var c = 0u; c < 3u; c = c + 1u) {
        let d = textureSampleLevel(leans, contact_sampler, lying(water, c), i32(c), mip(foot, c));
        sum += vec3<f32>(d.xy, -d.z - d.w) * select(1.0, RIPPLES_BEND, c == 2u);
    }
    return sum;
}

// How much of the light on water turned `cos_in` from its look is thrown back into it.
fn thrown_back(cos_in: f32) -> f32 {
    let k = 1.0 - IOR * IOR * (1.0 - cos_in * cos_in);
    if (k <= 0.0) { return 1.0; }
    let cos_out = sqrt(k);
    let s = (IOR * cos_in - cos_out) / (IOR * cos_in + cos_out);
    let p = (IOR * cos_out - cos_in) / (IOR * cos_out + cos_in);
    return 0.5 * (s * s + p * p);
}

// Toward the sun, as the water bends it.
fn sun_in_water() -> vec3<f32> {
    let l = g.sun_dir.xyz;
    let aside = l.xz / IOR;
    return vec3<f32>(aside.x, sqrt(max(1.0 - dot(aside, aside), 0.0)), aside.y);
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Sea {
    let eye = under.eye.xyz;
    let here = sea_height_at(eye.xz, 0.0);
    let east = sea_height_at(eye.xz + vec2<f32>(0.2, 0.0), 0.0);
    let south = sea_height_at(eye.xz + vec2<f32>(0.0, 0.2), 0.0);
    let base = covering(vi, vec3<f32>(here, (east - here) / 0.2, (south - here) / 0.2));
    var o: Sea;
    o.clip = base.clip;
    o.uv = base.uv;
    o.round = base.round;
    o.face = base.face;
    let l = sun_in_water();
    o.sun = g.sun_color.rgb * smoothstep(-0.02, 0.04, g.sun_dir.y) * (1.0 - thrown_back(l.y)) * cloud_sun_shadow(eye);
    o.day = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)) * 0.93 + o.sun * max(g.sun_dir.y, 0.0) * 0.5;
    let lift = mix(NIGHT_LIFT, 1.0, smoothstep(NIGHT_LUX.x, NIGHT_LUX.y, o.day.g));
    o.sun *= lift;
    o.day *= lift;
    return o;
}

// How the sun's light is gathered or spread by the waves it came in by, about 1 on average.
fn gathered(p: vec3<f32>, l: vec3<f32>, sunk: f32) -> f32 {
    let water = p.xz + l.xz * (sunk / l.y) - sea_contact.stream.xy;
    var crest = 0.0;
    for (var c = 1u; c < 3u; c = c + 1u) {
        let d = textureSampleLevel(leans, contact_sampler, lying(water, c), i32(c), mip(0.10 + 0.05 * sunk, c));
        crest -= d.z + d.w;
    }
    // In places they stand thick, in others there are none; and they lose their edges going down.
    let thick = 1.7 * noise(water * 0.16) * noise(water * 0.41 + 7.0) + 0.25;
    return exp(clamp(SHAFT_GATHERS * thick * exp(-0.07 * sunk) * crest, -2.5, 2.4));
}

fn sun_phase(cos_t: f32) -> f32 {
    return 0.6 * cloud_hg(cos_t, 0.8) + 0.5 * cloud_hg(cos_t, 0.15);
}

// What `s` metres of water send along a look from `sunk` metres down, of the sky's light alone.
fn day_sent(day: vec3<f32>, dir: vec3<f32>, sunk: f32, s: f32) -> vec3<f32> {
    let up = 0.5 + 0.5 * dir.y;
    let lost = max(SEEN - DOWN * dir.y, vec3<f32>(0.02));
    return day * SENT * exp(-DOWN * sunk) * (1.0 - exp(-lost * s)) / lost * mix(0.03, 0.30, up * up);
}

// And of the sun's, with no shafts in it.
fn sun_sent(sun: vec3<f32>, l: vec3<f32>, dir: vec3<f32>, sunk: f32, s: f32) -> vec3<f32> {
    let lost = max(SEEN - DOWN * (dir.y / l.y), vec3<f32>(0.02));
    return sun * SENT * exp(-DOWN * (sunk / l.y)) * (1.0 - exp(-lost * s)) / lost * sun_phase(dot(dir, l));
}

fn sea_at(uv: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(with_sea));
    return textureLoad(with_sea, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0);
}

// Metres along the look to the sea's face as drawn, her waves on it; 1e9 where it meets none.
fn to_waves(uv: vec2<f32>, eye: vec3<f32>, dir: vec3<f32>, solid: f32, over_eye: f32) -> f32 {
    let z = sea_at(uv);
    if (z > solid) {
        let p = world_at(uv, z);
        // Her bilge water, drawn a little past her plating, is no face of the sea's.
        if (abs(p.y - sea_height_at(p.xz, 0.5)) < FACE_WITHIN) { return distance(p, eye); }
    }
    // The near plane cuts it where the eye is all but in it.
    if (over_eye < NEAR_FACE && dir.y > 0.0) { return over_eye / dir.y; }
    return 1e9;
}

// The waves from below: the sky through them within the window, the water mirrored beside it.
fn waves_under(i: Sea, eye: vec3<f32>, dir: vec3<f32>, s: f32, foot: f32) -> vec3<f32> {
    let at = eye + dir * s;
    let water = at.xz - sea_contact.stream.xy;
    let lean = leaning(water, max(2.0 * foot, 0.03));
    let squeeze = max(1.0 - 0.5 * lean.z, 0.35);
    let n = normalize(vec3<f32>(-lean.x / squeeze, 1.0, -lean.y / squeeze));
    let cos_in = max(dot(dir, n), 0.0);
    // Over the ripples too fine to draw: by one lean alone the window's edge was cut out of paper.
    let soft = clamp(WINDOW_SOFT + 0.9 * foot, WINDOW_SOFT, 0.2);
    var back = 0.0;
    for (var k = 0; k < 6; k = k + 1) {
        back += thrown_back(clamp(cos_in + soft * (f32(k) - 2.5) / 2.5, 0.0, 1.0)) / 6.0;
    }

    var through = vec3<f32>(0.0);
    if (back < 0.995) {
        let k = max(1.0 - IOR * IOR * (1.0 - cos_in * cos_in), 0.0);
        let out = normalize(dir * IOR + n * (sqrt(k) - IOR * cos_in));
        let sky_way = normalize(vec3<f32>(out.x, max(out.y, 0.03), out.z));
        through = sky_with_clouds_rough(sky_way, 0.05 + soft);
        let wide = 0.045 + 0.5 * min(foot, 0.15);
        let off = distance(out, g.sun_dir.xyz);
        through += i.sun * exp(-off * off / (2.0 * wide * wide)) / (6.2832 * wide * wide);
        through *= pre_exposure();
        let seen = seen_at(at + out * ABOVE);
        let uv = folded(seen.xy);
        let there = depth_at(uv);
        if (there > 0.0 && seen.z > 0.0) {
            let p = world_at(uv, there);
            let over = smoothstep(0.0, 0.3, p.y - at.y) * step(s, distance(p, eye)) * seen.z;
            through = mix(through, textureSampleLevel(scene, samp, uv, 0.0).rgb, over);
        }
    }

    let down = reflect(dir, n);
    let l = sun_in_water();
    var below = (day_sent(i.day, down, 0.0, FARTHEST) + sun_sent(i.sun, l, down, 0.0, FARTHEST)) * pre_exposure();
    if (back > 0.05 && s < 14.0) {
        let on = mirrored(at, down, eye);
        // Elsewhere the frame has the sky, or the sea before a thing: no look down meets those.
        let solid = depth_at(on.xy);
        if (solid > 0.0 && sea_at(on.xy) <= solid) {
            let deep = textureSampleLevel(scene, samp, on.xy, 0.0).rgb;
            below = mix(below, deep, exp(-SEEN * on.z) * on.w);
        }
    }
    return mix(through, below, back);
}

@fragment
fn fs(i: Sea) -> @location(0) vec4<f32> {
    let t = under.scatter.w;
    let eye = under.eye.xyz;
    let clear = textureSampleLevel(scene, samp, i.uv, 0.0);
    let way = normalize(world_at(i.uv, 0.5) - eye);
    let over = over_face(eye + way * under.eye.w, i.face, t);
    if (over > MENISCUS) { return clear; }

    let uv = clamp(i.uv + swayed(i.uv, t) * SWAY + vec2<f32>(0.0, on_line(over) * 0.05), vec2<f32>(0.001), vec2<f32>(0.999));
    let dir = normalize(world_at(uv, 0.5) - eye);
    let z = depth_at(uv);
    var far = FARTHEST;
    if (z > 0.0) { far = min(distance(world_at(uv, z), eye), FARTHEST); }
    let sunk = max(i.face.x - eye.y, 0.0);
    let to_face = to_waves(uv, eye, dir, z, sunk);
    let path = min(far, to_face);
    let l = sun_in_water();
    let pixel = path * g.screen.w * 1.4;

    var light = vec3<f32>(0.0);
    if (to_face < far) {
        light = waves_under(i, eye, dir, to_face, pixel / max(abs(dir.y), 0.06));
    } else if (z > 0.0 && far < FARTHEST) {
        light = textureLoad(scene, vec2<i32>(uv * vec2<f32>(textureDimensions(scene))), 0).rgb;
        let at = eye + dir * far;
        let deep = max(sea_height_at(at.xz, 0.5) - at.y, 0.0);
        let net = mix(1.0, gathered(at, l, deep), smoothstep(0.0, 0.3, deep) * exp(-0.12 * deep));
        light *= exp(-DOWN * deep * 1.3) * mix(1.0, LIT_UNDER, smoothstep(0.0, 0.4, deep)) * net;
    }
    var seen = light * exp(-SEEN * path);

    // The day in it, then the sun's shafts, which she stands in the way of.
    seen += day_sent(i.day, dir, sunk, path) * pre_exposure();
    // Looked at closer where more of it still reaches the eye.
    let whole = 1.0 - exp(-SHAFT_LOST * path);
    let first = dither(i.clip.xy + 5.588238 * f32(u32(t * 60.0) % 64u));
    var shafts = vec3<f32>(0.0);
    for (var k = 0u; k < SHAFT_STEPS; k = k + 1u) {
        let s = -log(1.0 - whole * (f32(k) + first) / f32(SHAFT_STEPS)) / SHAFT_LOST;
        let p = eye + dir * s;
        let deep = max(i.face.x - p.y, 0.0);
        let view_z = -(g.view * vec4<f32>(p, 1.0)).z;
        var lit = gathered(p, l, deep);
        if (view_z < g.cascade_splits[3]) { lit *= sun_tap(p, cascade_at(view_z)); }
        shafts += lit * exp(-DOWN * (deep / l.y) - (SEEN - SHAFT_LOST) * s);
    }
    let each = whole / (SHAFT_LOST * f32(SHAFT_STEPS));
    seen += i.sun * SENT * shafts * (each * sun_phase(dot(dir, l)) * pre_exposure());
    seen += (i.day + i.sun) * SENT * exp(-DOWN * sunk) * (MOTE_LIGHT * pre_exposure() * motes(eye, dir, path, t));
    return lined(clear, seen, over, i.round);
}
