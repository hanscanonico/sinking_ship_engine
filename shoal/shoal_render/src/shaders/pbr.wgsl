// Forward PBR (metallic-roughness), cascaded sun shadows, SH ambient, sky reflections, height fog.

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var shadow_map: texture_depth_2d_array;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;
@group(0) @binding(4) var ssao_tex: texture_2d<f32>;
@group(0) @binding(5) var ssao_sampler: sampler;

struct Material {
    base_color: vec4<f32>,
    emissive: vec4<f32>,          // rgb, w = alpha cutoff (0 = opaque)
    params: vec4<f32>,            // metallic, roughness, normal scale, occlusion strength
    uv_xform: vec4<f32>,          // scale xy, offset zw
};
@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var t_base: texture_2d<f32>;
@group(1) @binding(2) var t_normal: texture_2d<f32>;
@group(1) @binding(3) var t_orm: texture_2d<f32>;
@group(1) @binding(4) var s_mat: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
};
struct VsOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) view_z: f32,
    @location(5) @interpolate(flat) layers: u32,
};

@vertex
fn vs(v: VsIn, @builtin(instance_index) ii: u32) -> VsOut {
    let inst = instances[ii];
    let world = inst.model * vec4<f32>(v.pos, 1.0);
    var o: VsOut;
    o.clip = g.view_proj * world;
    o.world = world.xyz;
    o.normal = normalize((inst.normal * vec4<f32>(v.normal, 0.0)).xyz);
    o.tangent = vec4<f32>(normalize((inst.model * vec4<f32>(v.tangent.xyz, 0.0)).xyz), v.tangent.w);
    o.uv = v.uv * mat.uv_xform.xy + mat.uv_xform.zw;
    o.view_z = -(g.view * world).z;
    o.layers = u32(inst.normal[3].y);
    return o;
}

fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}
fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = nl * sqrt(nv * nv * (1.0 - a2) + a2);
    let gl = nv * sqrt(nl * nl * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}
fn f_schlick(f0: vec3<f32>, vh: f32) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vh, 5.0);
}
// Karis' analytic approximation of the split-sum environment BRDF.
fn env_brdf(f0: vec3<f32>, rough: f32, nv: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = rough * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

fn shadow_factor(world: vec3<f32>, n: vec3<f32>, view_z: f32) -> f32 {
    var cascade = 3;
    for (var i = 0; i < 4; i = i + 1) {
        if (view_z < g.cascade_splits[i]) { cascade = i; break; }
    }
    if (view_z > g.cascade_splits[3]) { return 1.0; }
    let texel_world = g.shadow_params.y * f32(1 << u32(cascade));
    let p = world + n * texel_world;
    let lp = g.cascade_vp[cascade] * vec4<f32>(p, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return 1.0; }
    let ts = g.shadow_params.x;
    var sum = 0.0;
    // 4x4 PCF on the comparison sampler (each tap is a bilinear 2x2).
    for (var y = -1.5; y <= 1.5; y = y + 1.0) {
        for (var x = -1.5; x <= 1.5; x = x + 1.0) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2<f32>(x, y) * ts, cascade, ndc.z);
        }
    }
    return sum / 16.0;
}

// Depth prepass: only alpha-tested materials need the fragment stage.
@fragment
fn fs_depth(i: VsOut) {
    let a = textureSample(t_base, s_mat, i.uv).a * mat.base_color.a;
    if (mat.emissive.w > 0.0 && a < mat.emissive.w) { discard; }
}

@fragment
fn fs(i: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base_s = textureSample(t_base, s_mat, i.uv);
    let base = base_s * mat.base_color;
    if (mat.emissive.w > 0.0 && base.a < mat.emissive.w) { discard; }
    let orm = textureSample(t_orm, s_mat, i.uv);
    let ssao = textureSampleLevel(ssao_tex, ssao_sampler, i.clip.xy * g.screen.zw, 0.0).r;
    let ao = mix(1.0, orm.r, mat.params.w) * ssao;
    let rough = clamp(orm.g * mat.params.y, 0.045, 1.0);
    let metal = clamp(orm.b * mat.params.x, 0.0, 1.0);

    var n = normalize(i.normal);
    if (!front) { n = -n; }
    let t = normalize(i.tangent.xyz - n * dot(n, i.tangent.xyz));
    let b = cross(n, t) * i.tangent.w;
    // Z rebuilt from XY, so two-channel (BC5) normal maps work as well as RGB ones.
    let nxy = textureSample(t_normal, s_mat, i.uv).xy * 2.0 - 1.0;
    let tn = vec3<f32>(nxy * mat.params.z, sqrt(max(1.0 - dot(nxy, nxy), 0.0)));
    n = normalize(t * tn.x + b * tn.y + n * tn.z);

    let v = normalize(g.camera_pos.xyz - i.world);
    let l = normalize(g.sun_dir.xyz);
    let h = normalize(v + l);
    let nv = max(dot(n, v), 1e-4);
    let nl = max(dot(n, l), 0.0);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a = rough * rough;

    let albedo = base.rgb;
    let f0 = mix(vec3<f32>(0.04), albedo, metal);
    let diffuse_col = albedo * (1.0 - metal);

    var col = vec3<f32>(0.0);
    if (nl > 0.0) {
        let sh = shadow_factor(i.world, normalize(i.normal), i.view_z);
        let f = f_schlick(f0, vh);
        let spec = d_ggx(nh, a) * v_smith(nv, nl, a) * f;
        let kd = (vec3<f32>(1.0) - f) * diffuse_col / PI;
        col += (kd + spec) * g.sun_color.rgb * nl * sh;
    }
    col += local_light_radiance(i.clip.xy, i.view_z, i.world, n, normalize(i.normal), v, f0, diffuse_col, rough, i.layers);
    // Ambient: SH irradiance for diffuse, the sky along the reflection for specular,
    // blurred towards irradiance as roughness grows.
    let irr = sh_irradiance(n);
    let r = reflect(-v, n);
    let spec_env = mix(sky_radiance(r), irr / PI, smoothstep(0.1, 0.8, rough));
    // Horizon occlusion: reflections pointing into the surface see nothing.
    let horizon = clamp(1.0 + dot(r, normalize(i.normal)), 0.0, 1.0);
    // Inside a ship the sky barely reaches (Unity's Inside rendering layer).
    let sky = select(1.0, g.sky_params.w, (i.layers & 2u) != 0u);
    col += (diffuse_col * irr / PI + spec_env * env_brdf(f0, rough, nv) * horizon * horizon) * ao * sky;
    col += mat.emissive.rgb;

    col = apply_fog(col, i.world);
    return vec4<f32>(col * pre_exposure(), 1.0);
}
