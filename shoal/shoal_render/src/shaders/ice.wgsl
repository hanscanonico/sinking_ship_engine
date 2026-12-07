// Ice laid over a material (ADR 0031, 0049; `Ice` in lib.rs): an iceberg's snow, bare glacial
// ice, blue creases, wet band, sparkle and the light coming through it, worked out per fragment
// from its place in metres, its height over the sea, how its mesh curves there and how far the
// sun's light has run through it to reach it. Appended to pbr.wgsl after plating.wgsl
// (`pbr_source`); `mat` is its material, whose plate holds the ice's strengths when its first is
// negative (a strake never is).
//
// - Snow lies granular, rough and white on what faces up (as much as `snow` says); the rest is
//   bare ice, its own albedo pale blue-cyan (ICE_BARE), streaked, glossy.
// - Creases and crevasses go deep blue (`deep`) and are shaded.
// - Within `band` of the sea it is wet: darker, bluer (ICE_WET_TINT), nearly a mirror.
// - Light through it (a cheap thick translucency, after Barré-Brisebois and Bouchard): the sun's
//   light that has run `path` metres through the ice comes out of the faces turned from the
//   sun, wrapped past their terminator, spread over their back and gathered toward an eye that
//   looks at the sun through it, each channel dimmed by Beer–Lambert with ICE_EXTINCTION, so it
//   comes out cyan through a thin edge and deep blue through a metre or two. `path` is read off
//   the sun's shadow map (the point's depth toward the sun less the nearest surface's), so thin
//   edges and spires glow and a thick body does not, and whatever else stands in the sun's way
//   (her hull) puts it out. Past the cascades, a guess from the mesh's curve. The sky's light
//   comes through it too, from the face's far side, over the guessed thickness.
// - Sparkle: flakes on the snow and the bare ice, a tiny mirror a cell leant at random, that
//   catch the sun as they turn to the half vector; two sizes, each faded out once a pixel
//   outgrows its cell, so nothing aliases (TAA smooths what is left within a pixel). Lit by
//   the sun past her shadows (pbr.wgsl's `glint`).
//
// Nothing here gives light of its own: every term is the sun's or the sky's, so at night (ADR
// 0042) the ice is as dark as the night is.
//
// Its mesh carries each corner's curve in its tangent's w, ICE_CARRIER plus a number from -1
// (deep in a crease) to 1 (a thin, sharp edge). Its material has no normal map, so pbr.wgsl's
// bitangent, n x t times that w, only scales the slope it is given along v: `ice_at` divides
// it back out.

// What a corner's curve rides on in its tangent's w (drawing's `ice_carving::CARRIER`).
const ICE_CARRIER: f32 = 2.0;
// How much of the light each channel loses a metre through ice (linear rgb, per metre): red
// first, so what comes through is cyan through a thin edge and blue through a thick one.
const ICE_EXTINCTION: vec3<f32> = vec3<f32>(1.6, 0.42, 0.22);
// Bare glacial ice's albedo, and wet ice's at the sea (linear).
const ICE_BARE: vec3<f32> = vec3<f32>(0.3, 0.55, 0.68);
const ICE_WET_TINT: vec3<f32> = vec3<f32>(0.22, 0.44, 0.55);
// Roughness: snow's, bare ice's (its streaks smoother), wet ice's, and a crease's.
const ICE_SNOW_ROUGH: f32 = 0.82;
const ICE_BARE_ROUGH: f32 = 0.32;
const ICE_WET_ROUGH: f32 = 0.06;
const ICE_CREASE_ROUGH: f32 = 0.45;
// Light through it: how far past its terminator the sun wraps round into it (of n.l) and how
// much of the wrapped light is let through; how much comes out spread over the faces turned
// from the sun; how much is gathered toward an eye looking at the sun through it, how tightly,
// and how far the face's normal bends the way it comes out.
const ICE_WRAP: f32 = 0.4;
const ICE_WRAP_SHARE: f32 = 0.5;
const ICE_BACK: f32 = 0.35;
const ICE_FORWARD: f32 = 1.0;
const ICE_GATHER: f32 = 6.0;
const ICE_BEND: f32 = 0.4;
// The thickness guessed where the shadow map cannot tell (metres): through a thick body and a
// thin edge; and the share of the sky's light through it from its far side.
const ICE_THICK: f32 = 2.0;
const ICE_THIN: f32 = 0.25;
const ICE_SKY_THROUGH: f32 = 0.4;
// Sparkle: the flakes' cells (metres), the share of cells that hold one, how far a flake's
// mirror leans off the face at most (of its normal), the cosine to the half vector over which
// one starts to and fully catches the sun, and how bright a flake caught is against the sun's
// light (F over its lobe's solid angle). On average some 1 % of the sun's light: a sparkle, not
// a sheen.
const ICE_GLINT_CELL: f32 = 0.02;
const ICE_GLINT_SHARE: f32 = 0.3;
const ICE_GLINT_CELL_WIDE: f32 = 0.09;
const ICE_GLINT_TILT: f32 = 0.35;
const ICE_GLINT_FROM: f32 = 0.994;
const ICE_GLINT_FULL: f32 = 0.9992;
const ICE_GLINT_GAIN: f32 = 2.5;

