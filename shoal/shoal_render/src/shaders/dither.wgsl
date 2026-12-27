// Interleaved gradient noise (Jimenez 2014), 0..1 a pixel, the same each frame.
fn dither(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}
