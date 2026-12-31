// Sprites: lit, transparent cards, premultiplied alpha, depth tested and never written.

#import common

#import rooms

#import screen

#import shadow_map

struct SpriteU {
    at_size: vec4<f32>,
    axis_rotation: vec4<f32>,
    colour: vec4<f32>,
    glow: vec4<f32>,
    tile: vec4<f32>,
    kind: vec4<u32>,     // x shape (0 facing, 1 stretched, 2 lying), y layers, z 1 water, 2 froth, w its picture
};
@group(1) @binding(0) var<storage, read> sprites: array<SpriteU>;
// Which of them is drawn when, the farthest first.
@group(1) @binding(1) var<storage, read> drawn: array<u32>;
@group(1) @binding(2) var s_sprite: sampler;
// The pictures bound together (sprites.rs's `PICTURES`), so all of a frame's are one draw.
@group(1) @binding(3) var t_picture_0: texture_2d<f32>;
@group(1) @binding(4) var t_picture_1: texture_2d<f32>;
@group(1) @binding(5) var t_picture_2: texture_2d<f32>;
@group(1) @binding(6) var t_picture_3: texture_2d<f32>;
@group(1) @binding(7) var t_picture_4: texture_2d<f32>;
@group(1) @binding(8) var t_picture_5: texture_2d<f32>;
@group(1) @binding(9) var t_picture_6: texture_2d<f32>;
@group(1) @binding(10) var t_picture_7: texture_2d<f32>;

fn picture(which: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    switch (which) {
        case 0u: { return textureSampleGrad(t_picture_0, s_sprite, uv, dx, dy); }
        case 1u: { return textureSampleGrad(t_picture_1, s_sprite, uv, dx, dy); }
        case 2u: { return textureSampleGrad(t_picture_2, s_sprite, uv, dx, dy); }
        case 3u: { return textureSampleGrad(t_picture_3, s_sprite, uv, dx, dy); }
        case 4u: { return textureSampleGrad(t_picture_4, s_sprite, uv, dx, dy); }
        case 5u: { return textureSampleGrad(t_picture_5, s_sprite, uv, dx, dy); }
        case 6u: { return textureSampleGrad(t_picture_6, s_sprite, uv, dx, dy); }
        default: { return textureSampleGrad(t_picture_7, s_sprite, uv, dx, dy); }
    }
}

fn picture_wide(which: u32) -> f32 {
    switch (which) {
        case 0u: { return f32(textureDimensions(t_picture_0).x); }
        case 1u: { return f32(textureDimensions(t_picture_1).x); }
        case 2u: { return f32(textureDimensions(t_picture_2).x); }
        case 3u: { return f32(textureDimensions(t_picture_3).x); }
        case 4u: { return f32(textureDimensions(t_picture_4).x); }
        case 5u: { return f32(textureDimensions(t_picture_5).x); }
        case 6u: { return f32(textureDimensions(t_picture_6).x); }
        default: { return f32(textureDimensions(t_picture_7).x); }
    }
}

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) view_z: f32,
    @location(4) @interpolate(flat) index: u32,
    // Her room's irradiance where it hangs, and its share of the light there.
    @location(5) room: vec4<f32>,
    // The lamps' light on a card at its corners and at its middle; on a drop, all but two lamps'.
    @location(6) lamps: vec3<f32>,
    @location(7) @interpolate(flat) middle: vec3<f32>,
    // The two that light a drop the most, as `FewLamps` holds them.
    @location(8) @interpolate(flat) to_first: vec4<f32>,
    @location(9) @interpolate(flat) first: vec3<f32>,
    @location(10) @interpolate(flat) to_second: vec4<f32>,
    @location(11) @interpolate(flat) second: vec3<f32>,
};

// Her layer alone, not the open air's.
fn under_deck(layers: u32) -> bool {
    return (layers & 1u) == 0u && (layers & 2u) != 0u;
}