// Value noise with its gradient: (0..1, d/dx, d/dy), smooth between lattice points a unit apart.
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

// A material's detail at a fragment: its ice, its plating, or nothing. `uv` as the vertex stage
// passes it, `world` the fragment's place, `normal` its face's own in the world, `carrier` its
// tangent's w.
fn detail_at(uv: vec2<f32>, world: vec3<f32>, normal: vec3<f32>, carrier: f32) -> Plated {
    // Derivatives before any branch.
    let fw = fwidth(uv);
    if (mat.plate.x < 0.0) {
        return ice_at(uv, fw, world, normal, carrier);
    }
    return plating_at(uv, normal, carrier);
}

// One texel of the sun's shadow map: how far past the nearest surface toward the sun a point at
// depth `z` lies, metres, in cascade `c`.
fn ice_path_tap(c: i32, px: vec2<i32>, z: f32) -> f32 {
    let size = vec2<i32>(textureDimensions(shadow_map));
    let d = textureLoad(shadow_map, clamp(px, vec2<i32>(0), size - 1), c, 0);
    return max(z - d, 0.0) * cascade_depth(c);
}

// How far the sun's light has run through what stands between `world` and the sun, metres: the
// shadow map's nearest surface toward the sun, its four texels about the point blended, in the
// cascade its distance along the view `view_z` falls in. Negative where no cascade holds it.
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

// The sparkle of flakes in cells `cell` metres across at `p` (metres on the face), seen through
// a pixel `foot` across: 0..1, how much of the pixel a flake turned to the half vector `h` fills.
// `n` the face's normal, `t` and `b` across it.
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
    // A flake in some cells, somewhere in its cell, its mirror leant any way.
    let middle = vec2<f32>(0.25) + 0.5 * vec2<f32>(r0, r1);
    let size = 0.22 + 0.1 * r2;
    let disc = (1.0 - smoothstep(0.6 * size, size, length(f - middle)))
        * step(r4, ICE_GLINT_SHARE);
    let lean = (vec2<f32>(r2, r3) * 2.0 - 1.0) * ICE_GLINT_TILT;
    let m = normalize(n + t * lean.x + b * lean.y);
    let caught = smoothstep(ICE_GLINT_FROM, ICE_GLINT_FULL, dot(m, h));
    return caught * disc * fade;
}

