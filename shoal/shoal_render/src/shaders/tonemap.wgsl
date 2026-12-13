// HDR to display (ADR 0037): exposure, bloom, Purkinje, vignette, AgX, grade, grain, dither.

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct Post {
    exposure: f32,
    bloom_strength: f32,
    vignette: f32,
    frame: f32,
    grain: f32,     // a share of the pixel's light
    graded: f32,
    lut_size: f32,
    purkinje: f32,  // how far the rods take over where the frame is dim, 0 to 1
    // ADR 0096: (share of the stops past the spare moved back, spare, most, w = on).
    local_lift: vec4<f32>,
    local_lower: vec4<f32>,
};
@group(0) @binding(3) var<uniform> post: Post;
@group(0) @binding(4) var grade_lut: texture_3d<f32>;
// [linear pre-exposure, EV100, -, -] (ADR 0002).
@group(0) @binding(5) var<storage, read> exposure_state: array<f32, 4>;
// Pre-exposed stops (log2) of the light round each texel (local.wgsl, ADR 0096).
@group(0) @binding(6) var local_tex: texture_2d<f32>;

// Middle grey, and the stops apart past which a texel counts as across an edge.
const LOCAL_MIDDLE: f32 = -2.474;
const LOCAL_EDGE: f32 = 2.0;

// Mirrors `LocalExposure::stops`: the texels on the pixel's own side of an edge weigh most.
fn local_stops(uv: vec2<f32>, c: vec3<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(local_tex));
    let at = uv * vec2<f32>(size) - 0.5;
    let base = floor(at);
    let f = at - base;
    let own = log2(max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0001));
    var sum = 0.0;
    var weight = 0.0;
    for (var k = 0; k < 4; k++) {
        let corner = vec2<i32>(k & 1, k >> 1);
        let texel = clamp(vec2<i32>(base) + corner, vec2<i32>(0), size - 1);
        let l = textureLoad(local_tex, texel, 0).r;
        let share = mix(1.0 - f, f, vec2<f32>(corner));
        let apart = (l - own) / LOCAL_EDGE;
        let w = share.x * share.y * (exp(-0.5 * apart * apart) + 0.001);
        sum += l * w;
        weight += w;
    }
    let around = sum / max(weight, 1e-9) - LOCAL_MIDDLE;
    let side = select(post.local_lift, post.local_lower, around > 0.0);
    let moved = min(max(abs(around) - side.y, 0.0) * side.x, side.z);
    return select(moved, -moved, around > 0.0);
}

// Purkinje (ADR 0042): rods by log nits between the two, scotopic per Larson et al. 1997.
const MESOPIC_TOP: f32 = 3.0;
const MESOPIC_FOOT: f32 = 0.001;
const PURKINJE_TINT: vec3<f32> = vec3<f32>(0.72, 0.86, 1.0);
const SCOTOPIC_WHITE: f32 = 2.57; // D65's scotopic luminance over its photopic

fn purkinje(c: vec3<f32>) -> vec3<f32> {
    let pre = max(exposure_state[0], 1e-30);
    let light = c / pre;
    let x = dot(light, vec3<f32>(0.4124, 0.3576, 0.1805));
    let y = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    let z = dot(light, vec3<f32>(0.0193, 0.1192, 0.9505));
    if (y <= 0.0) { return c; }
    let scotopic = max(y * (1.33 * (1.0 + (y + z) / max(x, y * 1e-3)) - 1.68), 0.0) / SCOTOPIC_WHITE;
    let rods = post.purkinje * (1.0 - smoothstep(log2(MESOPIC_FOOT), log2(MESOPIC_TOP), log2(y)));
    let tint = PURKINJE_TINT / dot(PURKINJE_TINT, vec3<f32>(0.2126, 0.7152, 0.0722));
    return mix(c, tint * (scotopic * pre), rods);
}

// In [0, 1).
fn hash3(p: vec3<u32>) -> f32 {
    var h = p.x * 1664525u + p.y * 1013904223u + p.z * 2654435769u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

#import fullscreen

// AgX (Troy Sobotka), polynomial fit by Benjamin Wrensch.
fn agx_contrast(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}
fn agx(c: vec3<f32>) -> vec3<f32> {
    let m = mat3x3<f32>(
        vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104));
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var v = m * c;
    v = clamp(log2(max(v, vec3<f32>(1e-10))), vec3<f32>(min_ev), vec3<f32>(max_ev));
    v = (v - min_ev) / (max_ev - min_ev);
    return agx_contrast(v);
}
fn agx_eotf(c: vec3<f32>) -> vec3<f32> {
    let m = mat3x3<f32>(
        vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116));
    // agx() output is display-encoded; undo the 2.2 gamma so the sRGB target re-encodes it.
    return pow(max(m * c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(hdr, samp, i.uv, 0.0).rgb;
    var glare = textureSampleLevel(bloom, samp, i.uv, 0.0).rgb;
    if (post.local_lift.w > 0.5) {
        // A region lowered takes its glare down with it; one lifted does not.
        let gain = exp2(local_stops(i.uv, c));
        c *= gain;
        glare *= min(gain, 1.0);
    }
    // Bloom moves light rather than adding it.
    c = mix(c, glare, post.bloom_strength);
    if (post.purkinje > 0.0) {
        c = purkinje(c);
    }
    c *= post.exposure;
    let d = distance(i.uv, vec2<f32>(0.5));
    c *= mix(1.0, smoothstep(0.85, 0.25, d), post.vignette);
    var a = agx(c);
    if (post.graded > 0.5) {
        // The table's lattice points at its texels' middles.
        let n = post.lut_size;
        let at = clamp(a, vec3<f32>(0.0), vec3<f32>(1.0)) * ((n - 1.0) / n) + 0.5 / n;
        a = textureSampleLevel(grade_lut, samp, at, 0.0).rgb;
    }
    var o = agx_eotf(a);
    // Grain, more in the mid-tones than at black.
    let px = vec2<u32>(i.clip.xy);
    let fg = hash3(vec3<u32>(px, u32(post.frame) + 7919u)) * 2.0 - 1.0;
    o *= 1.0 + fg * post.grain * (1.0 - 0.5 * sqrt(clamp(dot(o, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0)));
    // Dither against banding.
    let n = hash3(vec3<u32>(px, u32(post.frame)));
    o += (n - 0.5) / 255.0;
    return vec4<f32>(o, 1.0);
}
