// A film's lens (ADR 0368): what is off its focus spreads over a disc, gathered at half size.

struct Lens {
    // Metres in focus, the near plane (m), the endlessly far's disc and the widest (half-size px).
    focus: vec4<f32>,
    // The half-size picture's width and height, and one over them.
    size: vec4<f32>,
    // x the disc's width over its height.
    shape: vec4<f32>,
};
@group(0) @binding(0) var<uniform> lens: Lens;
@group(0) @binding(1) var first: texture_2d<f32>;
@group(0) @binding(2) var second: texture_2d<f32>;
@group(0) @binding(3) var third: texture_2d<f32>;
@group(0) @binding(4) var depth: texture_depth_2d;
@group(0) @binding(5) var smooth_samp: sampler;

#import fullscreen

const TAPS: i32 = 60;
// Of them, those kept to a pixel's own disc where a nearer thing's wider one reaches it.
const OWN_TAPS: i32 = 20;
const FILL_TAPS: i32 = 12;
const GOLDEN: f32 = 2.39996323;
// The half-size pixels a tile of the nearer discs' reach spans.
const TILE: i32 = 8;
// The smallest disc, in half-size pixels, that is worth a gather.
const LEAST: f32 = 0.6;
// The share by which texels' discs may differ for a tap between them to mix them.
const TAP_MIXES: f32 = 0.1;
// By how much of its own disc a texel beside it must be sharper to have an edge between them.
const EDGE_SHARE: f32 = 0.3;

// The disc's radius in half-size pixels, below 0 nearer than the focus; from a reverse-Z depth.
fn radius_of(d: f32) -> f32 {
    let z = lens.focus.y / max(d, 1e-7);
    let r = lens.focus.z * (z - lens.focus.x) / max(z, 1e-3);
    return clamp(r, -lens.focus.w, lens.focus.w);
}

// Four texels as one, on the side of the widest disc: nothing sharp is drawn into a blur.
fn four(c: array<vec4<f32>, 4>) -> vec4<f32> {
    var widest = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        if (abs(c[k].a) > abs(widest)) { widest = c[k].a; }
    }
    let slack = 0.5 * abs(widest) + 0.5;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        // Down to none: a hundredth of a lit face outshines the night sky beside it.
        let w = clamp(1.0 - abs(c[k].a - widest) / slack, 0.0, 1.0);
        sum += c[k].rgb * w;
        weight += w;
    }
    return vec4<f32>(sum / weight, widest);
}

@fragment
fn halved(i: FullOut) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(first)) - 1;
    let at = vec2<i32>(i.clip.xy) * 2;
    var r: array<f32, 16>;
    for (var k = 0; k < 16; k = k + 1) {
        let p = clamp(at + vec2<i32>((k & 3) - 1, (k >> 2) - 1), vec2<i32>(0), most);
        r[k] = radius_of(textureLoad(depth, p, 0));
    }
    var c: array<vec4<f32>, 4>;
    for (var k = 0; k < 4; k = k + 1) {
        let on = vec2<i32>(k & 1, k >> 1);
        let own = r[on.y * 4 + on.x + 5];
        var least = own;
        for (var j = 0; j < 9; j = j + 1) {
            least = min(least, r[(on.y + j / 3) * 4 + on.x + j % 3]);
        }
        // Smoothed, an edge's texel holds light of the nearer thing: a face would glow into the sky.
        let edged = own - least > EDGE_SHARE * abs(own) + 0.5;
        c[k] = vec4<f32>(textureLoad(first, min(at + on, most), 0).rgb, select(own, least, edged));
    }
    return four(c);
}

@fragment
fn shrunk(i: FullOut) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(first)) - 1;
    let at = vec2<i32>(i.clip.xy) * 2;
    var c: array<vec4<f32>, 4>;
    for (var k = 0; k < 4; k = k + 1) {
        c[k] = textureLoad(first, min(at + vec2<i32>(k & 1, k >> 1), most), 0);
    }
    return four(c);
}

