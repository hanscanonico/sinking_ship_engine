// The fog over the eye's frustum (ADR 0035): the height fog lit by the sun past the cascades and
// clouds, the sky, the open air's lamps and a lit ship's glow (ADR 0042), put into froxels
// (`inject`), then summed from the eye (`integrate`). Pre-exposed: nits overflow a half float.

#import common
#import lights

#import shadow_map
@group(1) @binding(0) var fog_scatter_out: texture_storage_3d<rgba16float, write>;
@group(1) @binding(1) var fog_scatter: texture_3d<f32>;
@group(1) @binding(2) var fog_out: texture_storage_3d<rgba16float, write>;

// How far a froxel's sample is moved across it, a share of its width. The scatter is fixed on
// the screen, not in time, so a still frame stays still; the tent in `integrate` smooths it.
const FOG_JITTER_XY: f32 = 0.5;
// The open air's lamps (LAYER_OPEN_AIR) light the fog; those inside her do not reach it.
const FOG_LAMP_LAYERS: u32 = 1u;

// The fog's extinction per metre at `p`.
fn fog_density(p: vec3<f32>) -> f32 {
    let above = max(p.y - g.fog.z, -20.0);
    return g.fog.x * exp(-g.fog.y * above);
}

// Interleaved gradient noise (Jimenez): an even scatter in [0, 1) over a grid.
fn fog_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// How much of the sun reaches `p`, `z` deep in view, past the sun's shadow cascades: one
// comparison tap (four texels filtered); all of it beyond them.
fn fog_sun_shadow(p: vec3<f32>, z: f32) -> f32 {
    if (z > g.cascade_splits[3]) { return 1.0; }
    var cascade = 3;
    for (var i = 0; i < 4; i = i + 1) {
        if (z < g.cascade_splits[i]) {
            cascade = i;
            break;
        }
    }
    let lp = g.cascade_vp[cascade] * vec4<f32>(p, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return 1.0; }
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, cascade, ndc.z);
}

// The lamps' light scattered toward the eye (along `to_eye`) at `p`, `z` deep in view under
// pixel `frag`: the open air's lamps of its light cluster, each by its windowed inverse square,
// its cone and its cube shadow, through the fog's phase.
fn fog_lamps(frag: vec2<f32>, z: f32, p: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    if (z > lgrid.depth.y) { return vec3<f32>(0.0); }
    let tx = min(u32(frag.x / lgrid.tile.x), lgrid.grid.x - 1u);
    let ty = min(u32(frag.y / lgrid.tile.y), lgrid.grid.y - 1u);
    var sl = 0u;
    if (z > lgrid.depth.x) {
        sl = min(u32(log(z / lgrid.depth.x) * lgrid.depth.z), lgrid.grid.z - 1u);
    }
    let cluster = (sl * lgrid.grid.y + ty) * lgrid.grid.x + tx;
    let base = cluster * (lgrid.grid.w + 1u);
    let count = cluster_items[base];
    var col = vec3<f32>(0.0);
    for (var k = 0u; k < count; k = k + 1u) {
        let li = local_lights[cluster_items[base + 1u + k]];
        if ((u32(li.params.w) & FOG_LAMP_LAYERS) == 0u) { continue; }
        let to_light = li.pos_range.xyz - p;
        let d2 = dot(to_light, to_light);
        let r = li.pos_range.w;
        if (d2 >= r * r) { continue; }
        let l = to_light * inverseSqrt(max(d2, 1e-8));
        let src = li.params.y;
        let w = clamp(1.0 - (d2 * d2) / (r * r * r * r), 0.0, 1.0);
        var atten = w * w / max(d2, src * src);
        if (li.color.w > 0.5) {
            atten *= smoothstep(li.dir.w, li.params.x, dot(-l, li.dir.xyz));
        }
        if (atten <= 0.0) { continue; }
        if (li.params.z >= 0.0) {
            // Its disc unturned: the froxel's sample is scattered already (ADR 0037).
            atten *= point_shadow_turned(u32(li.params.z), p - li.pos_range.xyz, 0.0);
        }
        col += li.color.rgb * (atten * cloud_hg(dot(-l, to_eye), air.fog_light.x));
    }
    return col;
}

