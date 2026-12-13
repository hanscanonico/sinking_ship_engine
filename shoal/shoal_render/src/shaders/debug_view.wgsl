// The buffers a frame is drawn from, each shown in the frame's place (debug_view.rs, ADR 0136).

#import fullscreen

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var hiz: texture_2d<f32>;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var gtao: texture_2d<f32>;
@group(0) @binding(4) var ssr: texture_2d<f32>;
@group(0) @binding(5) var ssgi: texture_2d<f32>;
@group(0) @binding(6) var contact: texture_2d<f32>;
@group(0) @binding(7) var velocity: texture_2d<f32>;
@group(0) @binding(8) var reactive: texture_2d<f32>;
@group(0) @binding(9) var sea_mask: texture_2d<f32>;
@group(0) @binding(10) var local_tex: texture_2d<f32>;
@group(0) @binding(11) var bloom: texture_2d<f32>;
// The head of screen.wgsl's `ScreenU`, whose buffer this is.
struct Lens {
    prev_view_proj: mat4x4<f32>,
    lens: vec4<f32>,
};
@group(0) @binding(12) var<uniform> ss: Lens;
struct Debug {
    view: u32,
    tiles: u32,
    _a: u32,
    _b: u32,
};
@group(0) @binding(13) var<uniform> dbg: Debug;

// `DebugView`'s order: 0 is the frame itself, never drawn here.
const SCENE: u32 = 1u;
const STOPS: u32 = 2u;
const DEPTH: u32 = 3u;
const NORMALS: u32 = 4u;
const ROUGHNESS: u32 = 5u;
const OCCLUSION: u32 = 6u;
const BENT: u32 = 7u;
const REFLECTIONS: u32 = 8u;
const BOUNCE: u32 = 9u;
const CONTACT: u32 = 10u;
const MOTION: u32 = 11u;
const REACTIVE: u32 = 12u;
const SEA_MASK: u32 = 13u;
const LOCAL: u32 = 14u;
const BLOOM: u32 = 15u;
const GRID: u32 = 16u;

// taa.rs's `NO_VELOCITY`, halved: none of a real pixel's motion comes near it.
const NO_VELOCITY: f32 = 15000.0;
// local.wgsl's middle grey, in pre-exposed stops.
const LOCAL_MIDDLE: f32 = -2.474;
const MIDDLE_GREY: f32 = 0.18;
// Middle grey to about 0.4 shown.
const PLAIN_GAIN: f32 = 4.0;

fn at(t: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(t));
    let px = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
    return textureLoad(t, px, 0);
}

