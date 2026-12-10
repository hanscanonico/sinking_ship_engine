// The sky behind everything: a fullscreen triangle at the far plane (reverse-Z: depth 0).

#import common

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
    if (dir.y > -0.01) {
        col += sun_disk(dir) + moon_disk(dir) + night_stars(dir, cloud_pixel());
    }
    // The clouds in front of the sky, its sun, moon and stars: as the air step walked them for
    // the screen; a room probe's faces, which that view is not of, see the flat layer.
    let uv = i.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    var clouds: vec4<f32>;
    if (capturing()) {
        clouds = cloud_layer(dir, cloud_pixel());
    } else {
        clouds = cloud_seen(uv);
    }
    col = col * clouds.a + clouds.rgb;
    // The fog over the sea in front of them all (ADR 0035).
    col = sky_fogged(col, uv);
    return hdr_out(col);
}
