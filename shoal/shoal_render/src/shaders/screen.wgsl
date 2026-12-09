// The screen-space indirect light (ADR 0036): what its passes and the lit pass share. The
// nearest-depth pyramid (`hiz`), its uniform (`ss`), the sums between a pixel, its depth, the
// eye's space and the world, and the march of a ray through the pyramid.

#import common

struct ScreenU {
    // The last frame's view-projection: where a point of the world stood on its screen.
    prev_view_proj: mat4x4<f32>,
    // x, y: the tangents of half the field of view across and down; z, w: the projection's
    // depth terms (a depth d lies w / (d + z) metres in front of the eye).
    lens: vec4<f32>,
    // The full screen's width and height, then the half screen's.
    size: vec4<f32>,
    // The last frame's eye (xyz); w 1 when its colour (the history) may be read.
    prev_eye: vec4<f32>,
    // The pyramid's mips, the history's mips, GTAO's slices and its steps a slice.
    counts: vec4<f32>,
    // SSR's most steps, SSGI's rays a pixel and most steps a ray, contact shadows' steps.
    steps: vec4<f32>,
    // How strongly each shows (0 off): GTAO, SSR, SSGI, contact shadows.
    on: vec4<f32>,
    // GTAO: its radius (m), the share of it it fades over, the power its result is raised to.
    ao: vec4<f32>,
    // SSR: the thickness taken behind a surface (m), its growth a metre off, the roughest face
    // it reflects on, and the roughness it starts to fade from.
    ssr: vec4<f32>,
    // SSGI: a ray's reach (m), the thickness taken behind a surface (m), the history's mip its
    // rays read at the least, and the room probe's irradiance strength.
    gi: vec4<f32>,
    // Contact shadows: the reach toward the sun (m), toward the lamp (m), the thickness taken
    // behind a surface (m), the lift off the face a march starts from (m).
    contact: vec4<f32>,
    // The lamp contact shadows are cast from (xyz), w 1 when there is one.
    lamp: vec4<f32>,
    // How strongly water shows the screen's reflections (x; 0 off).
    clear: vec4<f32>,
};

@group(0) @binding(15) var<uniform> ss: ScreenU;
// The nearest depth (reverse Z: the largest) of each cell, mip 0 the prepass's own.
@group(0) @binding(20) var hiz: texture_2d<f32>;

// The prepass's depth at a full-size pixel, held to the screen (0 where nothing was drawn).
fn ss_depth(px: vec2<i32>) -> f32 {
    let size = vec2<i32>(ss.size.xy);
    return textureLoad(hiz, clamp(px, vec2<i32>(0), size - 1), 0).r;
}

// How far in front of the eye (metres along its axis) a reverse-Z depth `d` lies.
fn ss_view_depth(d: f32) -> f32 {
    return ss.lens.w / max(d + ss.lens.z, 1e-7);
}

// The point of the world at a place of the screen (uv) and depth.
fn ss_world(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let h = g.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(d, 1e-7), 1.0);
    return h.xyz / h.w;
}

// The point of the eye's space at a place of the screen (uv) and depth, as GTAO counts it:
// x right, y up, z ahead.
fn ss_view_pos(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let z = ss_view_depth(d);
    return vec3<f32>((uv.x * 2.0 - 1.0) * ss.lens.x * z, (1.0 - uv.y * 2.0) * ss.lens.y * z, z);
}

// Where a point of the world falls on this frame's screen: uv, depth, and w 1 when it lies in
// front of the eye.
fn ss_project(p: vec3<f32>) -> vec4<f32> {
    let c = g.view_proj * vec4<f32>(p, 1.0);
    if (c.w <= 1e-6) {
        return vec4<f32>(0.0);
    }
    let n = c.xyz / c.w;
    return vec4<f32>(n.x * 0.5 + 0.5, 0.5 - n.y * 0.5, n.z, 1.0);
}

// Where a point of the world fell on the last frame's screen: uv, and z 1 when it lay in front
// of its eye and on its screen.
fn ss_prev_uv(p: vec3<f32>) -> vec3<f32> {
    let c = ss.prev_view_proj * vec4<f32>(p, 1.0);
    if (c.w <= 1e-6) {
        return vec3<f32>(0.0);
    }
    let uv = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
    let on = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    return vec3<f32>(uv, select(0.0, 1.0, on));
}

// The far end of a ray of `reach` metres from `p` along `dir`, cut short where it would come
// nearer the eye than twice its near plane: on the screen (uv, depth), w 1 when there is one.
fn ss_segment(p: vec3<f32>, dir: vec3<f32>, reach: f32) -> vec4<f32> {
    let pv = (g.view * vec4<f32>(p, 1.0)).xyz;
    let dv = (g.view * vec4<f32>(dir, 0.0)).xyz;
    var len = reach;
    if (dv.z > 1e-6) {
        len = min(len, (-pv.z - 2.0 * ss.lens.w) / dv.z);
    }
    if (len <= 1e-4) {
        return vec4<f32>(0.0);
    }
    return ss_project(p + dir * len);
}

// A unit normal folded onto an octahedron, in 0..1 (two channels of the prepass's normal target).
fn oct_encode(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    let q = select(p, (vec2<f32>(1.0) - abs(p.yx)) * s, n.z < 0.0);
    return q * 0.5 + 0.5;
}

