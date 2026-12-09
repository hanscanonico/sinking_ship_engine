// The caller's extension of plated materials (ADR 0066, `MaterialExtension`): none here. A
// renderer made with one puts in this file's place `mat_ext` as the extension sizes it and the
// extension's WGSL, which defines `material_extension`.

#import plated

// A material's block (`MaterialDesc::extension`), or the renderer's zeros for one with none.
@group(1) @binding(5) var<uniform> mat_ext: array<vec4<f32>, 1>;

// Called where plating is laid, only for a material with a block: `p` metres on the paint, `fw`
// metres a pixel along u and v, `hand` the tangent's handedness, `upright` how upright the face
// is, `own` the plate's own random share; it changes `o`.
fn material_extension(p: vec2<f32>, fw: vec2<f32>, hand: f32, upright: f32, own: f32, o: ptr<function, Plated>) {
}
