// A livery over a plated material (ADR 0038, `Livery` in livery.rs), worked out from the
// fragment's place on its paint in metres as plating.wgsl reads it (u along, v up): bands of
// paint by height, rows of ports (a brass rim round dark glass, glowing as her lit rooms do),
// her name and draft marks in a block font, and weathering — rust run down from her ports, her
// hawse and her scuppers, salt dried on her topsides, grime at her waterline. Every edge is
// filtered by the pixel's footprint: crisp near, its average far off. Appended to pbr.wgsl after
// plating.wgsl (`pbr_source`); `mat.livery` is its uniform, all zeros (its flag off) for none.

// A port's brass and its glass (linear), and how rough each is.
const PORT_BRASS: vec3<f32> = vec3<f32>(0.71, 0.34, 0.064);
const PORT_GLASS: vec3<f32> = vec3<f32>(0.012, 0.016, 0.02);
const PORT_BRASS_ROUGH: f32 = 0.3;
const PORT_GLASS_ROUGH: f32 = 0.05;
// How many of her ports have a lit room behind them, when her lamps are lit.
const PORT_LIT_SHARE: f32 = 0.7;
// How many runs of ports a livery holds, where in it they start, and how many times its count a
// run's side is packed over it (livery.rs's PORT_ROWS, RUNS_AT, RUN_SIDE).
const LIVERY_RUNS: u32 = 40u;
const LIVERY_RUNS_AT: u32 = 16u;
const RUN_SIDE: f32 = 4096.0;
// A run the kit dresses near is faded in as a pixel grows from so many metres to so many.
const PORT_FAR_FROM: f32 = 0.04;
const PORT_FAR_TO: f32 = 0.08;
// Rust under a port: how strong, and how long its run (metres, times her age and a share).
const PORT_RUST: f32 = 0.55;
const PORT_RUST_RUN: f32 = 1.3;
// Rust under her hawse: how strong, how wide (in its radius), how long a run.
const HAWSE_RUST: f32 = 0.8;
const HAWSE_RUST_WIDE: f32 = 0.7;
const HAWSE_RUST_RUN: f32 = 2.5;
// Rust under a scupper: how strong, how wide a streak, how long a run.
const SCUPPER_RUST: f32 = 0.6;
const SCUPPER_WIDE: f32 = 0.07;
const SCUPPER_RUN: f32 = 1.6;
// Salt dried in blotches on her topsides, whitening dark paint: how much, and its colour.
const SALT: f32 = 0.22;
const SALT_TINT: vec3<f32> = vec3<f32>(0.33, 0.33, 0.31);
// The share of her topsides salt blotches cover, on average: what they settle to far off.
const SALT_MEAN: f32 = 0.3;
// Grime toward her waterline: how much, and how far either side of her boot line it reaches.
const WATERLINE_GRIME: f32 = 0.35;
const WATERLINE_REACH: f32 = 1.4;
// Each plate its own tone, more so as she ages.
const PLATE_TONE: f32 = 0.12;
// Where a letter's smoothed cells are cut: a little under half, so diagonals hold together.
const LETTER_EDGE: f32 = 0.45;
// The port of registry's line: its height, and its foot under the name's, in the name's height.
const PORT_LINE: f32 = 0.6;
const PORT_LINE_UNDER: f32 = 1.1;
// Draft marks: a foot apart, six inches high.
const DRAFT_FOOT: f32 = 0.3048;
const DRAFT_HIGH: f32 = 0.1524;

