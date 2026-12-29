// Riveted plate, each feature filtered by the pixel's span so far off it fades (ADR 0026).

#import common
#import material
#import material_extension

#import plated

// Laid planks (`Planking`), their seams the picture's own; the butts and the weather are ours.
fn planks_at(p: vec2<f32>, fw: vec2<f32>) -> Plated {
    var o = plated_none();
    let wide = mat.plate.x;
    let long = -mat.plate.w;
    let varied = mat.plate_run.z;
    let weather = mat.plate_run.w;
    let row = floor(p.y / wide);
    let ri = i32(row);
    // No two rows butt alike: a third of a plank from one to the next, and some of its own.
    let stagger = long * (0.37 * row + 0.3 * plate_rand(vec2<i32>(ri, 5)));
    let su = (p.x - stagger) / long;
    let along = (su - floor(su)) * long;
    let off_butt = select(along, along - long, along > 0.5 * long);
    let id = vec2<i32>(i32(floor(su)), ri);
    let r1 = plate_rand(id);
    let r2 = plate_rand(id + vec2<i32>(7919, 104729));

    // Plank from plank, settling to their mean as a pixel takes in more than one.
    let across = p.y / wide - row;
    let inside = smoothstep(0.0, 0.16, across) * smoothstep(0.0, 0.16, 1.0 - across);
    let near = (1.0 - smoothstep(0.35, 1.1, fw.y / wide)) * mix(0.35, 1.0, inside);
    let blotch = plate_noise(p * 0.21) * 0.55 + plate_noise(p * 0.8 + vec2<f32>(13.0, 41.0)) * 0.45;
    let grain = plate_noise(p * vec2<f32>(1.3, 11.0)) - 0.5;
    o.tone = 1.0 + varied * near * (0.5 * (r1 - 0.5) + 0.1 * grain) + weather * 0.22 * (blotch - 0.5);
    // Its leaning: a plank cups and lifts by a hair, and the light off it with it.
    o.slope = (vec2<f32>(0.2 * (r1 - 0.5), r2 - 0.5)) * 0.03 * varied * near;
    o.rough = varied * near * 0.12 * (r2 - 0.5);

    // Silvered by sun and salt, some planks sooner, worn in broad ways.
    let sooner = mix(0.5, r2, near);
    let silvered = smoothstep(0.35, 0.95, 0.55 * blotch + 0.5 * sooner);
    var silver = weather * 0.55 * silvered;

    // The butt, caulked, its two trenails either side.
    let butt = plate_line(off_butt, 0.005, fw.x) * mix(1.0, inside, near);
    let peg_at = vec2<f32>(abs(off_butt) - 0.05, (abs(across - 0.5) - 0.22) * wide);
    let peg = (1.0 - smoothstep(0.006, 0.008 + max(fw.x, fw.y), length(peg_at))) * near;
    o.tone *= (1.0 - 0.75 * butt) * (1.0 - 0.45 * peg);
    o.ao = 1.0 - 0.6 * butt;
    silver *= 1.0 - butt;
    o.grime = clamp(silver, 0.0, 1.0);
    return o;
}

// `high` in its mesh's own space; `hand`: the tangent's handedness, `u`'s way seen from outside.
fn plating_at(uv: vec2<f32>, high: f32, normal: vec3<f32>, hand: f32) -> Plated {
    var o = plated_none();
    let scale = mat.uv_xform.xy;
    // Metres a pixel spans; derivatives taken before any branch.
    let fw = fwidth(uv) / max(abs(scale), vec2<f32>(1e-6));
    let height = vec2<f32>(high, fwidth(high));
    if (!HAS_PLATING || mat.plate.x <= 0.0) {
        return o;
    }
    let p = (uv - mat.uv_xform.zw) / scale;
    if (mat.plate.w < 0.0) {
        return planks_at(p, fw);
    }
    let strake = mat.plate.x;
    let rows = mat.plate.z;
    let r = mat.plate.w;
    let long = max(mat.plate_run.x, 1e-3);
    let frame = mat.plate_run.y;
    let relief = mat.plate_run.z;
    let weather = mat.plate_run.w;
    let foot = max(fw.x, fw.y);
    // Rivets fade as a pixel grows past a head.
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

    // The ledge along the top of the seam's strap (`rows` half its half-width), where dirt lies.
    let groove = plate_line(off_butt, 0.004, fw.x);
    let ledge = plate_line(off_seam - 2.0 * rows, 0.006, fw.y);
    ao *= 1.0 - 0.6 * groove - 0.3 * ledge;

    // Blotches of tone and gloss a few metres across, each plate its own.
    let blotch = plate_noise(p * 0.27) * 0.6 + plate_noise(p * 0.93 + vec2<f32>(31.0, 17.0)) * 0.4 - 0.5;
    var tone = 1.0 + weather * (0.10 * blotch + 0.05 * (r1 - 0.5));
    rough += weather * (0.08 * blotch + 0.05 * (r2 - 0.5));
    // Grime run down from the strap on upright faces, in columns a hand across, 0.25 to 1.35 m.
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
    // Worn paint on the strap's edges, settling to its mean far off so it never sparkles.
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
    // ADR 0066; a uniform branch.
    if (mat.extension.x > 0.0) {
        material_extension(p, fw, height, hand, upright, r1, &o);
    }
    o.grime = clamp(o.grime, 0.0, 1.0);
    return o;
}