// A froxel's fog: its extinction (a) and the light it scatters toward the eye per metre (rgb,
// pre-exposed), at one sample scattered within it.
@compute @workgroup_size(4, 4, 4)
fn inject(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(fog_scatter_out);
    if (any(id >= size)) { return; }
    let cell = vec3<f32>(id);
    let jitter = vec3<f32>(
        fog_noise(cell.xy + vec2<f32>(cell.z * 5.588238, 0.0)),
        fog_noise(cell.xy + vec2<f32>(17.0, 31.0 + cell.z * 5.588238)),
        fog_noise(cell.xy * 1.7 + vec2<f32>(cell.z * 3.1, 7.0)),
    );
    let uv = (cell.xy + 0.5 + (jitter.xy - 0.5) * FOG_JITTER_XY) / vec2<f32>(size.xy);
    let z = air_fog_slice_depth(cell.z + jitter.z);
    let ray = air_froxel_ray(uv);
    let p = g.camera_pos.xyz + ray.xyz * (z * ray.w);
    let density = fog_density(p);
    if (density < 1e-9) {
        textureStore(fog_scatter_out, id, vec4<f32>(0.0));
        return;
    }
    let to_eye = -ray.xyz;
    var light = vec3<f32>(0.0);
    // The sun, past her shadows and the clouds', dimmed by the fog toward it.
    let sun = normalize(g.sun_dir.xyz);
    if (max(g.sun_color.r, max(g.sun_color.g, g.sun_color.b)) > 0.0) {
        let tau = density / (max(g.fog.y, 1e-4) * max(sun.y, 0.02));
        let shade = fog_sun_shadow(p, z) * cloud_sun_shadow(p);
        let phase = cloud_hg(dot(sun, ray.xyz), air.fog_light.x);
        light += g.sun_color.rgb * (shade * exp(-tau) * phase * air.fog_light.z);
    }
    // The sky from every side: its mean radiance (the SH's first band).
    light += air_sh[0].rgb * (0.282095 / PI);
    light += fog_lamps(uv * g.screen.xy, z, p, to_eye) * air.fog_light.w;
    // The long glow of a lit ship (ADR 0042): its light along it, through the phase toward its
    // nearest point.
    if (glow_on()) {
        let toward = normalize(glow_nearest(p) - p + vec3<f32>(0.0, 1e-4, 0.0));
        let phase = cloud_hg(dot(toward, ray.xyz), air.fog_light.x);
        light += glow_fluence(p) * (phase * air.glow_to.w);
    }
    let scatter = density * air.fog_light.y;
    textureStore(fog_scatter_out, id, vec4<f32>(light * (scatter * pre_exposure()), density));
}

// A column of froxels added up from the eye: each slice its 3 x 3 neighbours' tent across, its
// light integrated exactly over its own extinction along the ray (not the view axis); texel s
// holds the light and the transmittance from the eye to its far side. The fog hides no more than
// its most opacity (`g.fog.w`).
@compute @workgroup_size(8, 8, 1)
fn integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(fog_out);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size.xy);
    let stretch = air_froxel_ray(uv).w;
    let least = 1.0 - g.fog.w;
    let hi = vec2<i32>(size.xy) - vec2<i32>(1);
    var light = vec3<f32>(0.0);
    var through = 1.0;
    var z0 = 0.0;
    for (var s = 0u; s < size.z; s = s + 1u) {
        var v = vec4<f32>(0.0);
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let w = f32((2 - abs(dx)) * (2 - abs(dy))) / 16.0;
                let at = clamp(vec2<i32>(id.xy) + vec2<i32>(dx, dy), vec2<i32>(0), hi);
                v += w * textureLoad(fog_scatter, vec3<i32>(at, i32(s)), 0);
            }
        }
        let z1 = air_fog_slice_depth(f32(s + 1u));
        let ext = max(v.a, 1e-9);
        let step_t = clamp(max(exp(-v.a * (z1 - z0) * stretch), least / max(through, 1e-6)), 0.0, 1.0);
        light += through * v.rgb * (1.0 - step_t) / ext;
        through *= step_t;
        textureStore(fog_out, vec3<u32>(id.xy, s), vec4<f32>(light, through));
        z0 = z1;
    }
}

// The fog without its volume (`Renderer::volumetrics` off, ADR 0063): each column summed in one
// pass from a sample at each slice's middle, lit by the unshadowed sun and the sky alone, into
// the volume `integrate` would have written, so what reads it is unchanged.
@compute @workgroup_size(8, 8, 1)
fn flat(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(fog_out);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let ray = air_froxel_ray((vec2<f32>(id.xy) + 0.5) / vec2<f32>(size.xy));
    let sun = normalize(g.sun_dir.xyz);
    let sun_on = max(g.sun_color.r, max(g.sun_color.g, g.sun_color.b)) > 0.0;
    let phase = cloud_hg(dot(sun, ray.xyz), air.fog_light.x);
    let sky = air_sh[0].rgb * (0.282095 / PI);
    let least = 1.0 - g.fog.w;
    var light = vec3<f32>(0.0);
    var through = 1.0;
    var z0 = 0.0;
    for (var s = 0u; s < size.z; s = s + 1u) {
        let z1 = air_fog_slice_depth(f32(s + 1u));
        let p = g.camera_pos.xyz + ray.xyz * (air_fog_slice_depth(f32(s) + 0.5) * ray.w);
        let density = fog_density(p);
        var lit = sky;
        if (sun_on) {
            let tau = density / (max(g.fog.y, 1e-4) * max(sun.y, 0.02));
            lit += g.sun_color.rgb * (exp(-tau) * phase * air.fog_light.z);
        }
        let scatter = lit * (density * air.fog_light.y * pre_exposure());
        let step_t = clamp(max(exp(-density * (z1 - z0) * ray.w), least / max(through, 1e-6)), 0.0, 1.0);
        light += through * scatter * (1.0 - step_t) / max(density, 1e-9);
        through *= step_t;
        textureStore(fog_out, vec3<u32>(id.xy, s), vec4<f32>(light, through));
        z0 = z1;
    }
}