// The block font (livery.rs's GLYPHS): a space, then A–Z and 0–9, each its first four rows
// and its last three, five bits a row, the leftmost column lowest.
const LIVERY_GLYPHS = array<vec2<u32>, 37>(
    vec2<u32>(0x0u, 0x0u),
    vec2<u32>(0xfc62eu, 0x4631u),
    vec2<u32>(0x7c62fu, 0x3e31u),
    vec2<u32>(0x862eu, 0x3a21u),
    vec2<u32>(0x8c62fu, 0x3e31u),
    vec2<u32>(0x7843fu, 0x7c21u),
    vec2<u32>(0x7843fu, 0x421u),
    vec2<u32>(0xe862eu, 0x7a31u),
    vec2<u32>(0xfc631u, 0x4631u),
    vec2<u32>(0x2108eu, 0x3884u),
    vec2<u32>(0x4211cu, 0x1928u),
    vec2<u32>(0x19531u, 0x4525u),
    vec2<u32>(0x8421u, 0x7c21u),
    vec2<u32>(0xad771u, 0x4631u),
    vec2<u32>(0xace31u, 0x4639u),
    vec2<u32>(0x8c62eu, 0x3a31u),
    vec2<u32>(0x7c62fu, 0x421u),
    vec2<u32>(0x8c62eu, 0x5935u),
    vec2<u32>(0x7c62fu, 0x4525u),
    vec2<u32>(0x7043eu, 0x3e10u),
    vec2<u32>(0x2109fu, 0x1084u),
    vec2<u32>(0x8c631u, 0x3a31u),
    vec2<u32>(0x8c631u, 0x1151u),
    vec2<u32>(0xac631u, 0x2ab5u),
    vec2<u32>(0x22a31u, 0x462au),
    vec2<u32>(0x22a31u, 0x1084u),
    vec2<u32>(0x2221fu, 0x7c22u),
    vec2<u32>(0xae62eu, 0x3a33u),
    vec2<u32>(0x210c4u, 0x3884u),
    vec2<u32>(0x4422eu, 0x7c44u),
    vec2<u32>(0x4111fu, 0x3a30u),
    vec2<u32>(0x4a988u, 0x211fu),
    vec2<u32>(0x83c3fu, 0x3a30u),
    vec2<u32>(0x7844cu, 0x3a31u),
    vec2<u32>(0x2221fu, 0x842u),
    vec2<u32>(0x7462eu, 0x3a31u),
    vec2<u32>(0xf462eu, 0x1910u),
);

// The Roman numerals' units, 1 to 9, as codes six bits apart (I 9, V 22, X 24), and how many.
const ROMAN_UNITS = array<u32, 10>(
    0u, 9u, 585u, 37449u, 1417u, 22u, 598u, 37462u, 2396758u, 1545u,
);
const ROMAN_LENGTHS = array<u32, 10>(0u, 1u, 2u, 3u, 2u, 1u, 2u, 3u, 4u, 2u);

// Whether a cell of a glyph is inked: column 0..4 from the left, row 0..6 from the top.
fn glyph_cell(code: u32, column: i32, row: i32) -> f32 {
    if (code == 0u || code > 36u || column < 0 || column > 4 || row < 0 || row > 6) {
        return 0.0;
    }
    let g = LIVERY_GLYPHS[code];
    let bits = select(g.y, g.x, row < 4);
    let at = u32(select(row - 4, row, row < 4) * 5 + column);
    return f32((bits >> at) & 1u);
}

// The code of a line's character `i` (four to a word, six bits each).
fn letter_code(words: vec4<u32>, i: u32) -> u32 {
    return (words[i / 4u] >> (6u * (i % 4u))) & 63u;
}

// Whether a cell of a line of letters is inked: x cells along it from its start (six to a
// character), y cells down from its capitals' top.
fn line_cell(words: vec4<u32>, count: u32, x: i32, y: i32) -> f32 {
    if (x < 0 || y < 0 || y > 6) {
        return 0.0;
    }
    let letter = u32(x) / 6u;
    if (letter >= count || letter >= 16u) {
        return 0.0;
    }
    return glyph_cell(letter_code(words, letter), x - i32(letter) * 6, y);
}

