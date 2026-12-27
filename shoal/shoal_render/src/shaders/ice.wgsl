// Ice over a material (ADR 0031, 0049); light through it after Barré-Brisebois and Bouchard.

#import common
#import material
#import shadow_map
#import plated
#import plating
#import shadows
#import shading_models

// `ice_carving::CARRIER` in tangent w, ±1 crease to edge; its sign the bitangent's way, as ever.
const ICE_CARRIER: f32 = 2.0;
// Per metre, red first: cyan through a thin edge, blue through a thick one.
const ICE_EXTINCTION: vec3<f32> = vec3<f32>(1.6, 0.42, 0.22);
const ICE_BARE: vec3<f32> = vec3<f32>(0.3, 0.55, 0.68);
const ICE_WET_TINT: vec3<f32> = vec3<f32>(0.22, 0.44, 0.55);
const ICE_SNOW_ROUGH: f32 = 0.82;
const ICE_BARE_ROUGH: f32 = 0.32;
const ICE_WET_ROUGH: f32 = 0.06;
const ICE_CREASE_ROUGH: f32 = 0.45;
// Light through it: wrap past n.l's terminator, back spread, gathering toward an eye sunward.
const ICE_WRAP: f32 = 0.4;
const ICE_WRAP_SHARE: f32 = 0.5;
const ICE_BACK: f32 = 0.35;
const ICE_FORWARD: f32 = 1.0;
const ICE_GATHER: f32 = 6.0;
const ICE_BEND: f32 = 0.4;
// Metres, guessed where the shadow map cannot tell.
const ICE_THICK: f32 = 2.0;
const ICE_THIN: f32 = 0.25;
const ICE_SKY_THROUGH: f32 = 0.4;
// Cells in metres; the gain is F over the lobe's solid angle, about 1 % of the sun overall.
const ICE_GLINT_CELL: f32 = 0.02;
const ICE_GLINT_SHARE: f32 = 0.3;
const ICE_GLINT_CELL_WIDE: f32 = 0.09;
const ICE_GLINT_TILT: f32 = 0.35;
const ICE_GLINT_FROM: f32 = 0.994;
const ICE_GLINT_FULL: f32 = 0.9992;
const ICE_GLINT_GAIN: f32 = 2.5;

// (0..1, d/dx, d/dy).
fn ice_noise(p: vec2<f32>) -> vec3<f32> {
    let c = floor(p);
    let f = p - c;
    let s = f * f * (3.0 - 2.0 * f);
    let ds = 6.0 * f * (1.0 - f);
    let i = vec2<i32>(c);
    let a = plate_rand(i);
    let b = plate_rand(i + vec2<i32>(1, 0));
    let d = plate_rand(i + vec2<i32>(0, 1));
    let e = plate_rand(i + vec2<i32>(1, 1));
    let k = a - b - d + e;
    let value = a + (b - a) * s.x + (d - a) * s.y + k * s.x * s.y;
    return vec3<f32>(value, ds * vec2<f32>(b - a + k * s.y, d - a + k * s.x));
}

fn is_ice() -> bool {
    return mat.plate.x < 0.0;
}

// The bitangent's way from tangent w, in which ice and cloth carry more.
fn handed(w: f32) -> f32 {
    return select(w, sign(w), is_ice() || u32(mat.shading.x + 0.5) == SHADE_CLOTH);
}

// `Ice::ACROSS` and `Ice::SIDES`, which tell a corner where its other side's picture is.
const ICE_ACROSS: f32 = 128.0;
const ICE_SIDES: f32 = 8.0;

// Laid from one side alone, a picture is cut off sharp where the ice turns to the next.
struct OtherSide {
    uv: vec2<f32>,
    dx: vec2<f32>,
    dy: vec2<f32>,
    // The ways its picture's right and its head lie in the world.
    right: vec3<f32>,
    up: vec3<f32>,
    share: f32,
};

// Needs uniform control flow (screen-space derivatives).
fn other_side(own: vec2<f32>, uv1: vec2<f32>, w: f32, world: vec3<f32>, n: vec3<f32>) -> OtherSide {
    let lies = u32(abs(w) / ICE_SIDES);
    let third = (uv1.x - 0.5) * ICE_ACROSS * mat.uv_xform.x;
    var o: OtherSide;
    o.uv = vec2<f32>(third, own.y);
    if (lies == 2u) { o.uv = vec2<f32>(third, own.x); }
    if (lies == 3u) { o.uv = vec2<f32>(own.x, third); }
    if (lies == 4u) { o.uv = vec2<f32>(own.y, third); }
    o.dx = dpdx(o.uv);
    o.dy = dpdy(o.uv);
    let ahead = dpdx(world);
    let down = dpdy(world);
    // The face's own frame (Schüler), the way round the screen has it.
    let turned = sign(dot(n, cross(ahead, down)));
    let across = cross(down, n) * turned;
    let along = cross(n, ahead) * turned;
    o.right = normalize(across * o.dx.x + along * o.dy.x + vec3<f32>(1e-9, 0.0, 0.0));
    o.up = -normalize(across * o.dx.y + along * o.dy.y + vec3<f32>(1e-9, 0.0, 0.0));
    o.share = select(0.0, uv1.y, lies > 0u);
    return o;
}

