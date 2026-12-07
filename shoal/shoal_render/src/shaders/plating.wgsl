// Riveted plate laid over a material (ADR 0026, `Plating` in lib.rs), worked out from the
// fragment's place on it in metres: rivets along its seams, butts and frames, each plate dished
// between its frames and leaning a little its own way, and weathering — slow blotches, each
// plate's own tone and gloss, grime in the seams' crevices and streaked down from them, and a
// scum band either side of v = 0 (her boot line). Every line and rivet is filtered by how much
// of the plate a pixel spans, so far off they fade to their average and do not shimmer.
// Appended to pbr.wgsl (`pbr_source`); `mat` is its material.

struct Plated {
    // The height's gradient along u and v (the tangent and bitangent), to lean the normal by.
    slope: vec2<f32>,
    // The albedo times `tone`, then toward the material's grime colour by `grime`.
    tone: f32,
    grime: f32,
    // Added to the roughness.
    rough: f32,
    // The ambient occlusion times this.
    ao: f32,
    // Light added as it leaves (ice.wgsl's light through it, a livery's lit ports).
    glow: vec3<f32>,
    // A colour its picture is painted in instead of the material's (rgb), and how much (a): a
    // livery's (livery.wgsl).
    paint: vec4<f32>,
    // A roughness and a metalness taken instead of the paint's (x, y), and how much (z).
    finish: vec3<f32>,
    // The sun's light sent back as sparkle, times the sun's light past her shadows (ice.wgsl's
    // flakes).
    glint: f32,
};