// Google's Turbo, polynomial fit by Ruofei Du: dark blue at 0 through green to dark red at 1.
fn turbo(x: f32) -> vec3<f32> {
    let t = clamp(x, 0.0, 1.0);
    let v4 = vec4<f32>(1.0, t, t * t, t * t * t);
    let v2 = v4.zw * v4.z;
    return vec3<f32>(
        dot(v4, vec4<f32>(0.13572138, 4.61539260, -42.66032258, 132.13108234)) + dot(v2, vec2<f32>(-152.94239396, 59.28637943)),
        dot(v4, vec4<f32>(0.09140261, 2.19418839, 4.84296658, -14.18503333)) + dot(v2, vec2<f32>(4.27729857, 2.82956604)),
        dot(v4, vec4<f32>(0.10667330, 12.64194608, -60.58204836, 110.36276771)) + dot(v2, vec2<f32>(-89.90310912, 27.34824973)),
    );
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Light, pre-exposed, brought into [0, 1) with no look of its own.
fn plain(c: vec3<f32>) -> vec3<f32> {
    let k = max(c * PLAIN_GAIN, vec3<f32>(0.0));
    return k / (1.0 + k);
}

fn oct_decode(e: vec2<f32>) -> vec3<f32> {
    let f = e * 2.0 - 1.0;
    var n = vec3<f32>(f, 1.0 - abs(f.x) - abs(f.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

fn hue(h: f32) -> vec3<f32> {
    let k = fract(h + vec3<f32>(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0;
    return clamp(abs(k - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Display-encoded.
fn shown(view: u32, uv: vec2<f32>) -> vec3<f32> {
    let d = at(hiz, uv).r;
    let sky = d <= 0.0;
    switch view {
        case SCENE: {
            return plain(at(hdr, uv).rgb);
        }
        case STOPS: {
            // Stops from middle grey, -8 to +8.
            let s = log2(max(luma(at(hdr, uv).rgb), 1e-8) / MIDDLE_GREY);
            return turbo((s + 8.0) / 16.0);
        }
        case DEPTH: {
            // Metres ahead, 0.25 m to 4 km on a log scale; the sky black.
            if (sky) { return vec3<f32>(0.0); }
            let z = ss.lens.w / max(d + ss.lens.z, 1e-7);
            return turbo((log2(z) + 2.0) / 14.0);
        }
        case NORMALS: {
            if (sky) { return vec3<f32>(0.0); }
            return oct_decode(at(normals, uv).xy) * 0.5 + 0.5;
        }
        case ROUGHNESS: {
            if (sky) { return vec3<f32>(0.0); }
            let n = at(normals, uv);
            return vec3<f32>(n.z, n.z, mix(n.z, 1.0, 0.5 * n.w));
        }
        case OCCLUSION: {
            return vec3<f32>(at(gtao, uv).a);
        }
        case BENT: {
            return at(gtao, uv).rgb;
        }
        case REFLECTIONS: {
            return plain(at(ssr, uv).rgb);
        }
        case BOUNCE: {
            return plain(at(ssgi, uv).rgb);
        }
        case CONTACT: {
            // Sun red, lamps green: yellow where neither is shadowed.
            let c = at(contact, uv);
            return vec3<f32>(c.r, c.g, 0.0);
        }
        case MOTION: {
            // Hue by direction, brightness by pixels moved (half at 4 px); magenta where none drew.
            let v = at(velocity, uv).xy;
            if (abs(v.x) >= NO_VELOCITY) { return vec3<f32>(1.0, 0.0, 1.0); }
            let px = v * vec2<f32>(textureDimensions(velocity));
            let moved = length(px);
            let a = atan2(px.y, px.x) / 6.2831853 + 0.5;
            return hue(a) * (moved / (moved + 4.0));
        }
        case REACTIVE: {
            return vec3<f32>(at(reactive, uv).r);
        }
        case SEA_MASK: {
            // Held off white, ice blue.
            let m = at(sea_mask, uv).r;
            if (m > 0.1 && m < 0.5) { return vec3<f32>(0.2, 0.6, 1.0); }
            return vec3<f32>(m);
        }
        case LOCAL: {
            // The light round each texel, in stops from middle grey as the local tonemap reads it.
            let l = at(local_tex, uv).r - LOCAL_MIDDLE;
            return turbo((l + 8.0) / 16.0);
        }
        case BLOOM: {
            return plain(at(bloom, uv).rgb);
        }
        default: {
            return vec3<f32>(0.0);
        }
    }
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    var view = dbg.view;
    var uv = i.uv;
    if (view == GRID) {
        // Every view but the grid, left to right then down; a thin dark rule between.
        let n = f32(dbg.tiles);
        let cell = floor(i.uv * n);
        view = SCENE + u32(cell.y * n + cell.x);
        uv = fract(i.uv * n);
        let edge = min(uv, 1.0 - uv) * vec2<f32>(textureDimensions(hdr)) / n;
        if (min(edge.x, edge.y) < 1.0 || view >= GRID) {
            return vec4<f32>(0.02, 0.02, 0.02, 1.0);
        }
    }
    // The surface encodes: undone as the tonemap undoes it (agx_eotf).
    return vec4<f32>(pow(shown(view, uv), vec3<f32>(2.2)), 1.0);
}
