// Room probe filtering: box-downsample the captured cube's mips, then GGX-prefilter each
// roughness level from them (filtered importance sampling, Karis 2013 / Colbert 2007).

struct FilterU {
    face: f32,
    rough: f32,
    src_size: f32,  // texels across a face of the source's mip 0
    src_mips: f32,
};

@group(0) @binding(0) var src: texture_cube<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> p: FilterU;

const PI: f32 = 3.14159265359;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> VsOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: VsOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

// The cube-map direction of a face texel (wgpu / D3D face order and orientation).
fn face_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let u = uv.x * 2.0 - 1.0;
    let v = uv.y * 2.0 - 1.0;
    switch face {
        case 0u: { return normalize(vec3<f32>(1.0, -v, -u)); }
        case 1u: { return normalize(vec3<f32>(-1.0, -v, u)); }
        case 2u: { return normalize(vec3<f32>(u, 1.0, v)); }
        case 3u: { return normalize(vec3<f32>(u, -1.0, -v)); }
        case 4u: { return normalize(vec3<f32>(u, -v, 1.0)); }
        default: { return normalize(vec3<f32>(-u, -v, -1.0)); }
    }
}

fn sane(c: vec3<f32>) -> vec3<f32> {
    // Clamp what a sun disc or a bad texel could leave, so filtering never spreads inf/NaN.
    let m = select(c, vec3<f32>(0.0), c != c);
    return clamp(m, vec3<f32>(0.0), vec3<f32>(60000.0));
}

// One mip down: the source view is the level above, so a bilinear tap at the texel's
// direction averages its 2x2 children.
@fragment
fn fs_down(i: VsOut) -> @location(0) vec4<f32> {
    let d = face_dir(u32(p.face), i.uv);
    return vec4<f32>(sane(textureSampleLevel(src, samp, d, 0.0).rgb), 1.0);
}

fn hammersley(k: u32, n: u32) -> vec2<f32> {
    var b = k;
    b = (b << 16u) | (b >> 16u);
    b = ((b & 0x55555555u) << 1u) | ((b & 0xAAAAAAAAu) >> 1u);
    b = ((b & 0x33333333u) << 2u) | ((b & 0xCCCCCCCCu) >> 2u);
    b = ((b & 0x0F0F0F0Fu) << 4u) | ((b & 0xF0F0F0F0u) >> 4u);
    b = ((b & 0x00FF00FFu) << 8u) | ((b & 0xFF00FF00u) >> 8u);
    return vec2<f32>(f32(k) / f32(n), f32(b) * 2.3283064365386963e-10);
}

@fragment
fn fs_ggx(i: VsOut) -> @location(0) vec4<f32> {
    let n = face_dir(u32(p.face), i.uv);
    let a = p.rough * p.rough;
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.y) < 0.999);
    let tx = normalize(cross(up, n));
    let ty = cross(n, tx);
    // Solid angle of one source texel at mip 0.
    let sa_texel = 4.0 * PI / (6.0 * p.src_size * p.src_size);
    let count = 64u;
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var k = 0u; k < count; k = k + 1u) {
        let xi = hammersley(k, count);
        let phi = 2.0 * PI * xi.x;
        let cos_t = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
        let sin_t = sqrt(1.0 - cos_t * cos_t);
        let h = tx * (cos(phi) * sin_t) + ty * (sin(phi) * sin_t) + n * cos_t;
        // V = N = R: the usual split-sum assumption.
        let l = 2.0 * dot(n, h) * h - n;
        let nl = dot(n, l);
        if (nl <= 0.0) { continue; }
        let nh = cos_t;
        let d = a * a / (PI * pow(nh * nh * (a * a - 1.0) + 1.0, 2.0));
        let pdf = d / 4.0 + 1e-4;
        let sa_sample = 1.0 / (f32(count) * pdf);
        let lod = clamp(0.5 * log2(sa_sample / sa_texel) + 1.0, 0.0, p.src_mips - 1.0);
        sum += sane(textureSampleLevel(src, samp, l, lod).rgb) * nl;
        wsum += nl;
    }
    return vec4<f32>(sum / max(wsum, 1e-4), 1.0);
}
