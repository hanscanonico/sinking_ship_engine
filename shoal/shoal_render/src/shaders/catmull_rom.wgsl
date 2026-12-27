// Catmull-Rom's four texels a side as three bilinear taps, the inner two in one (Jimenez).

struct CatmullRom {
    w0: vec2<f32>,
    w12: vec2<f32>,
    w3: vec2<f32>,
    // Where the inner tap lies, in texels from the first of its two.
    between: vec2<f32>,
};

// `f`: texels past the inner two's first.
fn catmull_rom(f: vec2<f32>) -> CatmullRom {
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    var o: CatmullRom;
    o.w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    o.w12 = w1 + w2;
    o.w3 = f * f * (-0.5 + 0.5 * f);
    o.between = w2 / o.w12;
    return o;
}
