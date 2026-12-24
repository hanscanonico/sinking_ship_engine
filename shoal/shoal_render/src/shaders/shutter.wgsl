// A film's shutter (ADR 0430): what moves is smeared along its way, past its own edge too.

#import taa_common

@group(0) @binding(0) var<uniform> ft: Taa;
@group(0) @binding(1) var first: texture_2d<f32>;
@group(0) @binding(2) var second: texture_2d<f32>;
@group(0) @binding(3) var third: texture_2d<f32>;
@group(0) @binding(4) var depth: texture_depth_2d;
@group(0) @binding(5) var scene_depth: texture_depth_2d;
@group(0) @binding(6) var front_depth: texture_depth_2d;
@group(0) @binding(7) var smooth_samp: sampler;

const TAPS: i32 = 18;
const TILES_ROUND: i32 = 2;
// How far past a thing another may lie and be level with it: a share of its distance, and metres.
const LEVEL: vec2<f32> = vec2<f32>(0.015, 0.01);
// Under so many px a streak is none.
const LEAST: f32 = 0.75;
// The weight of the pixel itself, where it does not move, is TAPS over this (Guertin 2014).
const OWN: f32 = 20.0;

// Where it was minus where it is, UV: told by what drew it, else by the camera's own way.
fn way_of(px: vec2<i32>, d: f32, runs: bool) -> vec2<f32> {
    let v = textureLoad(first, px, 0).xy;
    let sea = ft.flags.x > 0.5 && !runs && d > textureLoad(scene_depth, px, 0) * 1.00001 + 1e-9;
    if (v.x < NO_VELOCITY * 0.5 && !sea) { return v; }
    let uv = (vec2<f32>(px) + 0.5) * ft.screen.zw;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = ft.inv_view_proj * vec4<f32>(ndc, d, 1.0);
    let now = ft.view_proj * h;
    let was = ft.prev_view_proj * h;
    return (was.xy / was.w - now.xy / now.w) * vec2<f32>(0.5, -0.5);
}

// Each pixel's streak, px, no longer than readable, and its metres from the eye.
@fragment
fn moved(i: FullOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let d = textureLoad(depth, px, 0);
    // Simulated water tells its own way, and has a depth of its own.
    let runs = textureLoad(second, px, 0).g > 0.5;
    let way = way_of(px, d, runs) * ft.screen.xy * ft.finish.y;
    let streak = way * min(1.0, ft.finish.w / max(length(way), 1e-3));
    let nearest = select(d, textureLoad(front_depth, px, 0), runs);
    return vec4<f32>(streak, min(ft.flags.w / max(nearest, 1e-7), 6e4), 1.0);
}

@fragment
fn fastest(i: FullOut) -> @location(0) vec4<f32> {
    let tile = i32(ft.finish.z);
    let most = vec2<i32>(ft.screen.xy) - 1;
    let at = vec2<i32>(i.clip.xy) * tile;
    var best = vec3<f32>(0.0);
    for (var y = 0; y < tile; y = y + 1) {
        for (var x = 0; x < tile; x = x + 1) {
            let v = textureLoad(first, min(at + vec2<i32>(x, y), most), 0).xy;
            let long = dot(v, v);
            if (long > best.z) { best = vec3<f32>(v, long); }
        }
    }
    return vec4<f32>(best.xy, 0.0, 1.0);
}

// The fastest of the tiles round a tile whose streaks reach it.
@fragment
fn reaching(i: FullOut) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(first)) - 1;
    let at = vec2<i32>(i.clip.xy);
    var best = vec3<f32>(0.0);
    for (var y = -TILES_ROUND; y <= TILES_ROUND; y = y + 1) {
        for (var x = -TILES_ROUND; x <= TILES_ROUND; x = x + 1) {
            let v = textureLoad(first, clamp(at + vec2<i32>(x, y), vec2<i32>(0), most), 0).xy;
            let long = length(v);
            let off = f32(max(max(abs(x), abs(y)) - 1, 0)) * ft.finish.z;
            if (long * 0.5 > off && long > best.z) { best = vec3<f32>(v, long); }
        }
    }
    return vec4<f32>(best.xy, 0.0, 1.0);
}

// 1 where what is `a` metres off lies before what is `b` off, or level with it.
fn before(a: f32, b: f32) -> f32 {
    return clamp(1.0 - (a - b) / (LEVEL.x * min(a, b) + LEVEL.y), 0.0, 1.0);
}

// Half a streak's cover `off` px from its middle: thinning out, and whole to its end.
fn thins(off: f32, half_long: f32) -> f32 {
    return clamp(1.0 - off / max(half_long, 1e-3), 0.0, 1.0);
}
fn whole(off: f32, half_long: f32) -> f32 {
    let long = max(half_long, 1e-3);
    return 1.0 - smoothstep(0.95 * long, 1.05 * long, off);
}

// Interleaved gradient noise (Jimenez 2014), the same each frame.
fn noise(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn smeared(i: FullOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let own = textureLoad(first, px, 0).rgb;
    let tiles = vec2<i32>(textureDimensions(third)) - 1;
    // Looked up a little aside, by noise, so the tiles have no borders.
    let aside = (vec2<f32>(noise(i.clip.xy + 7.0), noise(i.clip.yx + 31.0)) - 0.5) * 0.5;
    let tile = clamp(vec2<i32>(i.clip.xy / ft.finish.z + aside), vec2<i32>(0), tiles);
    let streak = textureLoad(third, tile, 0).xy;
    if (length(streak) < LEAST) { return vec4<f32>(own, 1.0); }
    let me = textureLoad(second, px, 0).xyz;
    let my_half = 0.5 * length(me.xy);
    // Every other tap goes along the pixel's own way, where it has one.
    let mine = select(streak, me.xy, 2.0 * my_half > LEAST);
    var weight = f32(TAPS) / (OWN * max(2.0 * my_half, 1.0));
    var sum = own * weight;
    let off = noise(i.clip.xy);
    let most = vec2<i32>(ft.screen.xy) - 1;
    for (var k = 0; k < TAPS; k = k + 1) {
        let along = select(streak, mine, (k & 1) == 1);
        let share = (f32(k) + off) / f32(TAPS) - 0.5;
        let at = i.clip.xy + along * share;
        let there = textureLoad(second, clamp(vec2<i32>(at), vec2<i32>(0), most), 0).xyz;
        let far = length(along) * abs(share);
        let its_half = 0.5 * length(there.xy);
        // What crosses the tap's own line leaves little of itself along it.
        let agrees = abs(dot(there.xy, along)) / max(2.0 * its_half * length(along), 1e-3);
        let w = before(there.z, me.z) * thins(far, its_half) * agrees
            + before(me.z, there.z) * thins(far, my_half)
            + 2.0 * whole(far, its_half) * whole(far, my_half) * agrees;
        sum += textureSampleLevel(first, smooth_samp, at * ft.screen.zw, 0.0).rgb * w;
        weight += w;
    }
    return vec4<f32>(sum / weight, 1.0);
}