// PCG's output permutation.
fn plate_hash(x: u32) -> u32 {
    let s = x * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// 0..1 at a lattice point.
fn plate_rand(c: vec2<i32>) -> f32 {
    let h = plate_hash(bitcast<u32>(c.x) ^ plate_hash(bitcast<u32>(c.y) + 0x9e3779b9u));
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

// Value noise, 0..1, smooth between lattice points a unit apart.
fn plate_noise(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = p - c;
    let s = f * f * (3.0 - 2.0 * f);
    let i = vec2<i32>(c);
    let a = plate_rand(i);
    let b = plate_rand(i + vec2<i32>(1, 0));
    let d = plate_rand(i + vec2<i32>(0, 1));
    let e = plate_rand(i + vec2<i32>(1, 1));
    return mix(mix(a, b, s.x), mix(d, e, s.x), s.y);
}

// A row of rivet heads along a line, `pitch` apart: `x` along it, `d` off it, `r` a head's
// radius (metres). Its height's gradient (x along the line, y off it) and its occlusion (z): a
// dome half a radius high, h = r/2 (1 - q)², q the squared share of the radius out from its
// middle, shaded in a ring round its foot.
fn plate_rivets(x: f32, d: f32, r: f32, pitch: f32) -> vec3<f32> {
    let dx = (fract(x / pitch + 0.5) - 0.5) * pitch;
    let q = (dx * dx + d * d) / (r * r);
    let k = max(1.0 - q, 0.0);
    let foot = sqrt(q) - 1.0;
    return vec3<f32>(vec2<f32>(dx, d) * (-2.0 * k / r), 1.0 - 0.45 * exp(-40.0 * foot * foot));
}

// A line `w` wide, `d` off it, seen through a pixel `foot` across (metres): a ridge 1 high on
// it while it is wider than the pixel, else its share of the pixel.
fn plate_line(d: f32, w: f32, foot: f32) -> f32 {
    let span = max(w, foot);
    return clamp(1.0 - abs(d) / span, 0.0, 1.0) * (w / span);
}

// Nothing laid over a material: a slope of 0, tone 1, ao 1, its own paint.
fn plated_none() -> Plated {
    return Plated(vec2<f32>(0.0), 1.0, 0.0, 0.0, 1.0, vec3<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0), 0.0);
}

// The material's plating at a fragment, and its livery over it where it has one: `uv` as the
// vertex stage passes it (scaled and offset), `normal` the face's own in the world, `hand` its
// tangent's handedness (the way `u` runs seen from outside). Nothing for a material with none.
fn plating_at(uv: vec2<f32>, normal: vec3<f32>, hand: f32) -> Plated {
    var o = plated_none();
    let scale = mat.uv_xform.xy;
    // How many metres a pixel spans along u and v (derivatives taken before any branch).
    let fw = fwidth(uv) / max(abs(scale), vec2<f32>(1e-6));
    if (mat.plate.x <= 0.0) {
        return o;
    }
    let p = (uv - mat.uv_xform.zw) / scale;
    let strake = mat.plate.x;
    let rows = mat.plate.z;
    let r = mat.plate.w;
    let long = max(mat.plate_run.x, 1e-3);
    let frame = mat.plate_run.y;
    let relief = mat.plate_run.z;
    let weather = mat.plate_run.w;
    let foot = max(fw.x, fw.y);
    // Rivets fade as a pixel grows past a head; the dishing as it grows past a tenth of a frame.
    let crisp = 1.0 - smoothstep(0.4 * r, 1.2 * r, foot);

    // The strake: how far over the middle of the seam under it, and off the nearest seam.
    let sv = (p.y - mat.plate.y) / strake;
    let s = floor(sv);
    let over = (sv - s) * strake;
    let off_seam = select(over, over - strake, over > 0.5 * strake);
    // The plate in it: butts staggered half a plate and a random quarter from strake to strake.
    let si = i32(s);
    let stagger = long * (0.5 * f32(si & 1) + 0.25 * plate_rand(vec2<i32>(si, 17)));
    let su = (p.x - stagger) / long;
    let along = (su - floor(su)) * long;
    let off_butt = select(along, along - long, along > 0.5 * long);
    let id = vec2<i32>(i32(floor(su)), si);
    let r1 = plate_rand(id);
    let r2 = plate_rand(id + vec2<i32>(7919, 104729));

    // Each plate leans its own way by a few thousandths: the sky's reflection breaks at its edges.
    var slope = (vec2<f32>(r1, r2) - 0.5) * 0.012 * relief;
    var ao = 1.0;
    var rough = 0.0;
    if (frame > 0.0) {
        // Dished in 4 mm between its frames and its seams.
        let a = PI * fract(p.x / frame);
        let c = PI * clamp(over / strake, 0.0, 1.0);
        let dish = 0.004 * PI * relief * (1.0 - smoothstep(0.1 * frame, 0.4 * frame, foot));
        slope -= dish * vec2<f32>(cos(a) * sin(c) / frame, sin(a) * cos(c) / strake);
    }
    // Rivets, near enough to be seen.
    if (crisp > 0.0) {
        let k = crisp * relief;
        // A row either side of the seam.
        let seam = plate_rivets(p.x, abs(off_seam) - rows, r, 4.5 * r);
        slope += k * vec2<f32>(seam.x, seam.y * sign(off_seam));
        ao *= mix(1.0, seam.z, crisp);
        // Two columns either side of the butt: the nearer.
        let a_butt = abs(off_butt);
        let column = select(rows, 2.6 * rows, a_butt > 1.8 * rows);
        let butt = plate_rivets(p.y, a_butt - column, r, 4.5 * r);
        slope += k * vec2<f32>(butt.y * sign(off_butt), butt.x);
        ao *= mix(1.0, butt.z, crisp);
        if (frame > 0.0) {
            // A column at each frame, pitched twice as far, none beside a butt.
            let off_frame = p.x - frame * round(p.x / frame);
            let fr = plate_rivets(p.y, off_frame, r, 9.0 * r);
            let beside = step(3.5 * rows, a_butt);
            slope += k * beside * fr.yx;
            ao *= mix(1.0, fr.z, crisp * beside);
        }
    }

    // The butt's groove, and the ledge along the top of the seam's strap (`rows` is half its
    // half-width) where dirt lies.
    let groove = plate_line(off_butt, 0.004, fw.x);
    let ledge = plate_line(off_seam - 2.0 * rows, 0.006, fw.y);
    ao *= 1.0 - 0.6 * groove - 0.3 * ledge;

    // Weathering. Slow blotches of tone and gloss a few metres across, each plate its own.
    let blotch = plate_noise(p * 0.27) * 0.6 + plate_noise(p * 0.93 + vec2<f32>(31.0, 17.0)) * 0.4 - 0.5;
    var tone = 1.0 + weather * (0.10 * blotch + 0.05 * (r1 - 0.5));
    rough += weather * (0.08 * blotch + 0.05 * (r2 - 0.5));
    // Grime run down from the strap over each strake, on upright faces only: in columns a hand
    // across, each its own length (a quarter of a metre to more than one), broken up as it runs.
    // Far off the columns fade to their average.
    let upright = 1.0 - smoothstep(0.5, 0.85, abs(normal.y));
    let drop = strake - over - 2.0 * rows;
    let seed = mix(
        smoothstep(0.6, 0.95, plate_noise(vec2<f32>(p.x * 9.0, s * 13.1))),
        0.1,
        smoothstep(0.03, 0.15, fw.x),
    );
    let run = 0.25 + 1.1 * plate_noise(vec2<f32>(p.x * 2.3, s * 7.7 + 3.0));
    let broken = 0.55 + 0.45 * plate_noise(vec2<f32>(p.x * 9.0 + 5.0, p.y * 1.7));
    let streak = upright * seed * broken * smoothstep(0.0, 0.03, drop) * exp(-max(drop, 0.0) / run);
    // Paint worn thin here and there along the strap's proud edges; settling to its mean share
    // as a pixel grows past the noise's cells, so it never sparkles.
    let edge = plate_line(abs(off_seam) - 2.0 * rows, 0.008, fw.y);
    let wear = smoothstep(0.62, 0.8, plate_noise(p * vec2<f32>(5.0, 23.0)));
    let worn = edge * mix(wear, 0.2, smoothstep(0.3, 1.0, 23.0 * fw.y));
    var grime = weather * (0.45 * streak + 0.4 * ledge + 0.3 * groove + 0.5 * worn);
    rough += weather * 0.12 * streak;
    // A scum band either side of her boot line.
    let tide = mat.grime.w;
    if (tide > 0.0) {
        let near = 1.0 - smoothstep(0.0, tide, abs(p.y));
        let scum = near * (0.6 + 0.4 * plate_noise(p * vec2<f32>(0.8, 4.0)));
        grime += weather * 0.5 * scum;
        rough += 0.08 * scum;
    }

    o.slope = slope;
    o.tone = tone;
    o.grime = grime;
    o.rough = rough;
    o.ao = clamp(ao, 0.0, 1.0);
    // Her livery over it (ADR 0038), on a uniform branch.
    if (mat.livery[1].w > 0.0) {
        livery_over(p, fw, hand, upright, r1, &o);
    }
    o.grime = clamp(o.grime, 0.0, 1.0);
    return o;
}
