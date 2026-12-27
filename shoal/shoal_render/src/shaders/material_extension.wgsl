// No extension (ADR 0066): a renderer made with a `MaterialExtension` replaces this file.

#import plated

@group(1) @binding(5) var<uniform> mat_ext: array<vec4<f32>, 1>;

// `p`, `fw` and `height` (in its mesh's own space, and what a pixel spans of it) in metres.
fn material_extension(p: vec2<f32>, fw: vec2<f32>, height: vec2<f32>, hand: f32, upright: f32, own: f32, o: ptr<function, Plated>) {
}