fn ice_at(uv: vec2<f32>, fw: vec2<f32>, world: vec3<f32>, n: vec3<f32>, carrier: f32) -> Plated {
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
    // How many metres a pixel spans.
    let foot = max(max(fw.x / scale.x, fw.y / scale.y), 1e-6);

    let c = clamp(carrier - ICE_CARRIER, -1.0, 1.0);
    let crease = smoothstep(0.05, 0.8, -c);
    let edge = smoothstep(0.05, 0.8, c);
    // Snow lies on what faces up, not down a crease; the rest is bare ice.
    let snow = snowy * smoothstep(0.3, 0.8, n.y) * (1.0 - 0.7 * crease);
    // Wet up to `band` over the sea, its top edge ragged.
    let rag = plate_noise(p * 0.8) - 0.5;
    let wet = 1.0 - smoothstep(0.35 * band, band, world.y + 0.4 * band * rag);

    // The snow's grain: bumps at three sizes, each faded out as a pixel outgrows it. A bump
    // a·s·noise(p / s) leans the normal by a·noise'.
    let g0 = ice_noise(p / (6.0 * grain) + vec2<f32>(3.1, 7.7));
    let g1 = ice_noise(p / grain);
    let g2 = ice_noise(p / (0.4 * grain) + vec2<f32>(17.0, 5.0));
    let k0 = 1.0 - smoothstep(1.5 * grain, 6.0 * grain, foot);
    let k1 = 1.0 - smoothstep(0.25 * grain, grain, foot);
    let k2 = 1.0 - smoothstep(0.1 * grain, 0.4 * grain, foot);
    let ruffle = relief * (1.0 - wet) * mix(0.35, 1.0, snow);
    let slope = ruffle * (0.2 * k0 * g0.yz + 0.15 * k1 * g1.yz + 0.12 * k2 * g2.yz);
    o.slope = vec2<f32>(slope.x, slope.y / max(abs(carrier), 1e-3));

    // Its albedo: speckled snow; bare ice pale blue-cyan by `glaze`, streaked in its layers;
    // wet ice darker and bluer at the sea by `wet`. Creases toward `deep` by `blue`.
    let speck = mix(0.5, g1.x, k1);
    let streak = plate_noise(p * vec2<f32>(0.35, 1.6));
    let snow_col = mat.base_color.rgb * (1.0 + 0.1 * (speck - 0.5));
    let bare_col = mix(mat.base_color.rgb, ICE_BARE * (0.9 + 0.2 * streak), glaze);
    var albedo = mix(bare_col, snow_col, snow);
    albedo = mix(albedo, ICE_WET_TINT, wet * wet_dark);
    o.paint = vec4<f32>(albedo, 1.0);
    o.grime = clamp(blue * crease, 0.0, 1.0);
    // Rough snow (rougher where its grain is too fine to draw), glossy bare ice, its streaks
    // smoother, nearly a mirror where wet; creases in between.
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

    // How far the sun's light has come through it: off the shadow map, else a guess.
    let guess = mix(ICE_THICK, ICE_THIN, edge) * (1.0 + crease);
    let mapped = ice_sun_path(world, view_z);
    let path = select(guess, mapped, mapped >= 0.0);
    let came = exp(-ICE_EXTINCTION * path);
    // Out of the faces turned from the sun: wrapped past the terminator, spread over the back,
    // gathered toward an eye that looks at the sun through it.
    let wrap = ICE_WRAP_SHARE * (max((nl + ICE_WRAP) / (1.0 + ICE_WRAP), 0.0) - max(nl, 0.0));
    let back = ICE_BACK * clamp(-nl, 0.0, 1.0);
    let turned = 1.0 - smoothstep(-0.2, 0.2, nl);
    let gather = pow(clamp(dot(v, -normalize(l + ICE_BEND * n)), 0.0, 1.0), ICE_GATHER);
    let sun_through = came * lit * (wrap + back + ICE_FORWARD * gather * turned);
    // The sky's light from its far side, through as much as is guessed.
    let sky_through = exp(-ICE_EXTINCTION * guess) * sh_irradiance(-n) * ICE_SKY_THROUGH;
    o.glow = through * (sun_through + sky_through) / PI * (1.0 - 0.6 * snow) * (1.0 - 0.5 * wet);

    // Sparkle, two sizes of flake, on snow and bare ice over the wet.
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