fn turned(c: vec2<f32>, a: f32) -> vec2<f32> {
    let cs = cos(a);
    let sn = sin(a);
    return vec2<f32>(c.x * cs - c.y * sn, c.x * sn + c.y * cs);
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5), vec2<f32>(0.5, -0.5), vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, -0.5), vec2<f32>(0.5, 0.5), vec2<f32>(-0.5, 0.5),
    );
    let index = drawn[ii];
    let s = sprites[index];
    let c = corners[vi];
    let at = s.at_size.xyz;
    let size = s.at_size.w;
    let axis = s.axis_rotation.xyz;
    let to_eye = normalize(g.camera_pos.xyz - at);
    var world: vec3<f32>;
    var n = to_eye;
    switch (s.kind.x) {
        case 1u: {
            let len = length(axis);
            let dir = axis / max(len, 1e-6);
            var side = cross(dir, to_eye);
            if (dot(side, side) < 1e-8) { side = cross(dir, vec3<f32>(0.0, 1.0, 0.0)); }
            side = normalize(side);
            world = at + dir * (c.y * len) + side * (c.x * size);
        }
        case 2u: {
            n = axis;
            var t = cross(n, vec3<f32>(0.0, 0.0, 1.0));
            if (dot(t, t) < 1e-6) { t = cross(n, vec3<f32>(1.0, 0.0, 0.0)); }
            t = normalize(t);
            let b = cross(n, t);
            let r = turned(c, s.axis_rotation.w);
            world = at + (t * r.x + b * r.y) * size;
            if (dot(n, to_eye) < 0.0) { n = -n; }
        }
        default: {
            let right = vec3<f32>(g.view[0][0], g.view[1][0], g.view[2][0]);
            let up = vec3<f32>(g.view[0][1], g.view[1][1], g.view[2][1]);
            let r = turned(c, s.axis_rotation.w);
            world = at + (right * r.x + up * r.y) * size;
        }
    }
    var o: VsOut;
    o.clip = g.view_proj * vec4<f32>(world, 1.0);
    o.world = world;
    o.normal = n;
    o.uv = s.tile.xy + vec2<f32>(c.x + 0.5, 0.5 - c.y) * s.tile.zw;
    o.view_z = -(g.view * vec4<f32>(world, 1.0)).z;
    o.index = index;
    o.room = vec4<f32>(0.0);
    // The sea's spray too, once it is thrown in at a hatch.
    if ((s.kind.y & 2u) != 0u) {
        let over = select(n, normalize(n + vec3<f32>(0.0, 1.5, 0.0)), s.kind.z == 2u);
        let room = room_lit(at, over, over, -to_eye, ALL_ROOMS);
        o.room = vec4<f32>(room.irr, room.w);
    }
    lamp_taps = CARD_TAPS;
    // What is flat is the first corner's of its triangle: the others need not find it.
    let tells = vi % 3u == 0u;
    let middle = pixel_under(g.view_proj * vec4<f32>(at, 1.0));
    let middle_z = -(g.view * vec4<f32>(at, 1.0)).z;
    if (s.kind.z == 1u) {
        if (tells) {
            let few = few_lamps(middle, middle_z, at, s.kind.y);
            o.to_first = few.to_first;
            o.first = few.first;
            o.to_second = few.to_second;
            o.second = few.second;
            o.middle = few.rest;
        }
        return o;
    }
    o.lamps = local_light_on_air(pixel_under(o.clip), o.view_z, world, n, 0.5, 0.5, 0.0, s.kind.y);
    if (tells) { o.middle = local_light_on_air(middle, middle_z, at, n, 0.5, 0.5, 0.0, s.kind.y); }
    return o;
}

fn sun_shadow(world: vec3<f32>, n: vec3<f32>, view_z: f32) -> f32 {
    if (view_z > g.cascade_splits[3]) { return 1.0; }
    let cascade = cascade_at(view_z);
    let texel_world = g.shadow_params.y * f32(1 << u32(cascade));
    return sun_tap(world + n * texel_world, cascade);
}

// What a match's sea throws is as deep as it is wide: on its flat card her shadow had steps.
fn sun_through(i: VsOut, s: SpriteU, n: vec3<f32>) -> f32 {
    if (!thrown_by_sea(s)) { return sun_shadow(i.world, n, i.view_z); }
    var lit = 0.0;
    // Nearer its middle too: half in her shadow, a lit strip of it was a stick over the sea.
    let near = mix(i.world, s.at_size.xyz, 0.6);
    for (var k = 0; k < 6; k++) {
        let off = (f32(k) + 0.5) / 6.0 - 0.5;
        lit += sun_shadow(near + n * (off * s.at_size.w), n, i.view_z) / 6.0;
    }
    return lit;
}

