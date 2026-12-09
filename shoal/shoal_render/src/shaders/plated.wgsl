// What plating, a livery and ice lay over a material (`Plated`), and the noise they draw with.

struct Plated {
    // The height's gradient along u and v (the tangent and bitangent), to lean the normal by.
    slope: vec2<f32>,
    // The albedo times `tone`, then toward the material's grime colour by `grime`.
    tone: f32,
    grime: f32,
    // Added to the roughness.
    rough: f32,
    // The ambient occlusion times this.
    ao: f32,
    // Light added as it leaves (ice.wgsl's light through it, a livery's lit ports).
    glow: vec3<f32>,
    // A colour its picture is painted in instead of the material's (rgb), and how much (a): a
    // livery's (livery.wgsl).
    paint: vec4<f32>,
    // A roughness and a metalness taken instead of the paint's (x, y), and how much (z).
    finish: vec3<f32>,
    // The sun's light sent back as sparkle, times the sun's light past her shadows (ice.wgsl's
    // flakes).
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

// Value noise, 0..1, smooth between lattice points a unit apart.
fn plate_noise(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = p - c;
    let s = f * f * (3.0 - 2.0 * f);
    let i = vec2<i32>(c);
    let a = plate_rand(i);
    let b = plate_rand(i + vec2<i32>(1, 0));
    let d = plate_rand(i + vec2<i32>(0, 1));
    let e = plate_rand(i + vec2<i32>(1, 1));
    return mix(mix(a, b, s.x), mix(d, e, s.x), s.y);
}

// A row of rivet heads along a line, `pitch` apart: `x` along it, `d` off it, `r` a head's
// radius (metres). Its height's gradient (x along the line, y off it) and its occlusion (z): a
// dome half a radius high, h = r/2 (1 - q)², q the squared share of the radius out from its
// middle, shaded in a ring round its foot.
fn plate_rivets(x: f32, d: f32, r: f32, pitch: f32) -> vec3<f32> {
    let dx = (fract(x / pitch + 0.5) - 0.5) * pitch;
    let q = (dx * dx + d * d) / (r * r);
    let k = max(1.0 - q, 0.0);
    let foot = sqrt(q) - 1.0;
    return vec3<f32>(vec2<f32>(dx, d) * (-2.0 * k / r), 1.0 - 0.45 * exp(-40.0 * foot * foot));
}

// A line `w` wide, `d` off it, seen through a pixel `foot` across (metres): a ridge 1 high on
// it while it is wider than the pixel, else its share of the pixel.
fn plate_line(d: f32, w: f32, foot: f32) -> f32 {
    let span = max(w, foot);
    return clamp(1.0 - abs(d) / span, 0.0, 1.0) * (w / span);
}

// Nothing laid over a material: a slope of 0, tone 1, ao 1, its own paint.
fn plated_none() -> Plated {
    return Plated(vec2<f32>(0.0), 1.0, 0.0, 0.0, 1.0, vec3<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0), 0.0);
}
