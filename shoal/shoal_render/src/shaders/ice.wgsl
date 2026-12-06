// Ice laid over a material (ADR 0031, `Ice` in lib.rs): an iceberg's snow, glazed faces, blue
// creases, wet band and the light coming through it, worked out per fragment from its place
// in metres, its height over the sea and how its mesh curves there. Snow lies granular and
// rough on what faces up; steep and overhanging faces are bare ice, smoother and blue-white;
// creases and crevasses go deep blue and are shaded; within `band` of the sea it is wet, darker
// and smooth; and light wraps past its terminator and comes through it toward the eye, blue-
// green, most through its thin edges. Appended to pbr.wgsl after plating.wgsl (`pbr_source`);
// `mat` is its material, whose plate holds the ice's strengths when its first is negative (a
// strake never is).
//
// Its mesh carries each corner's curve in its tangent's w, ICE_CARRIER plus a number from -1
// (deep in a crease) to 1 (a thin, sharp edge). Its material has no normal map, so pbr.wgsl's
// bitangent, n x t times that w, only scales the slope it is given along v: `ice_at` divides
// it back out.

// What a corner's curve rides on in its tangent's w (drawing's `ice_carving::CARRIER`).
const ICE_CARRIER: f32 = 2.0;
// The colour light comes through ice in (linear): blue-green.
const ICE_THROUGH: vec3<f32> = vec3<f32>(0.16, 0.62, 0.62);
// How far past the terminator light wraps round into it (of n.l), and how tightly the sun seen
// through it gathers about the sun's direction.
const ICE_WRAP: f32 = 0.6;
const ICE_GATHER: f32 = 4.0;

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
    return plating_at(uv, normal);
}

fn ice_at(uv: vec2<f32>, fw: vec2<f32>, world: vec3<f32>, n: vec3<f32>, carrier: f32) -> Plated {
    var o = Plated(vec2<f32>(0.0), 1.0, 0.0, 0.0, 1.0, vec3<f32>(0.0));
    let grain = max(-mat.plate.x, 1e-4);
    let relief = mat.plate.y;
    let blue = mat.plate.z;
    let glaze = mat.plate.w;
    let band = max(mat.plate_run.x, 1e-3);
    let wet_dark = mat.plate_run.y;
    let through = mat.plate_run.z;
    let snowy = mat.plate_run.w;
    let scale = max(abs(mat.uv_xform.xy), vec2<f32>(1e-6));
    let p = (uv - mat.uv_xform.zw) / scale;
    // How many metres a pixel spans.
    let foot = max(max(fw.x / scale.x, fw.y / scale.y), 1e-6);

    let c = clamp(carrier - ICE_CARRIER, -1.0, 1.0);
    let crease = smoothstep(0.05, 0.8, -c);
    let edge = smoothstep(0.05, 0.8, c);
    // Snow lies on what faces up; the rest is bare ice.
    let snow = snowy * smoothstep(0.3, 0.8, n.y);
    let bare = 1.0 - snow;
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
    let ruffle = relief * (1.0 - wet) * mix(0.4, 1.0, snow);
    let slope = ruffle * (0.2 * k0 * g0.yz + 0.15 * k1 * g1.yz + 0.12 * k2 * g2.yz);
    o.slope = vec2<f32>(slope.x, slope.y / max(abs(carrier), 1e-3));

    // Speckled snow, darker wet.
    let speck = mix(0.5, g1.x, k1);
    o.tone = (1.0 + 0.1 * snow * (speck - 0.5)) * (1.0 - wet_dark * wet);
    // Deep blue in creases, blue-white on bare faces (streaked), bluer polished at the sea.
    let streak = plate_noise(p * vec2<f32>(0.35, 1.6));
    let glassy = glaze * bare * (0.2 + 0.15 * streak);
    o.grime = clamp(blue * crease + glassy + 0.3 * glaze * wet, 0.0, 1.0);
    // Rough snow (rougher where its grain is too fine to draw), smoother bare and wet ice.
    o.rough = 0.35 * snow - 0.15 * glaze * bare - 0.15 * crease - 0.4 * wet
        + 0.12 * ruffle * (1.0 - k1);
    o.ao = 1.0 - 0.5 * crease;

    // Light through it: wrapped past its terminator, and the sun seen through it, brightest
    // through thin edges and down crevasses; less through snow.
    let l = normalize(g.sun_dir.xyz);
    let v = normalize(g.camera_pos.xyz - world);
    let nl = dot(n, l);
    let wrap = max((nl + ICE_WRAP) / (1.0 + ICE_WRAP), 0.0) - max(nl, 0.0);
    let behind = pow(clamp(dot(v, -normalize(l + 0.5 * n)), 0.0, 1.0), ICE_GATHER);
    let thin = 0.25 + 0.75 * edge + 0.5 * crease;
    let lit = g.sun_color.rgb * cloud_sun_shadow(world);
    o.glow = through * ICE_THROUGH / PI * lit * (0.5 * wrap + behind * thin) * (1.0 - 0.6 * snow);
    return o;
}