// `nxy` along `t` and `b`, with the other side's normals leant in by its share.
fn other_leans(o: OtherSide, nxy: vec2<f32>, t: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let there = textureSampleGrad(t_normal, s_mat, o.uv, o.dx, o.dy).xy * 2.0 - 1.0;
    let leant = o.right * there.x + o.up * there.y;
    return mix(nxy, vec2<f32>(dot(leant, t), dot(leant, b)), o.share);
}

// `other`: the share of its other side's picture, 0 where it has none.
fn detail_at(uv: vec2<f32>, high: f32, world: vec3<f32>, normal: vec3<f32>, carrier: f32, other: f32) -> Plated {
    // Derivatives before any branch.
    let fw = fwidth(uv);
    if (is_ice()) {
        return ice_at(uv, fw, world, normal, carrier, other);
    }
    return plating_at(uv, high, normal, carrier);
}

// Metres past the nearest surface toward the sun.
fn ice_path_tap(c: i32, px: vec2<i32>, z: f32) -> f32 {
    let size = vec2<i32>(textureDimensions(shadow_map));
    let d = textureLoad(shadow_map, clamp(px, vec2<i32>(0), size - 1), c, 0);
    return max(z - d, 0.0) * cascade_depth(c);
}

// Metres the sun's light has run through to `world`; negative where no cascade holds it.
fn ice_sun_path(world: vec3<f32>, view_z: f32) -> f32 {
    if (view_z > g.cascade_splits[3] || g.sun_color.w < 0.5) { return -1.0; }
    var c = 3;
    for (var k = 0; k < 4; k = k + 1) {
        if (view_z < g.cascade_splits[k]) { c = k; break; }
    }
    let lp = g.cascade_vp[c] * vec4<f32>(world, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return -1.0; }
    let at = uv * vec2<f32>(textureDimensions(shadow_map)) - 0.5;
    let px = vec2<i32>(floor(at));
    let f = at - floor(at);
    let a = ice_path_tap(c, px, ndc.z);
    let b = ice_path_tap(c, px + vec2<i32>(1, 0), ndc.z);
    let d = ice_path_tap(c, px + vec2<i32>(0, 1), ndc.z);
    let e = ice_path_tap(c, px + vec2<i32>(1, 1), ndc.z);
    return mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
}

// How much of a pixel `foot` across a flake turned to the half vector `h` fills.
fn ice_glint(p: vec2<f32>, foot: f32, cell: f32, n: vec3<f32>, t: vec3<f32>, b: vec3<f32>, h: vec3<f32>) -> f32 {
    let fade = 1.0 - smoothstep(0.3 * cell, cell, foot);
    if (fade <= 0.0) { return 0.0; }
    let q = p / cell;
    let c = vec2<i32>(floor(q));
    let f = q - floor(q);
    let r0 = plate_rand(c + vec2<i32>(7919, 104729));
    let r1 = plate_rand(c + vec2<i32>(-31337, 7));
    let r2 = plate_rand(c + vec2<i32>(523, -9001));
    let r3 = plate_rand(c + vec2<i32>(12007, 4421));
    let r4 = plate_rand(c + vec2<i32>(-6007, 33331));
    let middle = vec2<f32>(0.25) + 0.5 * vec2<f32>(r0, r1);
    let size = 0.22 + 0.1 * r2;
    let disc = (1.0 - smoothstep(0.6 * size, size, length(f - middle)))
        * step(r4, ICE_GLINT_SHARE);
    let lean = (vec2<f32>(r2, r3) * 2.0 - 1.0) * ICE_GLINT_TILT;
    let m = normalize(n + t * lean.x + b * lean.y);
    let caught = smoothstep(ICE_GLINT_FROM, ICE_GLINT_FULL, dot(m, h));
    return caught * disc * fade;
}