fn oct_decode(e: vec2<f32>) -> vec3<f32> {
    let f = e * 2.0 - 1.0;
    var n = vec3<f32>(f, 1.0 - abs(f.x) - abs(f.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

// A pixel's place in a 4x4 Bayer matrix, 0..15: the passes' noise, the same every frame so a
// still view stays still with no history to smooth it; their 4x4 denoise takes it out.
fn bayer4(p: vec2<u32>) -> u32 {
    var m = array<u32, 16>(0u, 8u, 2u, 10u, 12u, 4u, 14u, 6u, 3u, 11u, 1u, 9u, 15u, 7u, 13u, 5u);
    return m[(p.y & 3u) * 4u + (p.x & 3u)];
}

// A ray across the screen from `origin` along `dir` (uv and reverse-Z depth, both linear along
// it there; t = 1 goes the whole of `dir`), marched through the nearest-depth pyramid from mip
// `first` (AMD FidelityFX SSSR's hierarchical march): it steps a cell at a time, climbing a mip
// each time it crosses a whole cell in front of everything in it and coming down one where it
// would pass behind the nearest surface in it, until it comes down below `first`. xyz where it
// stopped; w 1 when it came to a surface within `steps` steps and `reach` of t, 0 when it left
// the screen, went past the far plane or ran out.
fn ss_trace(origin: vec3<f32>, dir_in: vec3<f32>, first: i32, steps: u32, reach: f32) -> vec4<f32> {
    let top = max(i32(ss.counts.x) - 1, first);
    let dir = select(dir_in, vec3<f32>(1e-12), abs(dir_in) < vec3<f32>(1e-12));
    let inv = 1.0 / dir;
    let back = dir.xy < vec2<f32>(0.0);
    let full = ss.size.xy;
    let nudge_size = vec2<f32>(0.005 * exp2(f32(first))) / full;
    let nudge = select(nudge_size, -nudge_size, back);
    let floor_off = select(vec2<f32>(1.0), vec2<f32>(0.0), back);
    var mip = first;
    var res = vec2<f32>(textureDimensions(hiz, mip));
    // Out of the cell it starts in.
    let plane0 = (floor(origin.xy * res) + floor_off) / res + nudge;
    let t0 = (plane0 - origin.xy) * inv.xy;
    var t = min(t0.x, t0.y);
    var pos = origin + dir * t;
    for (var i = 0u; i < steps; i = i + 1u) {
        if (t > reach || any(pos.xy < vec2<f32>(0.0)) || any(pos.xy > vec2<f32>(1.0)) || pos.z <= 0.0) {
            return vec4<f32>(pos, 0.0);
        }
        let cell = pos.xy * res;
        let surface = textureLoad(hiz, vec2<i32>(cell), mip).r;
        let plane = (floor(cell) + floor_off) / res + nudge;
        var tt = vec3<f32>((plane - origin.xy) * inv.xy, (surface - origin.z) * inv.z);
        // Reverse Z: only a ray going away from the eye meets the surface's depth from in front.
        if (dir.z >= 0.0) {
            tt.z = 1e30;
        }
        let t_min = min(min(tt.x, tt.y), tt.z);
        let above = surface < pos.z;
        let crossed = above && t_min != tt.z;
        if (above) {
            t = t_min;
        }
        pos = origin + dir * t;
        if (crossed) {
            mip = min(mip + 1, top);
        } else {
            mip = mip - 1;
            if (mip < first) {
                return vec4<f32>(pos, select(0.0, 1.0, t <= reach));
            }
        }
        res = vec2<f32>(textureDimensions(hiz, mip));
    }
    return vec4<f32>(pos, 0.0);
}

// How far to believe where a march stopped (`hit`, from a ray that left the screen at
// `from_uv`): the point of the surface there (xyz) and a weight (w), 0 off the screen, on the
// sky, in the pixel it set out from, or further behind the surface than `thickness` metres,
// fading toward the screen's edges.
fn ss_hit(hit: vec3<f32>, from_uv: vec2<f32>, thickness: f32) -> vec4<f32> {
    if (any(hit.xy < vec2<f32>(0.0)) || any(hit.xy > vec2<f32>(1.0))) {
        return vec4<f32>(0.0);
    }
    if (all(abs(hit.xy - from_uv) < 2.0 / ss.size.xy)) {
        return vec4<f32>(0.0);
    }
    let surface = ss_depth(vec2<i32>(hit.xy * ss.size.xy));
    if (surface <= 0.0) {
        return vec4<f32>(0.0);
    }
    let at = ss_world(hit.xy, surface);
    let gap = abs(ss_view_depth(hit.z) - ss_view_depth(surface));
    var sure = 1.0 - smoothstep(0.0, thickness, gap);
    sure *= sure;
    let border = 0.05 * vec2<f32>(ss.size.y / ss.size.x, 1.0);
    let edge = smoothstep(vec2<f32>(0.0), border, hit.xy) * (vec2<f32>(1.0) - smoothstep(vec2<f32>(1.0) - border, vec2<f32>(1.0), hit.xy));
    return vec4<f32>(at, sure * edge.x * edge.y);
}
