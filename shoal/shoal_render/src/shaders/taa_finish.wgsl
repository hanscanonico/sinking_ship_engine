// The finishing pass (taa.rs, ADR 0037): sharpening, and the motion blur and depth of field
// when asked for.

#import taa_common

@group(0) @binding(0) var resolved_tex: texture_2d<f32>;
@group(0) @binding(1) var f_depth_tex: texture_depth_2d;
@group(0) @binding(2) var f_scene_depth_tex: texture_depth_2d;
@group(0) @binding(3) var f_velocity_tex: texture_2d<f32>;
@group(0) @binding(4) var f_lin: sampler;
@group(0) @binding(5) var<uniform> ft: Taa;

fn resolved_at(px: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(ft.screen.xy);
    return textureLoad(resolved_tex, clamp(px, vec2<i32>(0), size - 1), 0).rgb;
}

// A pixel's motion as the resolve has it, for the motion blur.
fn finish_motion(px: vec2<i32>) -> vec2<f32> {
    let v = textureLoad(f_velocity_tex, px, 0).xy;
    let d = textureLoad(f_depth_tex, px, 0);
    let s = textureLoad(f_scene_depth_tex, px, 0);
    let sea = ft.flags.x > 0.5 && d > s * 1.00001 + 1e-9;
    if (v.x < NO_VELOCITY * 0.5 && !sea) { return v; }
    let uv = (vec2<f32>(px) + 0.5) * ft.screen.zw;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = ft.inv_view_proj * vec4<f32>(ndc, d, 1.0);
    let now = ft.view_proj * h;
    let was = ft.prev_view_proj * h;
    return (was.xy / was.w - now.xy / now.w) * vec2<f32>(0.5, -0.5);
}

// Metres from the eye of a reverse-Z infinite depth.
fn eye_distance(d: f32) -> f32 {
    return ft.flags.w / max(d, 1e-7);
}

// How many pixels across a point at depth `d` is blurred out of focus.
fn blur_px(d: f32) -> f32 {
    let z = eye_distance(d);
    let focus = ft.finish.z;
    return min(abs(z - focus) / max(z, 1e-3) * ft.finish.w * 2.0, ft.finish.w);
}

@fragment
fn finish(i: FullOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let c = compress(resolved_at(px));

    // Contrast-adaptive sharpening (Lottes, AMD FidelityFX CAS) on the cross round the pixel:
    // a negative lobe, weaker where the neighbourhood already spans much of the range.
    let a = compress(resolved_at(px + vec2<i32>(0, -1)));
    let b = compress(resolved_at(px + vec2<i32>(-1, 0)));
    let d = compress(resolved_at(px + vec2<i32>(1, 0)));
    let e = compress(resolved_at(px + vec2<i32>(0, 1)));
    let lo = min(min(min(a, b), min(d, e)), c);
    let hi = max(max(max(a, b), max(d, e)), c);
    let amp = sqrt(clamp(min(lo, 1.0 - hi) / max(hi, vec3<f32>(1e-5)), vec3<f32>(0.0), vec3<f32>(1.0)));
    let w = amp * (-1.0 / mix(8.0, 5.0, ft.finish.x));
    let sharp = clamp((c + (a + b + d + e) * w) / (1.0 + 4.0 * w), vec3<f32>(0.0), vec3<f32>(0.999));
    var col = expand(select(c, sharp, ft.finish.x > 0.0));
    let size = vec2<i32>(ft.screen.xy);

    // Depth of field: a disc of the picture as wide as the pixel is out of focus, each tap
    // counted as far as it is blurred over this pixel (so a sharp near edge keeps its line).
    if (ft.finish.z > 0.0) {
        let depth = textureLoad(f_depth_tex, px, 0);
        let r = blur_px(depth);
        if (r > 0.5) {
            var sum = col;
            var weight = 1.0;
            for (var k = 0; k < 16; k = k + 1) {
                let tk = (f32(k) + 0.5) / 16.0;
                let ang = f32(k) * 2.3999632;
                let o = vec2<f32>(cos(ang), sin(ang)) * sqrt(tk) * r;
                let q = clamp(px + vec2<i32>(round(o)), vec2<i32>(0), size - 1);
                let rq = blur_px(textureLoad(f_depth_tex, q, 0));
                let wq = clamp(rq - length(o) + 1.0, 0.0, 1.0);
                sum += resolved_at(q) * wq;
                weight += wq;
            }
            col = sum / weight;
        }
    }

    // Motion blur: the picture along the pixel's motion over the shutter, centred on it.
    if (ft.finish.y > 0.0) {
        let v = finish_motion(px) * ft.screen.xy * ft.finish.y;
        let len = length(v);
        if (len > 0.5) {
            let uv = (vec2<f32>(px) + 0.5) * ft.screen.zw;
            var sum = col;
            for (var k = 0; k < 8; k = k + 1) {
                let s = (f32(k) + 0.5) / 8.0 - 0.5;
                sum += textureSampleLevel(resolved_tex, f_lin, uv + v * s * ft.screen.zw, 0.0).rgb;
            }
            col = sum / 9.0;
        }
    }
    return vec4<f32>(col, 1.0);
}
