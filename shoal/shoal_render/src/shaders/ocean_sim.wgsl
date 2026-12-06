// The sea's waves summed each frame (ADR 0033): three cascades of 256² plane waves, their
// spectrum made on the CPU (`ocean_spectrum.rs`), turned on to the sea's clock here and summed
// by an inverse FFT along rows and then along columns, each row in one workgroup. What comes
// out, per cascade, is laid in two textures with their mips: the displacement (sideways x,
// height, sideways z, foam) and the derivatives (height's slope along x and z, and how the
// sideways shift stretches the surface along x and along z).
//
// Every field is a function of the spectrum and the sea's clock alone. The foam besides keeps
// what it had, fading, where the surface no longer folds; summed again at the same time it is
// the same (the fresh foam's maximum with its own old self, unfaded).

const SIZE: u32 = 256u;
const LOG_SIZE: u32 = 8u;
const TAU: f32 = 6.28318530718;

struct Sim {
    // x the fraction of the sea's period gone, y the choppiness, z how much of the old foam
    // stays this frame (0…1), w the stretch under which the surface foams.
    a: vec4<f32>,
    // x how much less stretch than `a.w` makes the foam whole.
    b: vec4<f32>,
    // Each cascade's patch, metres a side.
    patches: vec4<f32>,
};

@group(0) @binding(0) var<uniform> sim: Sim;
// Per texel of each cascade: h0(k) (xy) and conj(h0(−k)) (zw).
@group(0) @binding(1) var<storage, read> spectrum: array<vec4<f32>>;
// Per texel of each cascade: its wave's whole turns in the sea's period.
@group(0) @binding(2) var<storage, read> turns: array<f32>;
// Per texel of each cascade, four complex numbers in two vec4s: the spectra of
// Dx + i Dz, h + i ∂Dx/∂z, ∂h/∂x + i ∂h/∂z and ∂Dx/∂x + i ∂Dz/∂z, then (after the FFT)
// those fields themselves.
@group(0) @binding(3) var<storage, read_write> fft: array<vec4<f32>>;
// The foam each texel of each cascade keeps from frame to frame.
@group(0) @binding(4) var<storage, read_write> foam: array<f32>;
@group(0) @binding(5) var disp_out: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(6) var deriv_out: texture_storage_2d_array<rgba16float, write>;

fn texel(x: u32, y: u32, c: u32) -> u32 {
    return (c * SIZE + y) * SIZE + x;
}

// A side's index as a signed wavenumber step: 0…N/2−1, then −N/2…−1.
fn signed_step(i: u32) -> f32 {
    return select(f32(i), f32(i) - f32(SIZE), i >= SIZE / 2u);
}

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// The spectrum at the sea's clock: h(k, t) = h0 e^{−iφ} + conj(h0(−k)) e^{iφ}, and the
// spectra of the fields drawn from it.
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

// One row (or column) of four complex numbers a texel, in the workgroup's memory.
var<workgroup> row: array<vec4<f32>, 512>;

// w times each of the two complex numbers in v.
fn cmul2(w: vec2<f32>, v: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(cmul(w, v.xy), cmul(w, v.zw));
}

// The inverse DFT (Σ a_n e^{+2πi nm/N}, no scale) of the line of texels `base + i stride`, by
// thread `i`: laid in bit-reversed order, then log2 N rounds of butterflies, each thread
// writing its own output from the last round's values (`ocean_spectrum::fft_like_shader`).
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

// Along rows: one workgroup a row (x of the id) of a cascade (y).
@compute @workgroup_size(256, 1, 1)
fn fft_rows(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    fft_line(texel(0u, wg.x, wg.y), 1u, i);
}

// Along columns: one workgroup a column (x of the id) of a cascade (y).
@compute @workgroup_size(256, 1, 1)
fn fft_cols(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    fft_line(texel(wg.x, 0u, wg.y), SIZE, i);
}

// The fields at each texel into the textures' first mip, and the foam: fresh where the
// sideways shift squeezes the surface (its Jacobian under `a.w`), the old fading.
@compute @workgroup_size(16, 16, 1)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = texel(id.x, id.y, id.z);
    let v0 = fft[t * 2u];
    let v1 = fft[t * 2u + 1u];
    // v0: Dx, Dz, h, ∂Dx/∂z; v1: ∂h/∂x, ∂h/∂z, ∂Dx/∂x, ∂Dz/∂z.
    let jac = (1.0 + v1.z) * (1.0 + v1.w) - v0.w * v0.w;
    let fresh = clamp((sim.a.w - jac) / max(sim.b.x, 1e-3), 0.0, 1.0);
    let kept = max(foam[t] * sim.a.z, fresh);
    foam[t] = kept;
    let at = vec2<i32>(id.xy);
    textureStore(disp_out, at, i32(id.z), vec4<f32>(v0.x, v0.z, v0.y, kept));
    textureStore(deriv_out, at, i32(id.z), v1);
}
