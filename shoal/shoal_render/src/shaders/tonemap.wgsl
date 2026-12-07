// HDR to display: exposure, bloom mixed in, the rods' blue shift in the dark, the vignette, AgX's tone curve, the grade (post.rs,
// ADR 0037), AgX's display transform, film grain and dither; then the sRGB target encodes.

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct Post {
    exposure: f32,
    bloom_strength: f32,
    vignette: f32,
    frame: f32,
    grain: f32,     // film grain, a share of the pixel's light
    graded: f32,    // 1 to read the grade's table, 0 for none
    lut_size: f32,
    purkinje: f32,  // how far the rods take over where the frame is dim, 0 to 1
};
@group(0) @binding(3) var<uniform> post: Post;
@group(0) @binding(4) var grade_lut: texture_3d<f32>;
// [linear pre-exposure, EV100, -, -] (ADR 0002): what the frame's light was multiplied by.
@group(0) @binding(5) var<storage, read> exposure_state: array<f32, 4>;

// The Purkinje shift (ADR 0042). Over MESOPIC_TOP (nits) the cones see alone; under
// MESOPIC_FOOT the rods alone, and between them the rods take over as the light falls (on a log
// scale). The rods see no colour, more of blue-green and next to nothing of red: their light is
// the scotopic luminance (Larson, Rushmeier and Piatko 1997, from CIE XYZ), scaled so white
// keeps its brightness, seen in PURKINJE_TINT, the cool cast night has.
const MESOPIC_TOP: f32 = 3.0;
const MESOPIC_FOOT: f32 = 0.001;
const PURKINJE_TINT: vec3<f32> = vec3<f32>(0.72, 0.86, 1.0);
// The scotopic luminance of white (D65) over its photopic.
const SCOTOPIC_WHITE: f32 = 2.57;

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

// A hash of a pixel and a frame, in [0, 1).
fn hash3(p: vec3<u32>) -> f32 {
    var h = p.x * 1664525u + p.y * 1013904223u + p.z * 2654435769u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: Out;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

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
fn fs(i: Out) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(hdr, samp, i.uv, 0.0).rgb;
    // Bloom moves light rather than adding it: the blurred picture mixed in by its strength.
    c = mix(c, textureSampleLevel(bloom, samp, i.uv, 0.0).rgb, post.bloom_strength);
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
    // Film grain: a pixel's light scattered by a share, more in the mid-tones than at black.
    let px = vec2<u32>(i.clip.xy);
    let fg = hash3(vec3<u32>(px, u32(post.frame) + 7919u)) * 2.0 - 1.0;
    o *= 1.0 + fg * post.grain * (1.0 - 0.5 * sqrt(clamp(dot(o, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0)));
    // Tiny dither against banding.
    let n = hash3(vec3<u32>(px, u32(post.frame)));
    o += (n - 0.5) / 255.0;
    return vec4<f32>(o, 1.0);
}