// The widest disc before the focus in a tile.
@fragment
fn nearest(i: FullOut) -> @location(0) vec4<f32> {
    let most = vec2<i32>(lens.size.xy) - 1;
    let at = vec2<i32>(i.clip.xy) * TILE;
    var r = 0.0;
    for (var y = 0; y < TILE; y = y + 1) {
        for (var x = 0; x < TILE; x = x + 1) {
            r = max(r, -textureLoad(first, min(at + vec2<i32>(x, y), most), 0).a);
        }
    }
    return vec4<f32>(r, 0.0, 0.0, 1.0);
}

// The tiles round a tile whose discs reach it.
@fragment
fn reaching(i: FullOut) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(first)) - 1;
    let at = vec2<i32>(i.clip.xy);
    // As far as the widest disc: short of it a blur is cut off along the tiles.
    let tiles = i32(ceil(lens.focus.w / f32(TILE))) + 1;
    var r = 0.0;
    for (var y = -tiles; y <= tiles; y = y + 1) {
        for (var x = -tiles; x <= tiles; x = x + 1) {
            let near = textureLoad(first, clamp(at + vec2<i32>(x, y), vec2<i32>(0), most), 0).x;
            let off = max(length(vec2<f32>(f32(x), f32(y))) - 1.5, 0.0) * f32(TILE);
            r = max(r, select(0.0, near, near > off));
        }
    }
    return vec4<f32>(r, 0.0, 0.0, 1.0);
}

struct Layers {
    // What lies at the focus or past it.
    @location(0) far: vec4<f32>,
    // What lies before it, its light times its cover, and its cover.
    @location(1) near: vec4<f32>,
};

// Interleaved gradient noise (Jimenez 2014), the same each frame.
fn turn_of(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715)))) * 6.2831853;
}

// Smoothed, but for an edge between two discs: mixed there, a sharp face glowed into the sky.
fn tapped(at: vec2<f32>, level: f32) -> vec4<f32> {
    let s = textureSampleLevel(first, smooth_samp, at, level);
    let mip = i32(level + 0.5);
    let size = vec2<i32>(textureDimensions(first, mip));
    let one = textureLoad(first, clamp(vec2<i32>(at * vec2<f32>(size)), vec2<i32>(0), size - 1), mip);
    let apart = abs(s.a - one.a) > TAP_MIXES * max(abs(s.a), abs(one.a)) + 0.25;
    return select(s, one, apart);
}

@fragment
fn gathered(i: FullOut) -> Layers {
    let own = textureLoad(first, vec2<i32>(i.clip.xy), 0);
    let near = textureSampleLevel(second, smooth_samp, i.uv, 0.0).x;
    let r = max(abs(own.a), near);
    var o: Layers;
    if (r < LEAST) {
        o.far = vec4<f32>(own.rgb, 1.0);
        o.near = vec4<f32>(0.0);
        return o;
    }
    // Under a nearer thing's wide disc its own small one was hit by hardly a tap, and seen through.
    let small = max(abs(own.a), LEAST);
    let own_taps = select(0, OWN_TAPS, abs(own.a) >= LEAST && small < 0.7 * r);
    let turn = turn_of(i.clip.xy);
    // Behind an edge drawn sharp, the taps past it fill in what the edge hides.
    let furthest = select(max(own.a, 0.0) + 1.0, 1e3, own.a < 0.5);
    var far = vec4<f32>(own.rgb, 1.0) * clamp(own.a + 0.5, 0.05, 1.0);
    var before = vec4<f32>(0.0);
    for (var k = 0; k < TAPS; k = k + 1) {
        let within = k < own_taps;
        let of_them = f32(select(TAPS - own_taps, own_taps, within));
        let disc = select(r, small, within);
        let a = f32(k) * GOLDEN + turn;
        let step_out = sqrt((f32(select(k - own_taps, k, within)) + 0.5) / of_them);
        let out = vec2<f32>(cos(a), sin(a)) * (step_out * disc);
        let at = i.uv + out * vec2<f32>(lens.shape.x, 1.0) * lens.size.zw;
        // Each tap a level coarse enough that no light falls between two.
        let s = tapped(at, clamp(log2(disc * 1.7725 / sqrt(of_them)), 0.0, 3.0));
        let off = length(out);
        // The taps a disc of one pixel's radius has, there where this one is.
        let dense = f32(TAPS - own_taps) / (r * r)
            + select(0.0, f32(own_taps) / (small * small), off <= small);
        let far_reach = clamp(min(s.a, furthest) - off + 1.0, 0.0, 1.0) * step(0.0, s.a);
        far += vec4<f32>(s.rgb, 1.0) * (far_reach * f32(TAPS) / (r * r * dense));
        let wide = -s.a;
        let reach = clamp(wide - off + 1.0, 0.0, 1.0) * smoothstep(0.4, 1.0, wide);
        let widest = max(wide, 1.0);
        before += vec4<f32>(s.rgb, 1.0) * (reach / (widest * widest * dense));
    }
    let cover = clamp(before.a, 0.0, 1.0);
    o.far = vec4<f32>(far.rgb / max(far.a, 1e-4), 1.0);
    o.near = vec4<f32>(before.rgb / max(before.a, 1e-4) * cover, cover);
    return o;
}

