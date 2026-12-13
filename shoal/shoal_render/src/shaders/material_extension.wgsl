// No extension (ADR 0066): a renderer made with a `MaterialExtension` replaces this file.

#import plated

@group(1) @binding(5) var<uniform> mat_ext: array<vec4<f32>, 1>;

// `p` and `fw` in metres; called only for a material with a block.
fn material_extension(p: vec2<f32>, fw: vec2<f32>, hand: f32, upright: f32, own: f32, o: ptr<function, Plated>) {
}