fn thrown_by_sea(s: SpriteU) -> bool {
    return s.kind.x == 1u && s.kind.y == 1u && s.kind.z == 0u && g.clock.w <= 0.5;
}

// Spray, mist and dust scatter forward: lit from behind they shine rather than go dark.
const THROUGH: f32 = 0.6;
// What a card's rough gloss adds to its colour under a lamp: soot is seen by little else.
const GLOSS: f32 = 0.02;
// Of a lamp's shadow, the taps a card's corner takes.
const CARD_TAPS: u32 = 4u;

// The reactive mask keeps TAA's history short under a card (ADR 0037).
struct SpriteOut {
    @location(0) color: vec4<f32>,
    @location(1) reactive: vec4<f32>,
};

@fragment
fn fs(i: VsOut) -> SpriteOut {
    let c = sprite_color(i);
    return SpriteOut(c, vec4<f32>(c.a, 0.0, 0.0, c.a));
}

// Where there is no reactive mask (a probe's face, FXAA).
@fragment
fn fs_plain(i: VsOut) -> @location(0) vec4<f32> {
    return sprite_color(i);
}

// Thrown water: clear where thin, its rims and lights bright, white only where it is thick.
const WET_ROUGH: f32 = 0.12;
const WET_CLEAR: f32 = 0.16;
const WET_WHITE: f32 = 0.6;
// A drop is a ball of water: turned over in it, what stands above it shows in its lower half.
const WET_IOR: f32 = 1.33;
const WET_LENS: f32 = 1.15;
const WET_OVER: vec2<f32> = vec2<f32>(-0.15, 0.4);
// A drop a few pixels wide has no leans left in its picture's mips: its means stand in.
const WET_SMALL: vec2<f32> = vec2<f32>(2.8, 4.2);
const WET_RIM_MEAN: f32 = 0.11;
const WET_LENS_MEAN: f32 = 0.42;
// Over a whole ball, Lambert's cosine, and half of it from behind.
const WET_ROUND_MEAN: f32 = 0.375;

// One lamp's light on a drop: its glint, and through `white` half as much from behind.
fn lamp_on_drop(to: vec4<f32>, light: vec3<f32>, n: vec3<f32>, v: vec3<f32>, white: f32) -> vec3<f32> {
    let nl = dot(n, to.xyz);
    if (nl <= 0.0) { return light * (0.5 * white * -nl / PI); }
    let h = normalize(v + to.xyz);
    let a = WET_ROUGH * WET_ROUGH;
    let wide = clamp(a + to.w, 0.0, 1.0);
    let f = f_schlick(vec3<f32>(0.04), max(dot(v, h), 0.0)).r;
    let glint = d_ggx(max(dot(n, h), 0.0), wide) * (a / wide) * (a / wide) * v_smith(max(dot(n, v), 1e-4), nl, a) * f;
    return light * (((1.0 - f) * white / PI + glint) * nl);
}

