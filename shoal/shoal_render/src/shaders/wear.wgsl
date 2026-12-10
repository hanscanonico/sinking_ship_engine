// A material's wear (`Wear`, material.rs) read from the picture baked for its mesh, on the
// mesh's second UVs: how open a point lies (R), how sharp an edge it is on (G), how deep in a
// hollow (B). Called only for a material that has one (`mat.wear.x`).

#import material
#import plated

// A worn edge is broken into chips by two noises, their cells this many metres across.
const WEAR_CELL: f32 = 0.008;
const WEAR_FINE: f32 = 0.004;
// How far the noise moves an edge's share either way at the most: under WEAR_AT less
// WEAR_SOFT, so a point on no edge (G 0) is never worn.
const WEAR_BREAK: f32 = 0.25;
// An edge is worn through where its share, broken up, is over WEAR_AT: within WEAR_CRISP of
// it either way near the eye, WEAR_SOFT once a pixel has outgrown the chips.
const WEAR_AT: f32 = 0.5;
const WEAR_CRISP: f32 = 0.05;
const WEAR_SOFT: f32 = 0.2;

// What the picture says of a fragment.
struct Worn {
    // The ambient occlusion times this.
    open: f32,
    // How much of the worn edge shows in the material's place, 0 to 1.
    edge: f32,
    // How stained it is by its hollow, 0 to 1.
    grime: f32,
};

// The wear at a fragment: `uv1` its place on the picture, `uv` its place on the paint as the
// vertex stage passes it (scaled and offset), which the chips are laid out on in metres.
fn wear_at(uv1: vec2<f32>, uv: vec2<f32>) -> Worn {
    let s = textureSample(t_wear, s_wear, uv1).rgb;
    let p = (uv - mat.uv_xform.zw) / mat.uv_xform.xy;
    // How many metres of paint a pixel spans.
    let fw = fwidth(p);
    var o = Worn(mix(1.0, s.r, mat.wear.y), 0.0, s.b);
    let wears = mat.wear.z;
    if (wears > 0.0) {
        // The chips settle to their mean as a pixel grows past them, so they never sparkle.
        let far = smoothstep(0.5 * WEAR_FINE, 2.0 * WEAR_CELL, max(fw.x, fw.y));
        let chips = 0.6 * plate_noise(p / WEAR_CELL) + 0.4 * plate_noise(p / WEAR_FINE + vec2<f32>(37.0, 11.0));
        let share = s.g * wears + (2.0 * chips - 1.0) * WEAR_BREAK * (1.0 - far);
        let soft = mix(WEAR_CRISP, WEAR_SOFT, far);
        o.edge = smoothstep(WEAR_AT - soft, WEAR_AT + soft, share);
    }
    return o;
}

// A roughness as worn: raised toward the grime's in a hollow, the edge's where it is worn.
fn wear_roughness(rough: f32, w: Worn) -> f32 {
    return mix(mix(rough, max(rough, mat.wear_grime.w), w.grime), mat.wear_edge.w, w.edge);
}

// A metalness as worn: the edge's where it is worn.
fn wear_metal(metal: f32, w: Worn) -> f32 {
    return mix(metal, mat.wear.w, w.edge);
}

// A paint (an albedo) as worn: stained toward the grime's colour in a hollow, then the edge's
// own where it is worn through.
fn wear_paint(paint: vec3<f32>, w: Worn) -> vec3<f32> {
    let stained = paint * mix(vec3<f32>(1.0), mat.wear_grime.rgb, w.grime);
    return mix(stained, mat.wear_edge.rgb, w.edge);
}
