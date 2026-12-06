// The sky behind everything: a fullscreen triangle at the far plane (reverse-Z: depth 0).

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> SkyOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: SkyOut;
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

@fragment
fn fs(i: SkyOut) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4<f32>(i.ndc, 1e-6, 1.0);
    let dir = normalize(far.xyz / far.w - g.camera_pos.xyz);
    var col = sky_radiance(dir);
    if (dir.y > -0.01) { col += sun_disk(dir); }
    // The clouds in front of the sky and its sun.
    let clouds = cloud_layer(dir, cloud_pixel());
    col = col * clouds.a + clouds.rgb;
    return hdr_out(col);
}