// How much of a pixel a line of letters inks: `along` metres from its start the way it reads,
// `up` metres over its foot, capitals `high` tall; its cells smoothed between their middles and
// cut a little under half, so its strokes are rounded and its diagonals whole, fading to the
// smoothed cells' own share as a pixel outgrows a cell.
fn lettered(words: vec4<u32>, count: u32, along: f32, up: f32, high: f32, foot: f32) -> f32 {
    let cell = high / 7.0;
    let wide = (f32(count) * 6.0 - 1.0) * cell;
    if (count == 0u || high <= 0.0 || along < -cell || along > wide + cell || up < -cell || up > high + cell) {
        return 0.0;
    }
    let cx = along / cell - 0.5;
    let cy = (high - up) / cell - 0.5;
    let x = i32(floor(cx));
    let y = i32(floor(cy));
    let f = vec2<f32>(cx - floor(cx), cy - floor(cy));
    let a = line_cell(words, count, x, y);
    let b = line_cell(words, count, x + 1, y);
    let c = line_cell(words, count, x, y + 1);
    let d = line_cell(words, count, x + 1, y + 1);
    let ink = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    let sharp = clamp((ink - LETTER_EDGE) * cell / max(foot, 1e-5) + 0.5, 0.0, 1.0);
    return mix(sharp, ink * 0.8, smoothstep(0.5 * cell, 2.0 * cell, foot));
}

// A line of letters from the uniform: words, its middle along u, the foot of its capitals,
// their height, how many; `hand` the way it reads along u.
fn lettered_at(p: vec2<f32>, foot: f32, hand: f32, words: vec4<f32>, at: f32, low: f32, high: f32, count: f32) -> f32 {
    let wide = (count * 6.0 - 1.0) * high / 7.0;
    let along = hand * (p.x - at) + 0.5 * wide;
    return lettered(vec4<u32>(words), u32(count), along, p.y - low, high, foot);
}

// A character's code put into a line's words at `i`. Each word is chosen by a select, not
// written at a computed index: D3D's FXC cannot write a vector at one inside a loop.
fn with_code(words: vec4<u32>, i: u32, code: u32) -> vec4<u32> {
    let bits = code << (6u * (i % 4u));
    let word = i / 4u;
    return words | vec4<u32>(
        select(0u, bits, word == 0u),
        select(0u, bits, word == 1u),
        select(0u, bits, word == 2u),
        select(0u, bits, word == 3u),
    );
}

// The draft mark a column at `u` shows at a fragment: the Roman numeral of each foot over her
// keel, centred on the column, its foot on the foot's line, up to `top`.
fn draft_mark(p: vec2<f32>, foot: f32, hand: f32, u: f32, keel: f32, top: f32) -> f32 {
    let over = p.y - keel;
    if (p.y > top || over < DRAFT_FOOT - 0.05) {
        return 0.0;
    }
    let n = u32(floor(over / DRAFT_FOOT));
    let up = over - f32(n) * DRAFT_FOOT;
    if (up > DRAFT_HIGH * 1.2 || n == 0u || n > 39u) {
        return 0.0;
    }
    var words = vec4<u32>(0u);
    var count = 0u;
    for (var i = 0u; i < n / 10u; i = i + 1u) {
        words = with_code(words, count, 24u);
        count = count + 1u;
    }
    let units = ROMAN_UNITS[n % 10u];
    for (var i = 0u; i < ROMAN_LENGTHS[n % 10u]; i = i + 1u) {
        words = with_code(words, count, (units >> (6u * i)) & 63u);
        count = count + 1u;
    }
    let wide = (f32(count) * 6.0 - 1.0) * DRAFT_HIGH / 7.0;
    let along = hand * (p.x - u) + 0.5 * wide;
    return lettered(words, count, along, up, DRAFT_HIGH, foot);
}

// Streaks a hand wide run down under a point: `du` across from its middle, `below` how far
// under its foot, `wide` how wide, `run` how long it runs on.
fn livery_streak(du: f32, below: f32, wide: f32, run: f32, fwu: f32) -> f32 {
    if (below <= 0.0 || run <= 0.0) {
        return 0.0;
    }
    return plate_line(du, wide, fwu) * smoothstep(0.0, 0.04, below) * exp(-below / run);
}