fn ice_at(uv: vec2<f32>, fw: vec2<f32>, world: vec3<f32>, n: vec3<f32>, carrier: f32, other: f32) -> Plated {
    var o = plated_none();
    let grain = max(-mat.plate.x, 1e-4);
    let relief = mat.plate.y;
    let blue = mat.plate.z;
    let glaze = mat.plate.w;
    let band = max(mat.plate_run.x, 1e-3);
    let wet_dark = mat.plate_run.y;
    let through = mat.plate_run.z;
    let snowy = mat.plate_run.w;
    let sparkle = mat.grime.w;
    let scale = max(abs(mat.uv_xform.xy), vec2<f32>(1e-6));
    let p = (uv - mat.uv_xform.zw) / scale;
    // Metres a pixel spans.
    let foot = max(max(fw.x / scale.x, fw.y / scale.y), 1e-6);

    // Its own noise breaks off where the sides meet: it is let go there.
    let settled = 1.0 - 2.0 * min(other, 0.5);
    let c = clamp(abs(carrier) % ICE_SIDES - ICE_CARRIER, -1.0, 1.0);
    let crease = smoothstep(0.05, 0.8, -c);
    let edge = smoothstep(0.05, 0.8, c);
    let snow = snowy * smoothstep(0.3, 0.8, n.y) * (1.0 - 0.7 * crease);
    let rag = (plate_noise(p * 0.8) - 0.5) * settled;
    let wet = 1.0 - smoothstep(0.35 * band, band, world.y + 0.4 * band * rag);

    // Grain at three sizes, each faded as a pixel outgrows it; a·s·noise(p / s) leans by a·noise'.
    let g0 = ice_noise(p / (6.0 * grain) + vec2<f32>(3.1, 7.7));
    let g1 = ice_noise(p / grain);
    let g2 = ice_noise(p / (0.4 * grain) + vec2<f32>(17.0, 5.0));
    let k0 = 1.0 - smoothstep(1.5 * grain, 6.0 * grain, foot);
    let k1 = 1.0 - smoothstep(0.25 * grain, grain, foot);
    let k2 = 1.0 - smoothstep(0.1 * grain, 0.4 * grain, foot);
    let ruffle = relief * (1.0 - wet) * mix(0.35, 1.0, snow) * settled;
    let slope = ruffle * (0.2 * k0 * g0.yz + 0.15 * k1 * g1.yz + 0.12 * k2 * g2.yz);
    o.slope = slope;

    let speck = mix(0.5, g1.x, k1 * settled);
    let streak = mix(0.5, plate_noise(p * vec2<f32>(0.35, 1.6)), settled);
    let snow_col = mat.base_color.rgb * (1.0 + 0.1 * (speck - 0.5));
    let bare_col = mix(mat.base_color.rgb, ICE_BARE * (0.9 + 0.2 * streak), glaze);
    var albedo = mix(bare_col, snow_col, snow);
    albedo = mix(albedo, ICE_WET_TINT, wet * wet_dark);
    o.paint = vec4<f32>(albedo, 1.0);
    o.grime = clamp(blue * crease, 0.0, 1.0);
    // Snow rougher where its grain is too fine to draw.
    var rough = mix(ICE_BARE_ROUGH * (0.75 + 0.5 * streak), ICE_SNOW_ROUGH, snow);
    rough = mix(rough, ICE_CREASE_ROUGH, crease);
    rough = mix(rough, ICE_WET_ROUGH, wet) + 0.1 * ruffle * (1.0 - k1) * snow;
    o.finish = vec3<f32>(clamp(rough, 0.04, 1.0), 0.0, 1.0);
    o.ao = 1.0 - 0.55 * crease;

    let l = normalize(g.sun_dir.xyz);
    let v = normalize(g.camera_pos.xyz - world);
    let view_z = -(g.view * vec4<f32>(world, 1.0)).z;
    let nl = dot(n, l);
    let lit = g.sun_color.rgb * cloud_sun_shadow(world);

    let guess = mix(ICE_THICK, ICE_THIN, edge) * (1.0 + crease);
    let mapped = ice_sun_path(world, view_z);
    let path = select(guess, mapped, mapped >= 0.0);
    let came = exp(-ICE_EXTINCTION * path);
    let wrap = ICE_WRAP_SHARE * (max((nl + ICE_WRAP) / (1.0 + ICE_WRAP), 0.0) - max(nl, 0.0));
    let back = ICE_BACK * clamp(-nl, 0.0, 1.0);
    let turned = 1.0 - smoothstep(-0.2, 0.2, nl);
    let gather = pow(clamp(dot(v, -normalize(l + ICE_BEND * n)), 0.0, 1.0), ICE_GATHER);
    let sun_through = came * lit * (wrap + back + ICE_FORWARD * gather * turned);
    let sky_through = exp(-ICE_EXTINCTION * guess) * sh_irradiance(-n) * ICE_SKY_THROUGH;
    o.glow = through * (sun_through + sky_through) / PI * (1.0 - 0.6 * snow) * (1.0 - 0.5 * wet);

    if (sparkle > 0.0 && nl > 0.0) {
        let h = normalize(v + l);
        let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.9);
        let t = normalize(cross(up, n));
        let b = cross(n, t);
        let fine = ice_glint(p, foot, ICE_GLINT_CELL, n, t, b, h);
        let wide = ice_glint(p + vec2<f32>(0.37, 0.61), foot, ICE_GLINT_CELL_WIDE, n, t, b, h);
        let on = (1.0 - wet) * (1.0 - crease) * mix(0.5, 1.0, snow);
        o.glint = sparkle * ICE_GLINT_GAIN * on * max(fine, 0.6 * wide);
    }
    return o;
}
