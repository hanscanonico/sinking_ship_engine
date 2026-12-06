// FXAA 3.11 (Timothy Lottes), the PC quality path at preset 15, over the tonemapped frame.
// The frame is read from an sRGB target, so it arrives linear and edges blend in linear light;
// luma is worked out here, perceptually (the square root of linear luma, near enough gamma 2).

@group(0) @binding(0) var ldr: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct Out { @builtin(position) clip: vec4<f32> };

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: Out;
    o.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

// The share of the local contrast's maximum an edge needs to be filtered (0.125: high quality).
const EDGE_THRESHOLD: f32 = 0.125;
// Below this contrast nothing is filtered, so dark scenes are left alone (0.0625: high quality).
const EDGE_THRESHOLD_MIN: f32 = 0.0625;
// How much single-pixel detail is softened (0.75: the default).
const SUBPIX: f32 = 0.75;
// The search along an edge: the first step, then each next one, in pixels (preset 15).
const SEARCH_STEPS: u32 = 8u;

fn luma(c: vec3<f32>) -> f32 {
    return sqrt(dot(c, vec3<f32>(0.299, 0.587, 0.114)));
}

fn rgb_at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(ldr, samp, uv, 0.0).rgb;
}

fn luma_at(uv: vec2<f32>) -> f32 {
    return luma(rgb_at(uv));
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    var steps = array<f32, 8>(1.0, 1.5, 2.0, 2.0, 2.0, 2.0, 4.0, 12.0);
    let rcp = 1.0 / vec2<f32>(textureDimensions(ldr));
    var pos = i.clip.xy * rcp;
    let rgb_m = rgb_at(pos);
    let luma_m = luma(rgb_m);
    var luma_s = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(0, 1)).rgb);
    let luma_e = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(1, 0)).rgb);
    var luma_n = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(0, -1)).rgb);
    let luma_w = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(-1, 0)).rgb);

    // Too little contrast to be an edge: the pixel as it is.
    let range_max = max(max(luma_n, luma_w), max(luma_e, max(luma_s, luma_m)));
    let range_min = min(min(luma_n, luma_w), min(luma_e, min(luma_s, luma_m)));
    let range = range_max - range_min;
    if (range < max(EDGE_THRESHOLD_MIN, range_max * EDGE_THRESHOLD)) {
        return vec4<f32>(rgb_m, 1.0);
    }

    let luma_nw = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(-1, -1)).rgb);
    let luma_se = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(1, 1)).rgb);
    let luma_ne = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(1, -1)).rgb);
    let luma_sw = luma(textureSampleLevel(ldr, samp, pos, 0.0, vec2<i32>(-1, 1)).rgb);

    // Whether the edge runs across (horizontal) or down, from the 3x3 second differences.
    let luma_ns = luma_n + luma_s;
    let luma_we = luma_w + luma_e;
    let luma_nese = luma_ne + luma_se;
    let luma_nwne = luma_nw + luma_ne;
    let luma_nwsw = luma_nw + luma_sw;
    let luma_swse = luma_sw + luma_se;
    let edge_horz = abs(-2.0 * luma_w + luma_nwsw)
        + abs(-2.0 * luma_m + luma_ns) * 2.0
        + abs(-2.0 * luma_e + luma_nese);
    let edge_vert = abs(-2.0 * luma_s + luma_swse)
        + abs(-2.0 * luma_m + luma_we) * 2.0
        + abs(-2.0 * luma_n + luma_nwne);
    let horz_span = edge_horz >= edge_vert;

    // Sub-pixel aliasing: how far the pixel stands from its neighbours' average.
    let subpix_a = luma_ns * 2.0 + luma_we * 2.0 + luma_nwsw + luma_nese;
    let subpix_b = subpix_a * (1.0 / 12.0) - luma_m;
    let subpix_c = clamp(abs(subpix_b) / range, 0.0, 1.0);
    let subpix_f = (-2.0 * subpix_c + 3.0) * subpix_c * subpix_c;

    // Which side of the pixel the edge lies on: the neighbour across it with the steeper step.
    if (!horz_span) {
        luma_n = luma_w;
        luma_s = luma_e;
    }
    var length_sign = select(rcp.x, rcp.y, horz_span);
    let gradient_n = luma_n - luma_m;
    let gradient_s = luma_s - luma_m;
    let pair_n = abs(gradient_n) >= abs(gradient_s);
    let gradient = max(abs(gradient_n), abs(gradient_s));
    if (pair_n) {
        length_sign = -length_sign;
    }
    let luma_nn = select(luma_s + luma_m, luma_n + luma_m, pair_n);

    // Walk both ways along the edge, half a pixel across it, until its contrast ends.
    var pos_b = pos;
    if (horz_span) {
        pos_b.y += length_sign * 0.5;
    } else {
        pos_b.x += length_sign * 0.5;
    }
    let off = select(vec2<f32>(0.0, rcp.y), vec2<f32>(rcp.x, 0.0), horz_span);
    var pos_n = pos_b - off * steps[0];
    var pos_p = pos_b + off * steps[0];
    let gradient_scaled = gradient * 0.25;
    let luma_mm = luma_m - luma_nn * 0.5;
    var luma_end_n = 0.0;
    var luma_end_p = 0.0;
    var done_n = false;
    var done_p = false;
    for (var k = 1u; k < SEARCH_STEPS; k++) {
        if (!done_n) {
            luma_end_n = luma_at(pos_n) - luma_nn * 0.5;
        }
        if (!done_p) {
            luma_end_p = luma_at(pos_p) - luma_nn * 0.5;
        }
        done_n = abs(luma_end_n) >= gradient_scaled;
        done_p = abs(luma_end_p) >= gradient_scaled;
        if (done_n && done_p) {
            break;
        }
        if (!done_n) {
            pos_n -= off * steps[k];
        }
        if (!done_p) {
            pos_p += off * steps[k];
        }
    }

    // Shift the pixel's sample across the edge by how near it stands to the edge's nearer end.
    let dst_n = select(pos.y - pos_n.y, pos.x - pos_n.x, horz_span);
    let dst_p = select(pos_p.y - pos.y, pos_p.x - pos.x, horz_span);
    let luma_m_below = luma_mm < 0.0;
    let good_span_n = (luma_end_n < 0.0) != luma_m_below;
    let good_span_p = (luma_end_p < 0.0) != luma_m_below;
    let good_span = select(good_span_p, good_span_n, dst_n < dst_p);
    let pixel_offset = -min(dst_n, dst_p) / (dst_n + dst_p) + 0.5;
    let offset = max(select(0.0, pixel_offset, good_span), subpix_f * subpix_f * SUBPIX);
    if (horz_span) {
        pos.y += offset * length_sign;
    } else {
        pos.x += offset * length_sign;
    }
    return vec4<f32>(rgb_at(pos), 1.0);
}