// `step`: how far over its picture a pixel goes.
fn water_color(i: VsOut, tex: vec4<f32>, a: f32, step: f32) -> vec4<f32> {
    let s = sprites[i.index];
    let layers = s.kind.y;
    let v = normalize(g.camera_pos.xyz - i.world);
    var x = turned(vec2<f32>(1.0, 0.0), s.axis_rotation.w);
    var y = turned(vec2<f32>(0.0, 1.0), s.axis_rotation.w);
    let right = vec3<f32>(g.view[0][0], g.view[1][0], g.view[2][0]);
    let up = vec3<f32>(g.view[0][1], g.view[1][1], g.view[2][1]);
    var along = right * y.x + up * y.y;
    var across = right * x.x + up * x.y;
    if (s.kind.x == 1u) {
        along = normalize(s.axis_rotation.xyz);
        across = normalize(cross(along, v) + vec3<f32>(1e-6, 0.0, 0.0));
    }
    let d = tex.rg * 2.0 - 1.0;
    let facing = sqrt(max(1.0 - dot(d, d), 0.0));
    let n = normalize(across * d.x + along * d.y + v * (facing + 0.05));
    let texel = step * picture_wide(s.kind.w);
    let small = smoothstep(WET_SMALL.x, WET_SMALL.y, log2(max(texel, 1.0)));
    let rim = mix(0.02 + 0.7 * pow(saturate(1.0 - facing), 2.5), WET_RIM_MEAN, small);
    let white = WET_WHITE * tex.b * tex.b;
    let off = min(length(d), 0.98);
    let bent = 2.0 * (asin(off) - asin(off / WET_IOR));
    let axis = (across * d.x + along * d.y) / max(off, 1e-3);
    let shows = -v * cos(bent) - axis * sin(bent);
    let lens = mix(smoothstep(WET_OVER.x, WET_OVER.y, shows.y), WET_LENS_MEAN, small);

    let sky = select(1.0, g.sky_params.w, under_deck(layers));
    let round = mix(sh_irradiance(n) * sky, i.room.rgb, i.room.w) / PI;
    let l = normalize(g.sun_dir.xyz);
    let sun = g.sun_color.rgb * sun_shadow(i.world, v, i.view_z);
    let glint = pow(max(dot(n, normalize(v + l)), 0.0), 60.0);
    var lit = round * (rim * (0.8 + 0.8 * n.y) + white + WET_LENS * lens) + sun * (glint * 0.5 + white * (0.5 + 0.5 * dot(n, l)) / PI);
    lit += lamp_on_drop(i.to_first, i.first, n, v, white) + lamp_on_drop(i.to_second, i.second, n, v, white);
    lit += i.middle * (white * WET_ROUND_MEAN / PI);
    // Over white, its colour is the sun's light come through it: a film's great splash from behind.
    lit += sun * THROUGH * max(s.colour.rgb - 1.0, vec3<f32>(0.0)) * (WET_CLEAR + rim + white) / PI;
    lit = apply_fog_lit(lit, i.world, sky);
    let shown = min(lit * pre_exposure(), vec3<f32>(60000.0));
    // On the lens itself a drop would be a disc as wide as a hand.
    let near = smoothstep(0.5, 1.7, i.view_z);
    // Its picture's mips lose its round too: a small drop would be a square.
    let round_off = mix(1.0, 1.0 - smoothstep(0.45, 1.05, length(i.uv * 2.0 - 1.0)), small);
    return vec4<f32>(shown * a, a * clamp(WET_CLEAR + rim + white + lens, 0.0, 1.0)) * (near * round_off);
}

// Light goes about in froth: it is lit as from over it, however its lump leans.
const FROTH_WHITE: vec2<f32> = vec2<f32>(0.42, 0.9);
const FROTH_UP: f32 = 0.7;
// Wet: a lamp glints on it as on the water it is made of.
const FROTH_ROUGH: f32 = 0.3;
const FROTH_F0: f32 = 0.04;

fn froth_color(i: VsOut, tex: vec4<f32>, a: f32, step: f32) -> vec4<f32> {
    let s = sprites[i.index];
    // Of a drop a few pixels wide its picture's mips keep no round: it was a little bar.
    let small = smoothstep(WET_SMALL.x, WET_SMALL.y, log2(max(step * picture_wide(s.kind.w), 1.0)));
    let off = length((i.uv - s.tile.xy) / s.tile.zw * 2.0 - 1.0);
    let round_off = mix(1.0, 1.0 - smoothstep(0.45, 1.05, off), small * f32(g.clock.w <= 0.5));
    let layers = s.kind.y;
    let v = normalize(g.camera_pos.xyz - i.world);
    let right = vec3<f32>(g.view[0][0], g.view[1][0], g.view[2][0]);
    let up = vec3<f32>(g.view[0][1], g.view[1][1], g.view[2][1]);
    let lean = turned(tex.rg * 2.0 - 1.0, s.axis_rotation.w);
    let n = normalize(right * lean.x + up * lean.y + 0.6 * v + vec3<f32>(0.0, FROTH_UP, 0.0));
    // No two lumps hold as much air, and each is darker under than over.
    let airy = fract(sin(s.axis_rotation.w * 43.7) * 917.3);
    let under = 0.75 + 0.25 * smoothstep(-0.6, 0.5, lean.y);
    let albedo = vec3<f32>(mix(FROTH_WHITE.x, FROTH_WHITE.y, tex.b) * mix(0.8, 1.15, airy) * under);
    let sky = select(1.0, g.sky_params.w, under_deck(layers));
    let l = normalize(g.sun_dir.xyz);
    let sun = g.sun_color.rgb * sun_shadow(i.world, v, i.view_z) * (0.5 + 0.5 * dot(n, l));
    var lit = albedo / PI * (mix(sh_irradiance(n) * sky, i.room.rgb, i.room.w) + sun);
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, n, n, v, vec3<f32>(FROTH_F0), albedo, FROTH_ROUGH, layers);
    lit = apply_fog_lit(lit, i.world, sky);
    let shown = min(lit * pre_exposure(), vec3<f32>(60000.0));
    return vec4<f32>(shown, 1.0) * (a * round_off * smoothstep(0.5, 1.7, i.view_z));
}

