// Soft sun shadows (ADR 0037), with pbr.wgsl and lights.wgsl: percentage-closer soft shadows
// over the cascades. A search of the shadow map round the point finds what stands between it
// and the sun and how far up; the sun's disc (its angular radius, `g.sun_dir.w`, times
// SUN_SOFTNESS) widens the filter by that height, so a shadow is sharp where its caster meets
// the ground and soft further off. Both the search and the filter are Vogel discs turned per
// pixel by blue noise (lights.wgsl's `shadow_turn`), which TAA averages over frames. The point
// looked up is moved off its face along the face's normal, and its depth toward the sun, by a
// share of a texel that grows with the slope; the last part of each cascade is blended into the
// next.

#import common
#import shadow_map
#import lights

// The sun's disc as wide as this many times its angular radius (1 the true sun).
const SUN_SOFTNESS: f32 = 1.5;
// How far up toward the sun a blocker is searched for, metres: the softest penumbra reached.
const SUN_BLOCKER_REACH: f32 = 12.0;
// The filter's radius in texels: at least (the edge's own smoothing), at most (its cost).
const SUN_MIN_TEXELS: f32 = 1.0;
const SUN_MAX_TEXELS: f32 = 14.0;
const SUN_BLOCKER_TAPS: u32 = 12u;
const SUN_FILTER_TAPS: u32 = 16u;
// The look-up moved off the face along its normal, in texels, at a grazing sun; less facing it.
const SUN_NORMAL_OFFSET: f32 = 1.5;
// The depth moved toward the sun, in texels: a constant part, and a part times the slope (its
// tangent to the sun, at most SUN_MOST_SLOPE), widened with the filter's radius.
const SUN_CONSTANT_BIAS: f32 = 0.5;
const SUN_SLOPE_BIAS: f32 = 1.0;
const SUN_FILTER_BIAS: f32 = 0.25;
const SUN_MOST_SLOPE: f32 = 4.0;
// The share of a cascade's depth range, at its far end, blended into the next.
const CASCADE_BLEND: f32 = 0.12;

// A cascade's texel across, in metres, and its depth range in metres (from its orthographic
// matrix: x spans 2 / |row 0| and depth 1 / |row 2|).
fn cascade_texel(c: i32) -> f32 {
    let m = g.cascade_vp[c];
    let row0 = vec3<f32>(m[0].x, m[1].x, m[2].x);
    return 2.0 / max(length(row0), 1e-9) * g.shadow_params.x;
}
fn cascade_depth(c: i32) -> f32 {
    let m = g.cascade_vp[c];
    let row2 = vec3<f32>(m[0].z, m[1].z, m[2].z);
    return 1.0 / max(length(row2), 1e-9);
}

// How much sun reaches `world` (its face's normal `geo`, on the lit side) through cascade `c`,
// with the discs turned by `turn` radians. 1 outside the cascade.
fn sun_through(world: vec3<f32>, geo: vec3<f32>, c: i32, turn: f32) -> f32 {
    let l = normalize(g.sun_dir.xyz);
    let texel = cascade_texel(c);
    let depth_m = cascade_depth(c);
    let cos_t = clamp(dot(geo, l), 0.05, 1.0);
    let sin_t = sqrt(1.0 - cos_t * cos_t);
    let slope = min(sin_t / cos_t, SUN_MOST_SLOPE);
    let p = world + geo * (texel * SUN_NORMAL_OFFSET * sin_t);
    let lp = g.cascade_vp[c] * vec4<f32>(p, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return 1.0; }
    let ts = g.shadow_params.x;
    let size = vec2<i32>(textureDimensions(shadow_map));
    let base_bias = (SUN_CONSTANT_BIAS + SUN_SLOPE_BIAS * slope) * texel / depth_m;
    let z = ndc.z - base_bias;

    // The blockers: what in the search disc stands nearer the sun than the point.
    let tan_sun = tan(g.sun_dir.w * SUN_SOFTNESS);
    let search = clamp(SUN_BLOCKER_REACH * tan_sun / texel, SUN_MIN_TEXELS, SUN_MAX_TEXELS);
    var found = 0.0;
    var blocker = 0.0;
    for (var k = 0u; k < SUN_BLOCKER_TAPS; k = k + 1u) {
        let q = uv + vogel(k, SUN_BLOCKER_TAPS, turn) * search * ts;
        let px = clamp(vec2<i32>(q * vec2<f32>(size)), vec2<i32>(0), size - 1);
        let d = textureLoad(shadow_map, px, c, 0);
        if (d < z) {
            blocker += d;
            found += 1.0;
        }
    }
    if (found < 0.5) { return 1.0; }
    // The penumbra: the sun's disc seen across the height between blocker and point.
    let height = max(z - blocker / found, 0.0) * depth_m;
    let radius = clamp(height * tan_sun / texel, SUN_MIN_TEXELS, SUN_MAX_TEXELS);
    // A wide filter on a slope reaches its own face: held off by the slope across the filter.
    let zf = z - SUN_FILTER_BIAS * slope * radius * texel / depth_m;
    var lit = 0.0;
    for (var k = 0u; k < SUN_FILTER_TAPS; k = k + 1u) {
        let q = uv + vogel(k, SUN_FILTER_TAPS, turn) * radius * ts;
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, q, c, zf);
    }
    return lit / f32(SUN_FILTER_TAPS);
}

// How much of the sun reaches `world` past her shadows: `geo` its face's normal on the lit side,
// `view_z` its distance along the view, `frag` its pixel (the noise's place).
fn sun_shadow_at(world: vec3<f32>, geo: vec3<f32>, view_z: f32, frag: vec2<f32>) -> f32 {
    var c = 3;
    for (var k = 0; k < 4; k = k + 1) {
        if (view_z < g.cascade_splits[k]) { c = k; break; }
    }
    if (view_z > g.cascade_splits[3]) { return 1.0; }
    let turn = shadow_turn(frag);
    var lit = sun_through(world, geo, c, turn);
    // The far end of a cascade fades into the next, and the last into no shadow.
    let near = select(0.0, g.cascade_splits[max(c - 1, 0)], c > 0);
    let far = g.cascade_splits[c];
    let band = (far - near) * CASCADE_BLEND;
    let into = clamp((view_z - (far - band)) / max(band, 1e-4), 0.0, 1.0);
    if (into > 0.0) {
        let next = select(sun_through(world, geo, min(c + 1, 3), turn), 1.0, c == 3);
        lit = mix(lit, next, into);
    }
    return lit;
}

// The sun past her shadows at `world`, its noise taken at the pixel it projects to.
fn shadow_factor(world: vec3<f32>, geo: vec3<f32>, view_z: f32) -> f32 {
    let c = g.view_proj * vec4<f32>(world, 1.0);
    let frag = (c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5) * g.screen.xy;
    return sun_shadow_at(world, geo, view_z, frag);
}
