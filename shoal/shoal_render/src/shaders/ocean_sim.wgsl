// Three 256² wave cascades by inverse FFT, rows then columns (ADR 0033).

const SIZE: u32 = 256u;
const LOG_SIZE: u32 = 8u;
const TAU: f32 = 6.28318530718;

struct Sim {
    // x period share gone, y choppiness, z old foam kept (0…1), w stretch under which it foams.
    a: vec4<f32>,
    // x how much less than `a.w` makes the foam whole, yz how much sooner a face falling so foams.
    b: vec4<f32>,
    // Metres a side.
    patches: vec4<f32>,
};

@group(0) @binding(0) var<uniform> sim: Sim;
// h0(k) (xy) and conj(h0(−k)) (zw).
@group(0) @binding(1) var<storage, read> spectrum: array<vec4<f32>>;
// Each wave's whole turns in the sea's period.
@group(0) @binding(2) var<storage, read> turns: array<f32>;
// Dx + i Dz, h + i ∂Dx/∂z, ∂h/∂x + i ∂h/∂z, ∂Dx/∂x + i ∂Dz/∂z: spectra, then fields.
@group(0) @binding(3) var<storage, read_write> fft: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> foam: array<f32>;
@group(0) @binding(5) var disp_out: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(6) var deriv_out: texture_storage_2d_array<rgba16float, write>;

fn texel(x: u32, y: u32, c: u32) -> u32 {
    return (c * SIZE + y) * SIZE + x;
}

// 0…N/2−1, then −N/2…−1.
fn signed_step(i: u32) -> f32 {
    return select(f32(i), f32(i) - f32(SIZE), i >= SIZE / 2u);
}

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// h(k, t) = h0 e^{−iφ} + conj(h0(−k)) e^{iφ}, and the spectra of the fields drawn from it.
@compute @workgroup_size(16, 16, 1)
fn spectrum_at(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = texel(id.x, id.y, id.z);
    let h0 = spectrum[t];
    let phase = TAU * fract(turns[t] * sim.a.x);
    let e = vec2<f32>(cos(phase), sin(phase));
    let h = cmul(h0.xy, vec2<f32>(e.x, -e.y)) + cmul(h0.zw, e);
    let step = TAU / sim.patches[id.z];
    let k = vec2<f32>(signed_step(id.x), signed_step(id.y)) * step;
    let kl = length(k);
    let lam = sim.a.y;
    var o0 = vec4<f32>(0.0);
    var o1 = vec4<f32>(0.0);
    if (kl > 0.0) {
        let kh = k / kl;
        // Dx + i Dz: λ i k̂ h each way.
        let d = cmul(h, vec2<f32>(-kh.y, kh.x) * lam);
        // h + i ∂Dx/∂z.
        let hx = cmul(h, vec2<f32>(1.0, -lam * k.y * kh.x));
        // ∂h/∂x + i ∂h/∂z: i k h each way.
        let s = cmul(h, vec2<f32>(-k.y, k.x));
        // ∂Dx/∂x + i ∂Dz/∂z: −λ k k̂ h each way.
        let j = cmul(h, vec2<f32>(-lam * k.x * kh.x, -lam * k.y * kh.y));
        o0 = vec4<f32>(d, hx);
        o1 = vec4<f32>(s, j);
    }
    fft[t * 2u] = o0;
    fft[t * 2u + 1u] = o1;
}

// One row (or column), four complex numbers a texel.
var<workgroup> row: array<vec4<f32>, 512>;

fn cmul2(w: vec2<f32>, v: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(cmul(w, v.xy), cmul(w, v.zw));
}

// Σ a_n e^{+2πi nm/N}, unscaled, as `ocean_spectrum::fft_like_shader` does it.
fn fft_line(base: u32, stride: u32, i: u32) {
    let at = (base + i * stride) * 2u;
    let r = reverseBits(i) >> (32u - LOG_SIZE);
    row[r] = fft[at];
    row[r + SIZE] = fft[at + 1u];
    workgroupBarrier();
    for (var s = 0u; s < LOG_SIZE; s = s + 1u) {
        let half = 1u << s;
        let block = half * 2u;
        let j = i & (block - 1u);
        let jj = j & (half - 1u);
        let lo = i - j + jj;
        let angle = TAU * f32(jj) / f32(block);
        let w = vec2<f32>(cos(angle), sin(angle));
        let sign = select(-1.0, 1.0, j < half);
        let out0 = row[lo] + sign * cmul2(w, row[lo + half]);
        let out1 = row[SIZE + lo] + sign * cmul2(w, row[SIZE + lo + half]);
        workgroupBarrier();
        row[i] = out0;
        row[SIZE + i] = out1;
        workgroupBarrier();
    }
    fft[at] = row[i];
    fft[at + 1u] = row[SIZE + i];
}

// One workgroup a row (x of the id) of a cascade (y).
@compute @workgroup_size(256, 1, 1)
fn fft_rows(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    fft_line(texel(0u, wg.x, wg.y), 1u, i);
}

@compute @workgroup_size(256, 1, 1)
fn fft_cols(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    fft_line(texel(wg.x, 0u, wg.y), SIZE, i);
}

// Foam fresh where the sideways shift squeezes the surface (Jacobian under `a.w`), old fading.
@compute @workgroup_size(16, 16, 1)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = texel(id.x, id.y, id.z);
    let v0 = fft[t * 2u];
    let v1 = fft[t * 2u + 1u];
    // v0: Dx, Dz, h, ∂Dx/∂z; v1: ∂h/∂x, ∂h/∂z, ∂Dx/∂x, ∂Dz/∂z.
    let jac = (1.0 + v1.z) * (1.0 + v1.w) - v0.w * v0.w;
    let folds = jac + dot(v1.xy, sim.b.yz);
    let fresh = clamp((sim.a.w - folds) / max(sim.b.x, 1e-3), 0.0, 1.0);
    let kept = max(foam[t] * sim.a.z, fresh);
    foam[t] = kept;
    let at = vec2<i32>(id.xy);
    textureStore(disp_out, at, i32(id.z), vec4<f32>(v0.x, v0.z, v0.y, kept));
    textureStore(deriv_out, at, i32(id.z), v1);
}