// How far before what stands behind it a card thins, of its width, and at most in metres.
const THINS: vec2<f32> = vec2<f32>(0.22, 0.7);

fn thinned(i: VsOut, s: SpriteU) -> f32 {
    // Smoke, dust and what a match's sea throws are deep, their cards flat: a wall would cut them.
    let deep = s.kind.x == 0u || thrown_by_sea(s);
    if (!deep || s.kind.z != 0u || capturing()) { return 1.0; }
    let behind = ss_depth(vec2<i32>(i.clip.xy));
    if (behind <= 0.0) { return 1.0; }
    let gap = ss_view_depth(behind) - i.view_z;
    return smoothstep(0.0, min(THINS.x * s.at_size.w, THINS.y), gap);
}

// A card turned to the eye stands for a ball: with the light from its side, half of that is lit.
fn on_ball(facing: f32) -> f32 {
    let off = acos(clamp(facing, -1.0, 1.0));
    return (sin(off) + (PI - off) * facing) / PI;
}

// How far what the sea throws whitens a low sun's light and a high one's.
const SPRAY_SUN: vec2<f32> = vec2<f32>(0.45, 0.0);

fn sprite_color(i: VsOut) -> vec4<f32> {
    let s = sprites[i.index];
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    let tex = picture(s.kind.w, i.uv, dx, dy);
    let a = clamp(tex.a * s.colour.a, 0.0, 1.0) * thinned(i, s);
    if (a < 1.0 / 512.0) { discard; }
    let step = max(length(dx), length(dy));
    if (s.kind.z == 1u) { return water_color(i, tex, a, step); }
    if (s.kind.z == 2u) { return froth_color(i, tex, a, step); }
    let albedo = tex.rgb * s.colour.rgb;
    let layers = s.kind.y;
    let n = normalize(i.normal);
    let l = normalize(g.sun_dir.xyz);

    let nl = dot(n, l);
    let flat_lit = max(nl, 0.0) + THROUGH * max(-nl, 0.0);
    // By a film's key alone: as a ball, a match's coal smoke goes tan in the sun.
    let as_ball = g.clock.w > 0.5 && s.kind.x != 2u;
    let sunlit = select(flat_lit, on_ball(nl) + THROUGH * on_ball(-nl), as_ball);
    // As the foam it falls on: gold over that, a burst at dusk was another water.
    let sun = select(g.sun_color.rgb, foam_sun(SPRAY_SUN), thrown_by_sea(s));
    var col = albedo / PI * sun * sunlit * sun_through(i, s, n);
    let off = (i.uv - s.tile.xy) / s.tile.zw * 2.0 - 1.0;
    let lamps = mix(i.lamps, i.middle, saturate((1.0 - off.x * off.x) * (1.0 - off.y * off.y)));
    col += (0.96 * albedo + GLOSS) * lamps;
    let sky = select(1.0, g.sky_params.w, under_deck(layers));
    col += albedo * mix(sh_irradiance(n) * sky, i.room.rgb, i.room.w) / PI;
    col = apply_fog_lit(col, i.world, sky);

    // Spray glows for the day behind it: in her rooms it would be a lamp.
    let glows = select(1.0 - i.room.w, 1.0, under_deck(layers));
    let shown = min(col * pre_exposure(), vec3<f32>(60000.0)) + s.glow.rgb * glows;
    return vec4<f32>(shown * a, a);
}

// Imported after the stages that use it.
#import lights
