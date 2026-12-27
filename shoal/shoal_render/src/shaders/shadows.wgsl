// Soft sun shadows (ADR 0037): PCSS over blended cascades, Vogel discs turned by blue noise.

#import common
#import shadow_map
#import lights

// Times the sun's angular radius (1 the true sun).
const SUN_SOFTNESS: f32 = 1.5;
// Metres toward the sun a blocker is searched for: the softest penumbra reached.
const SUN_BLOCKER_REACH: f32 = 12.0;
const SUN_MIN_TEXELS: f32 = 1.0;
const SUN_MAX_TEXELS: f32 = 14.0;
const SUN_BLOCKER_TAPS: u32 = 12u;
const SUN_FILTER_TAPS: u32 = 16u;
// Texels off the face along its normal at a grazing sun; less facing it.
const SUN_NORMAL_OFFSET: f32 = 1.5;
// Depth biases in texels; the slope is its tangent to the sun.
const SUN_CONSTANT_BIAS: f32 = 0.5;
const SUN_SLOPE_BIAS: f32 = 1.0;
const SUN_FILTER_BIAS: f32 = 0.25;
const SUN_MOST_SLOPE: f32 = 4.0;
// Metres off for the slope at most: more, in a far cascade, lit what stands under a thin deck.
const SUN_MOST_LEAN: f32 = 0.02;
// Texels down its own wall a face inside her looks from: right under a deck the biases saw past it.
const SUN_UNDER_DECK: f32 = 2.0;
// The casters' own depth bias at most, a share of a cascade's depth, as `pipelines.rs` has it.
const SUN_CASTER_MOST: f32 = 1.1e-4;
// Metres the biases see past her side from a floor within: made up for, but no more than this.
const SUN_MOST_INWARD: f32 = 0.12;
// Set for a face inside her, where decks are what keeps the sun out.
var<private> under_decks: bool = false;
// Share of a cascade's range, at its far end, blended into the next.
const CASCADE_BLEND: f32 = 0.12;

// Metres, from the ortho matrix: x spans 2 / |row 0|, depth 1 / |row 2|.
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

// `geo` on the lit side, `turn` in radians, `least` metres of penumbra; 1 outside the cascade.
fn sun_through(world: vec3<f32>, geo: vec3<f32>, c: i32, turn: f32, least: f32) -> f32 {
    let l = normalize(g.sun_dir.xyz);
    let texel = cascade_texel(c);
    let depth_m = cascade_depth(c);
    let cos_t = clamp(dot(geo, l), 0.05, 1.0);
    let sin_t = sqrt(1.0 - cos_t * cos_t);
    let slope = min(sin_t / cos_t, SUN_MOST_SLOPE);
    var p = world + geo * (texel * SUN_NORMAL_OFFSET * sin_t);
    let lean = min(SUN_SLOPE_BIAS * slope * texel, SUN_MOST_LEAN);
    if (under_decks) {
        p += (geo * geo.y - vec3<f32>(0.0, 1.0, 0.0)) * (texel * SUN_UNDER_DECK);
        let seen_past = (SUN_CONSTANT_BIAS + SUN_MIN_TEXELS) * texel + lean + SUN_CASTER_MOST * depth_m;
        let inward = select(0.0, seen_past, seen_past < SUN_MOST_INWARD);
        p -= (l - geo * dot(geo, l)) * (max(geo.y, 0.0) * inward);
    }
    let lp = g.cascade_vp[c] * vec4<f32>(p, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0) { return 1.0; }
    let ts = g.shadow_params.x;
    let size = vec2<i32>(textureDimensions(shadow_map));
    let z = ndc.z - (SUN_CONSTANT_BIAS * texel + lean) / depth_m;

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
    let height = max(z - blocker / found, 0.0) * depth_m;
    let radius = clamp(max(height * tan_sun, least) / texel, SUN_MIN_TEXELS, SUN_MAX_TEXELS);
    // A wide filter on a slope reaches its own face: held off by the slope across the filter.
    let zf = z - SUN_FILTER_BIAS * slope * (radius - SUN_MIN_TEXELS) * texel / depth_m;
    var lit = 0.0;
    for (var k = 0u; k < SUN_FILTER_TAPS; k = k + 1u) {
        let q = uv + vogel(k, SUN_FILTER_TAPS, turn) * radius * ts;
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, q, c, zf);
    }
    return lit / f32(SUN_FILTER_TAPS);
}

fn sun_shadow_at(world: vec3<f32>, geo: vec3<f32>, view_z: f32, frag: vec2<f32>) -> f32 {
    return sun_shadow_soft(world, geo, view_z, frag, 0.0);
}

// `frag`: the pixel the noise is taken at.
fn sun_shadow_soft(world: vec3<f32>, geo: vec3<f32>, view_z: f32, frag: vec2<f32>, least: f32) -> f32 {
    var c = 3;
    for (var k = 0; k < 4; k = k + 1) {
        if (view_z < g.cascade_splits[k]) { c = k; break; }
    }
    if (view_z > g.cascade_splits[3]) { return 1.0; }
    let turn = shadow_turn(frag);
    var lit = sun_through(world, geo, c, turn, least);
    // The last cascade fades into no shadow.
    let near = select(0.0, g.cascade_splits[max(c - 1, 0)], c > 0);
    let far = g.cascade_splits[c];
    let band = (far - near) * CASCADE_BLEND;
    let into = clamp((view_z - (far - band)) / max(band, 1e-4), 0.0, 1.0);
    if (into > 0.0) {
        let next = select(sun_through(world, geo, min(c + 1, 3), turn, least), 1.0, c == 3);
        lit = mix(lit, next, into);
    }
    return lit;
}

fn shadow_factor(world: vec3<f32>, geo: vec3<f32>, view_z: f32) -> f32 {
    let c = g.view_proj * vec4<f32>(world, 1.0);
    let frag = (c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5) * g.screen.xy;
    return sun_shadow_at(world, geo, view_z, frag);
}
