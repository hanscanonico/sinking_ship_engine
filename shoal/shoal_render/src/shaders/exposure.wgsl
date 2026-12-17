// Automatic exposure: a log2 luminance histogram of the pre-exposed HDR target, aimed at grey.

struct MeterParams {
    a: vec4<f32>,   // x min log2 luminance, y log2 range, z dt (s), w snap (1 = adapt at once)
    b: vec4<f32>,   // x = min EV100, y = max EV100, z = compensation (EV), w = speed up (1/s)
    c: vec4<f32>,   // x speed down (1/s), y low percentile, z high percentile, w centre weight
    d: vec4<f32>,   // x highlights' share (0 off), y their stops over grey, z most stopped down
    w: vec4<f32>,   // white balance: x share (0 off), y spare stops, z most stops, w speed (1/s)
};

// How warm a colour is, log2(red / blue), counted in steps over this many stops either side.
const WARM_REACH: f32 = 4.0;
const WARM_STEPS: f32 = 64.0;

// 1 at the corners, 1 + the centre weight in the middle (exposure.rs's `centre_weight`).
fn centre_weight(uv: vec2<f32>) -> u32 {
    let d = (uv - 0.5) * 2.0;
    let fall = clamp(1.0 - dot(d, d) * 0.5, 0.0, 1.0);
    return 1u + u32(round(mp.c.w * fall * fall));
}
@group(0) @binding(0) var hdr: texture_2d<f32>;
// The last two: the warmth summed, and the weight it was summed over.
@group(0) @binding(1) var<storage, read_write> hist: array<atomic<u32>, 258>;
@group(0) @binding(2) var<storage, read_write> state: array<f32, 4>;
@group(0) @binding(3) var<uniform> mp: MeterParams;

var<workgroup> local_bins: array<atomic<u32>, 256>;
var<workgroup> local_warm: array<atomic<u32>, 2>;

@compute @workgroup_size(16, 16)
fn build(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    atomicStore(&local_bins[li], 0u);
    if (li < 2u) { atomicStore(&local_warm[li], 0u); }
    workgroupBarrier();
    let dims = textureDimensions(hdr);
    let p = gid.xy * 2u;
    if (p.x < dims.x && p.y < dims.y) {
        let c = textureLoad(hdr, vec2<i32>(p), 0).rgb;
        let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) / max(state[0], 1e-30);
        var bin = 0u;
        if (lum > 1e-6) {
            let t = (log2(lum) - mp.a.x) / mp.a.y;
            bin = u32(clamp(t * 254.0 + 1.0, 1.0, 255.0));
        }
        atomicAdd(&local_bins[bin], centre_weight((vec2<f32>(p) + 0.5) / vec2<f32>(dims)));
        if (bin > 0u && mp.w.x > 0.0) {
            let warmth = clamp(log2(max(c.r, 1e-6) / max(c.b, 1e-6)), -WARM_REACH, WARM_REACH);
            atomicAdd(&local_warm[0], u32(round((warmth + WARM_REACH) * WARM_STEPS)));
            atomicAdd(&local_warm[1], 1u);
        }
    }
    workgroupBarrier();
    let n = atomicLoad(&local_bins[li]);
    if (n > 0u) {
        atomicAdd(&hist[li], n);
    }
    if (li < 2u) {
        let warm = atomicLoad(&local_warm[li]);
        if (warm > 0u) { atomicAdd(&hist[256u + li], warm); }
    }
}

var<workgroup> counts: array<u32, 256>;

// The log2 luminance a share of the counted pixels lies under (exposure.rs's `under_share`).
fn under_share(total: f32, share: f32) -> f32 {
    let at = total * share;
    var seen = 0.0;
    for (var i = 1u; i < 256u; i = i + 1u) {
        let n = f32(counts[i]);
        if (n > 0.0 && seen + n >= at) {
            let into = clamp((at - seen) / n, 0.0, 1.0);
            return mp.a.x + (f32(i) - 1.0 + into) / 254.0 * mp.a.y;
        }
        seen += n;
    }
    return mp.a.x + mp.a.y;
}

@compute @workgroup_size(256)
fn average(@builtin(local_invocation_index) li: u32) {
    counts[li] = atomicLoad(&hist[li]);
    atomicStore(&hist[li], 0u);
    workgroupBarrier();
    if (li != 0u) { return; }
    var total = 0.0;
    for (var i = 1u; i < 256u; i = i + 1u) { total += f32(counts[i]); }
    let warm_sum = f32(atomicExchange(&hist[256], 0u));
    let warm_over = f32(atomicExchange(&hist[257], 0u));
    if (mp.w.x > 0.0 && warm_over > 0.0) {
        // exposure.rs's `WhiteBalance::stops`.
        let warmth = warm_sum / warm_over / WARM_STEPS - WARM_REACH;
        let aim = min(max(warmth - mp.w.y, 0.0) * mp.w.x, mp.w.z);
        let rate = select(1.0 - exp(-mp.a.z * mp.w.w), 1.0, mp.a.w > 0.5);
        state[2] += (aim - state[2]) * rate;
    } else {
        state[2] = 0.0;
    }
    var ev = state[1];
    if (total > 0.0) {
        let lo = total * mp.c.y;
        let hi = total * mp.c.z;
        var seen = 0.0;
        var sum = 0.0;
        var weight = 0.0;
        for (var i = 1u; i < 256u; i = i + 1u) {
            let n = f32(counts[i]);
            let take = max(0.0, min(seen + n, hi) - max(seen, lo));
            seen += n;
            if (take > 0.0) {
                let log_lum = mp.a.x + (f32(i) - 0.5) / 254.0 * mp.a.y;
                sum += log_lum * take;
                weight += take;
            }
        }
        if (weight > 0.0) {
            let avg_log = sum / weight;
            // Middle grey at K = 12.5, stopped down for the highlights (exposure.rs's `aimed_ev`).
            var aim = avg_log + log2(100.0 / 12.5) - mp.b.z;
            if (mp.d.x > 0.0) {
                let held = under_share(total, mp.d.x) + log2(100.0 / 12.5) - mp.d.y;
                aim += clamp(held - aim, 0.0, mp.d.z);
            }
            let target_ev = clamp(aim, mp.b.x, mp.b.y);
            if (mp.a.w > 0.5) {
                ev = target_ev;
            } else {
                let speed = select(mp.c.x, mp.b.w, target_ev > ev);
                ev = ev + (target_ev - ev) * (1.0 - exp(-mp.a.z * speed));
            }
        }
    }
    state[1] = ev;
    state[0] = 1.0 / (1.2 * exp2(ev));
}
