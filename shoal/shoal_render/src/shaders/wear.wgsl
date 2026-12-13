// A material's baked wear on UV1 (material.rs): R how open, G how sharp an edge, B how hollow.

#import material
#import plated

// Metres across the two noises' cells that chip a worn edge.
const WEAR_CELL: f32 = 0.008;
const WEAR_FINE: f32 = 0.004;
// Under WEAR_AT less WEAR_SOFT, so a point on no edge (G 0) is never worn.
const WEAR_BREAK: f32 = 0.25;
// Worn through over WEAR_AT, within WEAR_CRISP near the eye, WEAR_SOFT once past the chips.
const WEAR_AT: f32 = 0.5;
const WEAR_CRISP: f32 = 0.05;
const WEAR_SOFT: f32 = 0.2;

struct Worn {
    // Times the ambient occlusion.
    open: f32,
    edge: f32,
    grime: f32,
};

// `uv` as the vertex stage passes it (scaled, offset); the chips are laid out in metres.
fn wear_at(uv1: vec2<f32>, uv: vec2<f32>) -> Worn {
    let s = textureSample(t_wear, s_wear, uv1).rgb;
    let p = (uv - mat.uv_xform.zw) / mat.uv_xform.xy;
    // Metres of paint a pixel spans.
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

fn wear_roughness(rough: f32, w: Worn) -> f32 {
    return mix(mix(rough, max(rough, mat.wear_grime.w), w.grime), mat.wear_edge.w, w.edge);
}

fn wear_metal(metal: f32, w: Worn) -> f32 {
    return mix(metal, mat.wear.w, w.edge);
}

fn wear_paint(paint: vec3<f32>, w: Worn) -> vec3<f32> {
    let stained = paint * mix(vec3<f32>(1.0), mat.wear_grime.rgb, w.grime);
    return mix(stained, mat.wear_edge.rgb, w.edge);
}
