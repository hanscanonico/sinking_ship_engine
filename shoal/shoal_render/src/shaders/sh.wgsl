// Light from every way as nine real spherical harmonics, bands 0 to 2 (ADR 0036).

fn sh_basis(n: vec3<f32>) -> array<f32, 9> {
    return array<f32, 9>(
        0.282095,
        0.488603 * n.y,
        0.488603 * n.z,
        0.488603 * n.x,
        1.092548 * n.x * n.y,
        1.092548 * n.y * n.z,
        0.315392 * (3.0 * n.z * n.z - 1.0),
        1.092548 * n.x * n.z,
        0.546274 * (n.x * n.x - n.y * n.y),
    );
}

const SH_PI: f32 = 3.14159265359;

// The cosine lobe's convolution per band: pi, 2 pi / 3, pi / 4.
fn sh_band(c: u32) -> f32 {
    if (c == 0u) { return SH_PI; }
    if (c < 4u) { return 2.0 * SH_PI / 3.0; }
    return SH_PI / 4.0;
}

// Of coefficients their bands are already convolved into.
fn sh_sum(c: array<vec4<f32>, 9>, n: vec3<f32>) -> vec3<f32> {
    var r = c[0].rgb * 0.282095;
    r += c[1].rgb * 0.488603 * n.y;
    r += c[2].rgb * 0.488603 * n.z;
    r += c[3].rgb * 0.488603 * n.x;
    r += c[4].rgb * 1.092548 * n.x * n.y;
    r += c[5].rgb * 1.092548 * n.y * n.z;
    r += c[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0);
    r += c[7].rgb * 1.092548 * n.x * n.z;
    r += c[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    return max(r, vec3<f32>(0.0));
}
