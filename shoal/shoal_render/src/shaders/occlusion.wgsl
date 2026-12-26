// What stands wholly behind what is drawn is left out of the camera's passes (ADR 0559).

struct Cull {
    view: mat4x4<f32>,
    was_view: mat4x4<f32>,
    // x, y the projection's scales, z near; w of `was` 1 when the pyramid holds last frame's.
    lens: vec4<f32>,
    was_lens: vec4<f32>,
    // The scene in pixels, the batches, the places in each list of `drawn`.
    size: vec4<u32>,
    // Each level's place in the pyramid, its width and height.
    levels: array<vec4<u32>, LEVELS_MOST>,
};
struct Batch {
    ball: vec4<f32>,
    start: u32,
    count: u32,
    index_count: u32,
    first_index: u32,
    base_vertex: u32,
    spare_a: u32,
    spare_b: u32,
    spare_c: u32,
};
@group(0) @binding(0) var<uniform> cull: Cull;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> prev_models: array<mat4x4<f32>>;
@group(0) @binding(3) var<storage, read> batches: array<Batch>;
// Lists of places as long as the instances: each its own, then those drawn first, after, in all.
@group(0) @binding(4) var<storage, read_write> drawn: array<u32>;
@group(0) @binding(5) var<storage, read_write> args: array<u32>;
@group(0) @binding(6) var<storage, read_write> pyramid: array<f32>;
@group(1) @binding(0) var depth: texture_depth_2d;
@group(1) @binding(1) var<uniform> level: vec4<u32>;

struct Instance {
    model: mat4x4<f32>,
    normal: mat4x4<f32>,
};

const LEVELS_MOST: u32 = 16u;
const BASE: u32 = 4u;
// Pixels more each way: the jitter, and an edge rounded; metres and a share more of a ball.
const PIXELS_MORE: f32 = 1.5;
const BALL_MORE: vec2<f32> = vec2<f32>(0.02, 1.02);
// Texels a ball's box spans at most at the level it is held to.
const SPANS: u32 = 3u;
const FIRST: u32 = 1u;
const AFTER: u32 = 2u;
const ALL: u32 = 3u;

fn ball_in(view: mat4x4<f32>, model: mat4x4<f32>, ball: vec4<f32>) -> vec4<f32> {
    let grown = max(length(model[0].xyz), max(length(model[1].xyz), length(model[2].xyz)));
    let middle = view * (model * vec4<f32>(ball.xyz, 1.0));
    return vec4<f32>(middle.xy, -middle.z, ball.w * grown * BALL_MORE.y + BALL_MORE.x);
}

// Least and most slope of a ball `off` to a side and `ahead`, wholly before the eye (Mara 2013).
fn slopes(off: f32, ahead: f32, r: f32) -> vec2<f32> {
    let t = sqrt(max(off * off + ahead * ahead - r * r, 0.0));
    return vec2<f32>(
        (t * off - r * ahead) / (t * ahead + r * off),
        (t * off + r * ahead) / (t * ahead - r * off),
    );
}

fn hidden(ball: vec4<f32>, lens: vec4<f32>) -> bool {
    let before = ball.z - ball.w;
    if (before <= lens.z) { return false; }
    let x = slopes(ball.x, ball.z, ball.w) * lens.x;
    let y = slopes(ball.y, ball.z, ball.w) * lens.y;
    // A ball half behind the eye's side has no bounds there.
    if (!(x.x <= x.y && y.x <= y.y)) { return false; }
    let size = vec2<f32>(cull.size.xy);
    let low = vec2<f32>(x.x * 0.5 + 0.5, 0.5 - y.y * 0.5) * size - PIXELS_MORE;
    let high = vec2<f32>(x.y * 0.5 + 0.5, 0.5 - y.x * 0.5) * size + PIXELS_MORE;
    if (any(high < vec2<f32>(0.0)) || any(low > size)) { return true; }
    var a = vec2<u32>(clamp(low, vec2<f32>(0.0), size - 1.0)) / BASE;
    var b = vec2<u32>(clamp(high, vec2<f32>(0.0), size - 1.0)) / BASE;
    var at = 0u;
    while (any(b - a > vec2<u32>(SPANS)) && at < LEVELS_MOST - 1u && cull.levels[at + 1u].y > 0u) {
        a = a >> vec2<u32>(1u);
        b = b >> vec2<u32>(1u);
        at += 1u;
    }
    let held = cull.levels[at];
    // Reverse Z: hidden where all that is drawn over its box is nearer than its nearest point.
    let nearest = lens.z / before;
    for (var row = a.y; row <= b.y; row += 1u) {
        for (var column = a.x; column <= b.x; column += 1u) {
            if (pyramid[held.x + row * held.y + column] <= nearest) { return false; }
        }
    }
    return true;
}