// The livery over the plate at `p` (metres on the paint), `fw` metres a pixel along u and v,
// `hand` the way u runs as seen from outside (the tangent's handedness), `upright` how upright
// the face is, `own` the plate's own random share.
fn livery_over(p: vec2<f32>, fw: vec2<f32>, hand: f32, upright: f32, own: f32, o: ptr<function, Plated>) {
    let foot = max(max(fw.x, fw.y), 1e-5);
    let age = mat.livery[1].z;
    let side = select(-1.0, 1.0, hand >= 0.0);

    // Bands of paint, a later one over an earlier, their edges a pixel soft.
    var tint = mat.base_color.rgb;
    for (var k = 0u; k < 3u; k = k + 1u) {
        let range = select(mat.livery[0].zw, mat.livery[0].xy, k == 0u);
        let span = select(range, mat.livery[1].xy, k == 2u);
        if (span.y > span.x) {
            let cover = clamp((p.y - span.x) / fw.y + 0.5, 0.0, 1.0) * clamp((span.y - p.y) / fw.y + 0.5, 0.0, 1.0);
            tint = mix(tint, mat.livery[2u + k].rgb, cover);
        }
    }

    // Each plate its own tone, and salt dried in blotches on her topsides: soft-edged, and
    // settling to their mean as a pixel grows toward a blotch's cell.
    (*o).tone *= 1.0 + age * PLATE_TONE * (own - 0.5);
    let blotch = mix(
        smoothstep(0.5, 0.85, plate_noise(p * vec2<f32>(0.35, 0.9) + vec2<f32>(71.0, 13.0))),
        SALT_MEAN,
        smoothstep(0.1, 0.5, 0.9 * foot),
    );
    let salt = clamp(age * SALT * blotch * smoothstep(0.3, 3.0, p.y) * upright, 0.0, 1.0);
    tint = mix(tint, SALT_TINT, salt);
    (*o).rough += 0.15 * salt;
    // Grime either side of her boot line.
    let tide = 1.0 - smoothstep(0.0, WATERLINE_REACH, abs(p.y));
    (*o).grime += age * WATERLINE_GRIME * tide * (0.5 + 0.5 * plate_noise(p * vec2<f32>(0.6, 3.0)));

    // Her name, her port and her draft marks.
    let lettering = mat.livery[14].rgb;
    var ink = lettered_at(p, foot, side, mat.livery[8], mat.livery[11].x, mat.livery[11].y, mat.livery[11].z, mat.livery[11].w);
    ink = max(ink, lettered_at(p, foot, side, mat.livery[9], mat.livery[12].x, mat.livery[12].y, mat.livery[12].z, mat.livery[12].w));
    let port_foot = mat.livery[12].y - PORT_LINE_UNDER * mat.livery[12].z;
    ink = max(ink, lettered_at(p, foot, side, mat.livery[10], mat.livery[12].x, port_foot, PORT_LINE * mat.livery[12].z, mat.livery[13].x));
    tint = mix(tint, lettering, ink);
    if (mat.livery[14].w > mat.livery[13].w) {
        let mark = max(
            draft_mark(p, foot, side, mat.livery[13].y, mat.livery[13].w, mat.livery[14].w),
            draft_mark(p, foot, side, mat.livery[13].z, mat.livery[13].w, mat.livery[14].w),
        );
        tint = mix(tint, mat.livery[15].rgb, mark);
    }

    // Rust: under her ports, her hawse and her scuppers.
    var rust = 0.0;
    let hawse_r = mat.livery[15].w;
    if (hawse_r > 0.0) {
        let run = HAWSE_RUST_RUN * (0.4 + age);
        let below = mat.livery[6].w - hawse_r - p.y;
        let wobble = 0.15 * hawse_r * (plate_noise(vec2<f32>(p.y * 3.0, 5.0)) - 0.5);
        rust = max(rust, HAWSE_RUST * min(age + 0.2, 1.0) * livery_streak(p.x - mat.livery[5].w + wobble, below, HAWSE_RUST_WIDE * hawse_r, run, fw.x));
    }
    let scup = mat.livery[7];
    if (scup.w > 0.0 && p.y < scup.x && p.x > scup.y - scup.w && p.x < scup.z + scup.w) {
        let i = floor((p.x - scup.y) / scup.w);
        let r1 = plate_rand(vec2<i32>(i32(i), 911));
        let mid = scup.y + (i + 0.3 + 0.4 * r1) * scup.w;
        let run = SCUPPER_RUN * age * (0.3 + 0.7 * plate_rand(vec2<i32>(i32(i), 912)));
        rust = max(rust, SCUPPER_RUST * min(age, 1.0) * livery_streak(p.x - mid, scup.x - p.y, SCUPPER_WIDE, run, fw.x));
    }

    // Her ports.
    let r = mat.livery[2].w;
    let rim = mat.livery[3].w;
    var brass = 0.0;
    var glass = 0.0;
    var lit = 0.0;
    if (r > 0.0) {
        let rg = max(r - rim, 0.0);
        let far = smoothstep(0.35 * r, 1.5 * r, foot);
        let reach = PORT_RUST_RUN * (age + 0.2) * 3.0;
        let face_side = select(2.0, 1.0, hand >= 0.0);
        // Its runs in order up `v`: none past the first empty one, nor past the first standing
        // wholly over the fragment and the rust its ports run down.
        for (var k = 0u; k < LIVERY_RUNS; k = k + 1u) {
            let ports = mat.livery[LIVERY_RUNS_AT + k];
            let pitch = abs(ports.z);
            if (pitch <= 0.0 || ports.x > p.y + r + reach) {
                break;
            }
            let run_side = floor(ports.w / RUN_SIDE);
            let count = ports.w - run_side * RUN_SIDE;
            let dv = p.y - ports.x;
            if (dv > r + 2.0 * fw.y || (run_side != 0.0 && run_side != face_side)) {
                continue;
            }
            // The nearest of its ports, each exactly where a model of her data's stands.
            let i = clamp(round((p.x - ports.y) / pitch), 0.0, count - 1.0);
            let mid = ports.y + i * pitch;
            let du = p.x - mid;
            if (abs(du) > r + 2.0 * fw.x + 0.25 * r) {
                continue;
            }
            let id = vec2<i32>(i32(round(mid * 8.0)), i32(round(ports.x * 8.0)) * 31 + 7);
            // Near, drawn only where no model stands in for it.
            let shown = select(1.0, smoothstep(PORT_FAR_FROM, PORT_FAR_TO, foot), ports.z < 0.0);
            let dist = length(vec2<f32>(du, dv));
            let disc_sharp = clamp((r - dist) / foot + 0.5, 0.0, 1.0);
            let glass_sharp = clamp((rg - dist) / foot + 0.5, 0.0, 1.0);
            let disc_far = min(1.0, PI * plate_line(du, r, fw.x) * plate_line(dv, r, fw.y));
            let disc = mix(disc_sharp, disc_far, far) * shown;
            let pane = mix(glass_sharp, disc_far * (rg * rg) / (r * r), far) * shown;
            brass = max(brass, disc - pane);
            glass = max(glass, pane);
            let on = select(0.0, 1.0, plate_rand(id) < PORT_LIT_SHARE);
            lit = max(lit, pane * mix(on, PORT_LIT_SHARE, far));
            // Rust run down from its foot, each its own length; none under a row drawn far only
            // while its models stand near, nor on a new ship's.
            let run = PORT_RUST_RUN * age * (0.2 + 0.8 * plate_rand(id + vec2<i32>(3, 5)));
            let strength = PORT_RUST * min(age, 1.0) * (0.3 + 0.7 * plate_rand(id + vec2<i32>(9, 1)));
            let wander = (plate_rand(id + vec2<i32>(4, 4)) - 0.5) * 0.4 * r;
            rust = max(rust, strength * livery_streak(du - wander, -dv - r, 0.35 * r, run, fw.x));
        }
    }
    tint = mix(tint, mat.livery[6].rgb, clamp(rust * upright, 0.0, 1.0));
    (*o).rough += 0.1 * rust;

    tint = mix(tint, PORT_BRASS, brass);
    tint = mix(tint, PORT_GLASS, glass);
    let cover = clamp(brass + glass, 0.0, 1.0);
    if (cover > 0.0) {
        let rough = (brass * PORT_BRASS_ROUGH + glass * PORT_GLASS_ROUGH) / max(brass + glass, 1e-5);
        let metal = brass / max(brass + glass, 1e-5);
        (*o).finish = vec3<f32>(rough, metal, cover);
        (*o).slope *= 1.0 - cover;
        (*o).grime *= 1.0 - cover;
    }
    (*o).glow += mat.livery[5].rgb * (mat.livery[4].w * lit);
    (*o).paint = vec4<f32>(tint, 1.0);
}