// What the gather's few taps left uneven, smoothed over a share of the disc.
@fragment
fn filled(i: FullOut) -> Layers {
    let own = textureLoad(third, vec2<i32>(i.clip.xy), 0).a;
    let near = textureLoad(second, vec2<i32>(i.clip.xy), 0);
    var o: Layers;
    o.far = textureLoad(first, vec2<i32>(i.clip.xy), 0);
    o.near = near;
    let r = clamp(max(abs(own), lens.focus.w * near.a) * 0.18, 0.0, 3.5);
    if (r < 0.5) { return o; }
    let turn = turn_of(i.clip.yx + 17.0);
    var far = o.far;
    var before = near;
    for (var k = 0; k < FILL_TAPS; k = k + 1) {
        let a = f32(k) * GOLDEN + turn;
        let out = vec2<f32>(cos(a), sin(a)) * (sqrt((f32(k) + 0.5) / f32(FILL_TAPS)) * r);
        let at = i.uv + out * vec2<f32>(lens.shape.x, 1.0) * lens.size.zw;
        // Across an edge the far layer keeps to its own side.
        let there = textureSampleLevel(third, smooth_samp, at, 0.0).a;
        let same = clamp(1.0 - abs(there - own) / (0.5 * abs(own) + 1.0), 0.0, 1.0);
        far += textureSampleLevel(first, smooth_samp, at, 0.0) * same;
        before += textureSampleLevel(second, smooth_samp, at, 0.0);
    }
    o.far = far / far.a;
    o.near = before / f32(FILL_TAPS + 1);
    return o;
}

// How far a pixel is blurred, by those round it: a hair's depth is there only in some frames.
fn past_focus(px: vec2<i32>) -> f32 {
    let most = vec2<i32>(textureDimensions(depth)) - 1;
    var least = 1.0;
    var sum = 0.0;
    for (var k = 0; k < 9; k = k + 1) {
        let at = clamp(px + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), most);
        let blurs = smoothstep(0.7, 2.4, 2.0 * radius_of(textureLoad(depth, at, 0)));
        least = min(least, blurs);
        sum += blurs;
    }
    return max(least, smoothstep(0.45, 1.0, sum / 9.0));
}

// Of what lies before the focus, there or a pixel off: under its blur shows what is behind it.
fn before_focus(px: vec2<i32>) -> f32 {
    let most = vec2<i32>(textureDimensions(depth)) - 1;
    var blurs = 0.0;
    for (var k = 0; k < 9; k = k + 1) {
        let at = clamp(px + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), most);
        blurs = max(blurs, smoothstep(1.4, 3.6, -2.0 * radius_of(textureLoad(depth, at, 0))));
    }
    return blurs;
}

@fragment
fn laid(i: FullOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let sharp = textureLoad(first, px, 0).rgb;
    let far = textureSampleLevel(second, smooth_samp, i.uv, 0.0).rgb;
    let near = textureSampleLevel(third, smooth_samp, i.uv, 0.0);
    let col = mix(sharp, far, max(past_focus(px), before_focus(px)));
    return vec4<f32>(col * (1.0 - near.a) + near.rgb, 1.0);
}
