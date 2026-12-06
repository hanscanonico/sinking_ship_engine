// Bloom: 13-tap downsample (Jimenez, CoD:AW) with a soft threshold on the first pass (none by
// default: post.rs's BLOOM_THRESHOLD), tent upsample blended back up the chain (each level
// mixed with the wider one by BLOOM_SCATTER, the pipeline's blend constant), so the top level
// holds the picture's light, blurred, and no more (ADR 0037).

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
struct BloomParams { texel: vec2<f32>, threshold: f32, first: f32 };
@group(0) @binding(2) var<uniform> bp: BloomParams;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: Out;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

fn s(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(src, samp, uv, 0.0).rgb; }

/// The brightest a pixel blooms as, in pre-exposed units (1 is white).
const BLOOM_CEILING: f32 = 8.0;

fn karis(c: vec3<f32>) -> f32 { return 1.0 / (1.0 + dot(c, vec3<f32>(0.2126, 0.7152, 0.0722))); }

@fragment
fn down(i: Out) -> @location(0) vec4<f32> {
    let t = bp.texel;
    let a = s(i.uv + t * vec2<f32>(-2.0, -2.0));
    let b = s(i.uv + t * vec2<f32>(0.0, -2.0));
    let c = s(i.uv + t * vec2<f32>(2.0, -2.0));
    let d = s(i.uv + t * vec2<f32>(-2.0, 0.0));
    let e = s(i.uv);
    let f = s(i.uv + t * vec2<f32>(2.0, 0.0));
    let gg = s(i.uv + t * vec2<f32>(-2.0, 2.0));
    let h = s(i.uv + t * vec2<f32>(0.0, 2.0));
    let ii = s(i.uv + t * vec2<f32>(2.0, 2.0));
    let j = s(i.uv + t * vec2<f32>(-1.0, -1.0));
    let k = s(i.uv + t * vec2<f32>(1.0, -1.0));
    let l = s(i.uv + t * vec2<f32>(-1.0, 1.0));
    let m = s(i.uv + t * vec2<f32>(1.0, 1.0));
    var col: vec3<f32>;
    if (bp.first > 0.5) {
        // Karis average on the first downsample kills fireflies.
        let g0 = (a + b + d + e) * 0.25;
        let g1 = (b + c + e + f) * 0.25;
        let g2 = (d + e + gg + h) * 0.25;
        let g3 = (e + f + h + ii) * 0.25;
        let g4 = (j + k + l + m) * 0.25;
        col = (g0 * karis(g0) + g1 * karis(g1) + g2 * karis(g2) + g3 * karis(g3)) * 0.125 + g4 * karis(g4) * 0.5;
        col = col / (0.125 * (karis(g0) + karis(g1) + karis(g2) + karis(g3)) + 0.5 * karis(g4));
        let br = max(col.r, max(col.g, col.b));
        let soft = clamp(br - bp.threshold * 0.5, 0.0, bp.threshold) ;
        let w = max(soft * soft / (4.0 * bp.threshold + 1e-4), br - bp.threshold) / max(br, 1e-4);
        col = col * w;
        // A ceiling on what blooms: a sunlit pane seen from a dark room, pre-exposed to tens of
        // times white, would otherwise flood a third of the frame.
        let over = max(col.r, max(col.g, col.b));
        col = col * min(1.0, BLOOM_CEILING / max(over, 1e-4));
    } else {
        col = e * 0.125 + (a + c + gg + ii) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
    }
    return vec4<f32>(col, 1.0);
}

@fragment
fn up(i: Out) -> @location(0) vec4<f32> {
    let t = bp.texel;
    var c = s(i.uv) * 4.0;
    c += (s(i.uv + vec2<f32>(-t.x, 0.0)) + s(i.uv + vec2<f32>(t.x, 0.0)) + s(i.uv + vec2<f32>(0.0, -t.y)) + s(i.uv + vec2<f32>(0.0, t.y))) * 2.0;
    c += s(i.uv + vec2<f32>(-t.x, -t.y)) + s(i.uv + vec2<f32>(t.x, -t.y)) + s(i.uv + vec2<f32>(-t.x, t.y)) + s(i.uv + vec2<f32>(t.x, t.y));
    return vec4<f32>(c / 16.0, 1.0);
}
