// Sprites: lit, transparent cards, premultiplied alpha, depth tested and never written.

#import common

#import rooms

#import shadow_map

struct SpriteU {
    at_size: vec4<f32>,
    axis_rotation: vec4<f32>,
    colour: vec4<f32>,
    glow: vec4<f32>,
    tile: vec4<f32>,
    kind: vec4<u32>,     // x shape (0 facing, 1 stretched, 2 lying), y layers, z 1 water, 2 froth
};
@group(1) @binding(0) var<storage, read> sprites: array<SpriteU>;
@group(1) @binding(1) var t_sprite: texture_2d<f32>;
@group(1) @binding(2) var s_sprite: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) view_z: f32,
    @location(4) @interpolate(flat) index: u32,
    // Her room's irradiance where it hangs, and its share of the light there.
    @location(5) room: vec4<f32>,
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
    let s = sprites[ii];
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
    o.index = ii;
    o.room = vec4<f32>(0.0);
    // The sea's spray too, once it is thrown in at a hatch.
    if ((s.kind.y & 2u) != 0u) {
        let over = select(n, normalize(n + vec3<f32>(0.0, 1.5, 0.0)), s.kind.z == 2u);
        let room = room_lit(at, over, over, -to_eye);
        o.room = vec4<f32>(room.irr, room.w);
    }
    return o;
}

fn sun_shadow(world: vec3<f32>, n: vec3<f32>, view_z: f32) -> f32 {
    var cascade = 3;
    for (var i = 0; i < 4; i = i + 1) {
        if (view_z < g.cascade_splits[i]) { cascade = i; break; }
    }
    if (view_z > g.cascade_splits[3]) { return 1.0; }
    let texel_world = g.shadow_params.y * f32(1 << u32(cascade));
    let lp = g.cascade_vp[cascade] * vec4<f32>(world + n * texel_world, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return 1.0; }
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, cascade, ndc.z);
}

// Spray, mist and dust scatter forward: lit from behind they shine rather than go dark.
const THROUGH: f32 = 0.6;

// The reactive mask keeps TAA's history short under a card (ADR 0037).
struct SpriteOut {
    @location(0) color: vec4<f32>,
    @location(1) reactive: vec4<f32>,
};

@fragment
fn fs(i: VsOut) -> SpriteOut {
    let c = sprite_color(i);
    return SpriteOut(c, vec4<f32>(c.a));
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

fn water_color(i: VsOut, tex: vec4<f32>, a: f32) -> vec4<f32> {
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
    let texel = max(length(dpdx(i.uv)), length(dpdy(i.uv))) * f32(textureDimensions(t_sprite).x);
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
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, n, n, v, vec3<f32>(0.04), vec3<f32>(white), WET_ROUGH, layers);
    lit += 0.5 * local_light_radiance(i.clip.xy, i.view_z, i.world, -n, -n, v, vec3<f32>(0.0), vec3<f32>(white), 0.9, layers);
    lit = apply_fog_lit(lit, i.world, sky);
    let shown = min(lit * pre_exposure(), vec3<f32>(60000.0));
    // On the lens itself a drop would be a disc as wide as a hand.
    let near = smoothstep(0.5, 1.7, i.view_z);
    // Its picture's mips lose its round too: a small drop would be a square.
    let round_off = mix(1.0, 1.0 - smoothstep(0.45, 1.05, length(i.uv * 2.0 - 1.0)), small);
    return vec4<f32>(shown * a, a * clamp(WET_CLEAR + rim + white + lens, 0.0, 1.0)) * (near * round_off);
}

// Light goes about in froth: it is lit as from over it, however its lump leans.
const FROTH_WHITE: vec2<f32> = vec2<f32>(0.5, 0.75);
const FROTH_UP: f32 = 1.0;

fn froth_color(i: VsOut, tex: vec4<f32>, a: f32) -> vec4<f32> {
    let s = sprites[i.index];
    let layers = s.kind.y;
    let v = normalize(g.camera_pos.xyz - i.world);
    let right = vec3<f32>(g.view[0][0], g.view[1][0], g.view[2][0]);
    let up = vec3<f32>(g.view[0][1], g.view[1][1], g.view[2][1]);
    let lean = turned(tex.rg * 2.0 - 1.0, s.axis_rotation.w);
    let n = normalize(right * lean.x + up * lean.y + 0.6 * v + vec3<f32>(0.0, FROTH_UP, 0.0));
    let albedo = vec3<f32>(mix(FROTH_WHITE.x, FROTH_WHITE.y, tex.b));
    let sky = select(1.0, g.sky_params.w, under_deck(layers));
    let l = normalize(g.sun_dir.xyz);
    let sun = g.sun_color.rgb * sun_shadow(i.world, v, i.view_z) * (0.5 + 0.5 * dot(n, l));
    var lit = albedo / PI * (mix(sh_irradiance(n) * sky, i.room.rgb, i.room.w) + sun);
    lit += local_light_radiance(i.clip.xy, i.view_z, i.world, n, n, v, vec3<f32>(0.02), albedo, 0.9, layers);
    lit = apply_fog_lit(lit, i.world, sky);
    let shown = min(lit * pre_exposure(), vec3<f32>(60000.0));
    return vec4<f32>(shown, 1.0) * (a * smoothstep(0.5, 1.7, i.view_z));
}

fn sprite_color(i: VsOut) -> vec4<f32> {
    let s = sprites[i.index];
    let tex = textureSample(t_sprite, s_sprite, i.uv);
    let a = clamp(tex.a * s.colour.a, 0.0, 1.0);
    if (a < 1.0 / 512.0) { discard; }
    if (s.kind.z == 1u) { return water_color(i, tex, a); }
    if (s.kind.z == 2u) { return froth_color(i, tex, a); }
    let albedo = tex.rgb * s.colour.rgb;
    let layers = s.kind.y;
    let n = normalize(i.normal);
    let v = normalize(g.camera_pos.xyz - i.world);
    let l = normalize(g.sun_dir.xyz);

    let nl = dot(n, l);
    let sunlit = max(nl, 0.0) + THROUGH * max(-nl, 0.0);
    var col = albedo / PI * g.sun_color.rgb * sunlit * sun_shadow(i.world, n, i.view_z);
    col += 0.5 * local_light_radiance(i.clip.xy, i.view_z, i.world, n, n, v, vec3<f32>(0.04), albedo, 0.9, layers);
    col += 0.5 * local_light_radiance(i.clip.xy, i.view_z, i.world, -n, -n, v, vec3<f32>(0.04), albedo, 0.9, layers);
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
