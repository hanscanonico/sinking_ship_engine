// Room probe irradiance as 9 SH (ADR 0036); fixed shares in a fixed order: same every run.

@group(0) @binding(0) var cube: texture_cube<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<storage, read_write> out_sh: array<vec4<f32>, 9>;

// SH_SIZE is probe.rs's PROBE_SIZE >> SH_MIP.
const SH_MIP: f32 = 3.0;
const SH_SIZE: u32 = 16u;
const THREADS: u32 = 64u;

var<workgroup> part: array<array<vec4<f32>, 9>, 64>;

#import cube_face
#import sh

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
        let a = uv * 2.0 - 1.0;
        let sa = 4.0 / f32(per_face) / pow(1.0 + dot(a, a), 1.5);
        let w = col * sa;
        var basis = sh_basis(n);
        for (var k = 0u; k < 9u; k = k + 1u) {
            acc[k] += vec4<f32>(w * basis[k], 0.0);
        }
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
        for (var k = 0u; k < 9u; k = k + 1u) {
            out_sh[k] = part[0][k] * sh_band(k);
        }
    }
}
