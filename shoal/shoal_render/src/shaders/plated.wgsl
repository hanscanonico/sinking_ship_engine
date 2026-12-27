// What plating, ice and the caller's extension lay over a material, and the noise.

struct Plated {
    // The height's gradient along the tangent and bitangent.
    slope: vec2<f32>,
    // The albedo times `tone`, then toward the material's grime colour by `grime`.
    tone: f32,
    grime: f32,
    rough: f32,
    ao: f32,
    // Light added as it leaves (ice.wgsl's light through it, an extension's lights).
    glow: vec3<f32>,
    // An extension's paint (rgb) in place of the material's, by a.
    paint: vec4<f32>,
    // Roughness and metalness (x, y) in place of the paint's, by z.
    finish: vec3<f32>,
    // Sun sent back as sparkle, times the sun past her shadows (ice.wgsl's flakes).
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

// At a cell's corners: its own, the next in x, in y, in both.
fn plate_corners(i: vec2<i32>) -> vec4<f32> {
    return vec4<f32>(
        plate_rand(i),
        plate_rand(i + vec2<i32>(1, 0)),
        plate_rand(i + vec2<i32>(0, 1)),
        plate_rand(i + vec2<i32>(1, 1)),
    );
}

// Value noise, 0..1, lattice points a unit apart.
fn plate_noise(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = p - c;
    let s = f * f * (3.0 - 2.0 * f);
    let r = plate_corners(vec2<i32>(c));
    return mix(mix(r.x, r.y, s.x), mix(r.z, r.w, s.x), s.y);
}

// Metres; domes h = r/2 (1 - q)²: height gradient (xy), occlusion ringing each foot (z).
fn plate_rivets(x: f32, d: f32, r: f32, pitch: f32) -> vec3<f32> {
    let dx = (fract(x / pitch + 0.5) - 0.5) * pitch;
    let q = (dx * dx + d * d) / (r * r);
    let k = max(1.0 - q, 0.0);
    let foot = sqrt(q) - 1.0;
    return vec3<f32>(vec2<f32>(dx, d) * (-2.0 * k / r), 1.0 - 0.45 * exp(-40.0 * foot * foot));
}

// A ridge 1 high while the line is wider than the pixel `foot`, else its share of it (metres).
fn plate_line(d: f32, w: f32, foot: f32) -> f32 {
    let span = max(w, foot);
    return clamp(1.0 - abs(d) / span, 0.0, 1.0) * (w / span);
}

fn plated_none() -> Plated {
    return Plated(vec2<f32>(0.0), 1.0, 0.0, 0.0, 1.0, vec3<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0), 0.0);
}