fn tell(batch: u32, list: u32, start: u32, count: u32) {
    let b = batches[batch];
    let at = ((list - FIRST) * cull.size.z + batch) * 5u;
    args[at] = b.index_count;
    args[at + 1u] = count;
    args[at + 2u] = b.first_index;
    args[at + 3u] = b.base_vertex;
    args[at + 4u] = list * cull.size.w + start;
}

// A thin wire is widened as it is drawn (pbr.wgsl): its ball does not hold it.
fn is_wire(place: u32) -> bool {
    return instances[place].normal[3].w > 0.5;
}

// What last frame's pyramid shows of it as it was then: a guess, mended by `cs_after`.
@compute @workgroup_size(64)
fn cs_first(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= cull.size.z) { return; }
    let b = batches[id.x];
    let list = FIRST * cull.size.w + b.start;
    let unseen = ALL * cull.size.w + b.start;
    var count = 0u;
    for (var k = 0u; k < b.count; k += 1u) {
        let place = b.start + k;
        var shown = cull.was_lens.w < 0.5 || is_wire(place);
        if (!shown) {
            shown = !hidden(ball_in(cull.was_view, prev_models[place], b.ball), cull.was_lens);
        }
        // Kept for `cs_after`, which lays the whole list over it.
        drawn[unseen + k] = select(0u, 1u, shown);
        if (shown) {
            drawn[list + count] = place;
            count += 1u;
        }
    }
    tell(id.x, FIRST, b.start, count);
}

// The rest that this frame's own depth does not hide, then all that is drawn, in their order.
@compute @workgroup_size(64)
fn cs_after(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= cull.size.z) { return; }
    let b = batches[id.x];
    let after = AFTER * cull.size.w + b.start;
    let all = ALL * cull.size.w + b.start;
    var more = 0u;
    var count = 0u;
    for (var k = 0u; k < b.count; k += 1u) {
        let place = b.start + k;
        var shown = drawn[all + k] == 1u;
        if (!shown && !hidden(ball_in(cull.view, instances[place].model, b.ball), cull.lens)) {
            shown = true;
            drawn[after + more] = place;
            more += 1u;
        }
        // Never past the place just read.
        if (shown) {
            drawn[all + count] = place;
            count += 1u;
        }
    }
    tell(id.x, AFTER, b.start, more);
    tell(id.x, ALL, b.start, count);
}

// The furthest depth of each 4 by 4 pixels.
@compute @workgroup_size(8, 8)
fn cs_base(@builtin(global_invocation_id) id: vec3<u32>) {
    let to = cull.levels[0];
    if (id.x >= to.y || id.y >= to.z) { return; }
    let last = cull.size.xy - 1u;
    var least = 1.0;
    for (var k = 0u; k < BASE * BASE; k += 1u) {
        let p = min(id.xy * BASE + vec2<u32>(k % BASE, k / BASE), last);
        least = min(least, textureLoad(depth, p, 0));
    }
    pyramid[to.x + id.y * to.y + id.x] = least;
}

@compute @workgroup_size(8, 8)
fn cs_down(@builtin(global_invocation_id) id: vec3<u32>) {
    let to = cull.levels[level.x];
    if (id.x >= to.y || id.y >= to.z) { return; }
    let under = cull.levels[level.x - 1u];
    var least = 1.0;
    for (var k = 0u; k < 4u; k += 1u) {
        let p = min(id.xy * 2u + vec2<u32>(k & 1u, k >> 1u), under.yz - 1u);
        least = min(least, pyramid[under.x + p.y * under.y + p.x]);
    }
    pyramid[to.x + id.y * to.y + id.x] = least;
}
