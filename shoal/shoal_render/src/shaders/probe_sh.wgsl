// The room probe's irradiance (ADR 0036): its capture projected onto nine spherical harmonics,
// convolved with the cosine lobe (common.wgsl's sh_irradiance basis). One workgroup over the
// 16x16 mip, each thread a fixed share summed in a fixed order: the same coefficients every run.

@group(0) @binding(0) var cube: texture_cube<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<storage, read_write> out_sh: array<vec4<f32>, 9>;

const PI: f32 = 3.14159265359;
// The capture's mip read, and its texels across a face (probe.rs's PROBE_SIZE >> SH_MIP).
const SH_MIP: f32 = 3.0;
const SH_SIZE: u32 = 16u;
const THREADS: u32 = 64u;

var<workgroup> part: array<array<vec4<f32>, 9>, 64>;

#import cube_face

@compute @workgroup_size(64)
fn cs_sh(@builtin(local_invocation_index) li: u32) {
    var acc: array<vec4<f32>, 9>;
    let per_face = SH_SIZE * SH_SIZE;
    for (var t = li; t < 6u * per_face; t = t + THREADS) {
        let face = t / per_face;
        let rest = t % per_face;
        let uv = (vec2<f32>(f32(rest % SH_SIZE), f32(rest / SH_SIZE)) + 0.5) / f32(SH_SIZE);
        let c = face_dir(face, uv);
        var col = textureSampleLevel(cube, samp, c, SH_MIP).rgb;
        col = clamp(select(col, vec3<f32>(0.0), col != col), vec3<f32>(0.0), vec3<f32>(60000.0));
        // The capture is the world mirrored in Z (probe.rs's FACES).
        let n = vec3<f32>(c.x, c.y, -c.z);
        // The texel's solid angle.
        let a = uv * 2.0 - 1.0;
        let sa = 4.0 / f32(per_face) / pow(1.0 + dot(a, a), 1.5);
        let w = col * sa;
        acc[0] += vec4<f32>(w * 0.282095, 0.0);
        acc[1] += vec4<f32>(w * (0.488603 * n.y), 0.0);
        acc[2] += vec4<f32>(w * (0.488603 * n.z), 0.0);
        acc[3] += vec4<f32>(w * (0.488603 * n.x), 0.0);
        acc[4] += vec4<f32>(w * (1.092548 * n.x * n.y), 0.0);
        acc[5] += vec4<f32>(w * (1.092548 * n.y * n.z), 0.0);
        acc[6] += vec4<f32>(w * (0.315392 * (3.0 * n.z * n.z - 1.0)), 0.0);
        acc[7] += vec4<f32>(w * (1.092548 * n.x * n.z), 0.0);
        acc[8] += vec4<f32>(w * (0.546274 * (n.x * n.x - n.y * n.y)), 0.0);
    }
    part[li] = acc;
    workgroupBarrier();
    for (var s = THREADS / 2u; s > 0u; s = s >> 1u) {
        if (li < s) {
            for (var k = 0u; k < 9u; k = k + 1u) {
                part[li][k] += part[li + s][k];
            }
        }
        workgroupBarrier();
    }
    if (li == 0u) {
        // Convolved with the cosine lobe: pi for band 0, 2 pi / 3 for band 1, pi / 4 for band 2.
        for (var k = 0u; k < 9u; k = k + 1u) {
            let band = select(select(PI / 4.0, 2.0 * PI / 3.0, k < 4u), PI, k == 0u);
            out_sh[k] = part[0][k] * band;
        }
    }
}
