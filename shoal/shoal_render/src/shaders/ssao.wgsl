// Screen-space ambient occlusion at half resolution (Alchemy-style estimator), then a
// depth-aware blur. Reads the depth prepass; writes an occlusion factor the PBR pass
// multiplies into its ambient light.

struct SsaoParams {
    a: vec4<f32>,   // x = pixels per metre at view depth 1 (full res), y = radius (m), z = intensity, w = bias
    b: vec4<f32>,   // xy = half-res size, zw = full-res size
};
@group(0) @binding(1) var depth_tex: texture_depth_2d;
@group(0) @binding(2) var<uniform> p: SsaoParams;
@group(0) @binding(3) var ao_in: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn clamp_px(px: vec2<i32>) -> vec2<i32> {
    return clamp(px, vec2<i32>(0), vec2<i32>(p.b.zw) - 1);
}

// World position and raw depth (0 = sky) of a full-res pixel.
fn world_at(px_in: vec2<i32>) -> vec4<f32> {
    let px = clamp_px(px_in);
    let d = textureLoad(depth_tex, px, 0);
    let uv = (vec2<f32>(px) + 0.5) / p.b.zw;
    let w = g.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(d, 1e-7), 1.0);
    return vec4<f32>(w.xyz / w.w, d);
}

fn view_depth(wp: vec3<f32>) -> f32 {
    return -(g.view * vec4<f32>(wp, 1.0)).z;
}

@fragment
fn fs_ao(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let full = vec2<i32>(fc.xy) * 2;
    let c = world_at(full);
    if (c.w <= 0.0) { return vec4<f32>(1.0); }
    let pos = c.xyz;
    // Normal from the flatter of the two neighbours on each axis (keeps edges clean).
    let r = world_at(full + vec2<i32>(2, 0)).xyz - pos;
    let l = pos - world_at(full - vec2<i32>(2, 0)).xyz;
    let u = world_at(full + vec2<i32>(0, 2)).xyz - pos;
    let d = pos - world_at(full - vec2<i32>(0, 2)).xyz;
    let dx = select(l, r, dot(r, r) < dot(l, l));
    let dy = select(d, u, dot(u, u) < dot(d, d));
    var n = normalize(cross(dx, dy));
    let to_cam = g.camera_pos.xyz - pos;
    if (dot(n, to_cam) < 0.0) { n = -n; }

    let z = max(view_depth(pos), 1e-3);
    let radius = p.a.y;
    let radius_px = min(radius * p.a.x / z, 0.12 * p.b.w);
    if (radius_px < 2.0) { return vec4<f32>(1.0); }
    // Interleaved gradient noise rotates the spiral per pixel; the blur removes the pattern.
    let ign = fract(52.9829189 * fract(dot(fc.xy, vec2<f32>(0.06711056, 0.00583715))));
    let rot = ign * 6.2831853;
    let count = 16;
    var sum = 0.0;
    for (var i = 0; i < count; i = i + 1) {
        let t = (f32(i) + 0.5) / f32(count);
        let ang = f32(i) * 2.3999632 + rot;
        let o = vec2<f32>(cos(ang), sin(ang)) * sqrt(t) * radius_px;
        let s = world_at(full + vec2<i32>(o));
        if (s.w <= 0.0) { continue; }
        let v = s.xyz - pos;
        let vv = dot(v, v);
        let range = 1.0 - clamp(vv / (radius * radius * 4.0), 0.0, 1.0);
        sum += max(0.0, dot(v, n) - p.a.w * z) / (vv + 0.01 * radius * radius) * range;
    }
    let ao = max(0.0, 1.0 - 2.0 * p.a.z * radius * sum / f32(count));
    return vec4<f32>(ao, 0.0, 0.0, 1.0);
}

// Separable depth-aware blur, 9 taps a pass at half resolution, Gaussian in screen space and
// cut off across depth discontinuities.
fn blur(fc: vec4<f32>, dir: vec2<i32>) -> vec4<f32> {
    let px = vec2<i32>(fc.xy);
    let zc = textureLoad(depth_tex, clamp_px(px * 2), 0);
    if (zc <= 0.0) { return vec4<f32>(1.0); }
    var sum = 0.0;
    var wsum = 0.0;
    let half = vec2<i32>(p.b.xy) - 1;
    for (var k = -4; k <= 4; k = k + 1) {
        let q = clamp(px + dir * k, vec2<i32>(0), half);
        let zq = textureLoad(depth_tex, clamp_px(q * 2), 0);
        // Reverse-Z depth is ~1/z: the relative difference is the same in either.
        let wd = max(0.0, 1.0 - abs(zq - zc) / (0.03 * zc));
        let wg = exp(-f32(k * k) / 8.0);
        let w = wd * wg + 1e-5;
        sum += textureLoad(ao_in, q, 0).r * w;
        wsum += w;
    }
    return vec4<f32>(sum / wsum, 0.0, 0.0, 1.0);
}

@fragment
fn fs_blur_h(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return blur(fc, vec2<i32>(1, 0));
}

@fragment
fn fs_blur_v(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    return blur(fc, vec2<i32>(0, 1));
}
