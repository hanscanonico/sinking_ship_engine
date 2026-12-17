// Colours arrive as sRGB with straight alpha and are blended in linear light, premultiplied.

struct Globals {
    // Physical pixels.
    screen: vec2<f32>,
    srgb_target: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(1) @binding(0) var image: texture_2d<f32>;

struct VIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) local: vec2<f32>,
    @location(3) shape: vec4<f32>,
    @location(4) clip: vec4<f32>,
    @location(5) color: vec4<f32>,
    @location(6) mode: u32,
};

struct VOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) shape: vec4<f32>,
    @location(3) @interpolate(flat) clip: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) @interpolate(flat) mode: u32,
};

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let ndc = v.pos / g.screen * 2.0 - 1.0;
    o.position = vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0);
    o.uv = v.uv;
    o.local = v.local;
    o.shape = v.shape;
    o.clip = v.clip;
    o.color = vec4<f32>(srgb_to_linear(v.color.rgb) * v.color.a, v.color.a);
    o.mode = v.mode;
    return o;
}

fn sd_round_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - h + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn shape_coverage(p: vec2<f32>, s: vec4<f32>) -> f32 {
    var d = sd_round_box(p, s.xy, s.z);
    if (s.w > 0.0) {
        // A border: inside the shape, outside it shrunk by its width.
        d = max(d, -(d + s.w));
    }
    return clamp(0.5 - d, 0.0, 1.0);
}

// An image's smaller copies taken a little late: crisp, and still without sparkle.
const SHARPER: f32 = 0.7;

@fragment
fn fs(in: VOut) -> @location(0) vec4<f32> {
    // Taken here, where every pixel of a quad comes: a branch may not.
    let across = dpdx(in.uv);
    let down = dpdy(in.uv);
    let p = in.position.xy;
    if (p.x < in.clip.x || p.y < in.clip.y || p.x >= in.clip.z || p.y >= in.clip.w) {
        discard;
    }
    var out: vec4<f32>;
    if (in.mode == 1u) {
        let size = vec2<f32>(textureDimensions(atlas));
        let a = textureSampleLevel(atlas, samp, in.uv / size, 0.0).r;
        out = in.color * a;
    } else if (in.mode == 2u) {
        let t = textureSampleGrad(image, samp, in.uv, across * SHARPER, down * SHARPER);
        out = vec4<f32>(t.rgb * t.a, t.a) * in.color * shape_coverage(in.local, in.shape);
    } else {
        out = in.color * shape_coverage(in.local, in.shape);
    }
    if (g.srgb_target < 0.5 && out.a > 0.0) {
        // No sRGB target: encode here, so blending then happens in sRGB space.
        out = vec4<f32>(linear_to_srgb(out.rgb / out.a) * out.a, out.a);
    }
    return out;
}
