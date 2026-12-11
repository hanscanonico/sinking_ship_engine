// Automatic exposure: a histogram of log2 luminance over the (pre-exposed) HDR target, then
// one workgroup averages the middle of it, aims at middle grey and adapts the stored EV100.

struct MeterParams {
    a: vec4<f32>,   // x = min log2 luminance, y = log2 range, z = dt (s), w = snap (1 = adapt at once)
    b: vec4<f32>,   // x = min EV100, y = max EV100, z = compensation (EV), w = speed up (1/s)
    c: vec4<f32>,   // x = speed down (1/s), y = low percentile, z = high percentile, w = centre weight
    d: vec4<f32>,   // x = the highlights' share of the frame (0 = not held), y = stops over grey they are held to, z = the most stopped down for them
};

// How many times a pixel counts: 1 at the frame's corners, 1 + the centre weight in its middle,
// falling off over an ellipse the frame's shape (exposure.rs's `centre_weight`).
fn centre_weight(uv: vec2<f32>) -> u32 {
    let d = (uv - 0.5) * 2.0;
    let fall = clamp(1.0 - dot(d, d) * 0.5, 0.0, 1.0);
    return 1u + u32(round(mp.c.w * fall * fall));
}
@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> hist: array<atomic<u32>, 256>;
@group(0) @binding(2) var<storage, read_write> state: array<f32, 4>;
@group(0) @binding(3) var<uniform> mp: MeterParams;

var<workgroup> local_bins: array<atomic<u32>, 256>;

@compute @workgroup_size(16, 16)
fn build(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    atomicStore(&local_bins[li], 0u);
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
    }
    workgroupBarrier();
    let n = atomicLoad(&local_bins[li]);
    if (n > 0u) {
        atomicAdd(&hist[li], n);
    }
}

var<workgroup> counts: array<u32, 256>;

// The log2 luminance a share of the counted pixels lies under: the place within the bin the
// share falls in, by how far into its count (exposure.rs's `under_share`).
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
    var ev = state[1];
    if (total > 0.0) {
        let lo = total * mp.c.y;
        let hi = total * mp.c.z;
        var seen = 0.0;
        var sum = 0.0;
        var weight = 0.0;
        for (var i = 1u; i < 256u; i = i + 1u) {
            let n = f32(counts[i]);
            // The part of this bin inside [lo, hi].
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
            // EV100 that puts the average at middle grey (K = 12.5); stopped down, by so much
            // at most, toward the one that puts the highlights their stops over it
            // (exposure.rs's `aimed_ev`).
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
