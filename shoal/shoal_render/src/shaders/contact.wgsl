// Contact shadows at full size (ADR 0036): from each pixel a short march toward the sun and one
// toward the lamp the frame picked, through the prepass's depth; where something stands in
// front of the march (no thicker than a hand), the pixel is in its shadow. What the cascades and
// the cube shadows are too coarse to show: a cup on a table, a boot on the deck, a chair's legs.
// Writes the sun's visibility (r) and the lamp's (g).

#import common
#import screen
#import screen_pass

// An occluder met past this share of the reach casts a fainter shadow, none at its end.
const CONTACT_FADE: f32 = 0.5;
// The least a surface must stand in front of the march to count, metres, and that much more a
// metre away: the face's own slope seen edge on is not an occluder.
const CONTACT_GAP: f32 = 0.004;
const CONTACT_GAP_PER_M: f32 = 0.002;

// How much of a light along `l` reaches `world` (normal `n`) past what stands within `reach`
// metres toward it on the screen.
fn contact_march(world: vec3<f32>, n: vec3<f32>, l: vec3<f32>, reach: f32, zd: f32, noise: f32) -> f32 {
    let start = world + n * (ss.contact.w * (1.0 + 0.02 * zd));
    let steps = max(u32(ss.steps.w), 1u);
    var vis = 1.0;
    for (var i = 0u; i < steps; i = i + 1u) {
        let t = (f32(i) + noise) / f32(steps);
        let s = ss_project(start + l * (reach * t));
        if (s.w < 0.5 || any(s.xy < vec2<f32>(0.0)) || any(s.xy > vec2<f32>(1.0))) {
            break;
        }
        let scene = ss_depth(vec2<i32>(s.xy * ss.size.xy));
        if (scene <= 0.0) {
            continue;
        }
        let ray_z = ss_view_depth(s.z);
        let gap = ray_z - ss_view_depth(scene);
        let thick = ss.contact.z * (1.0 + 0.05 * ray_z);
        if (gap > CONTACT_GAP + CONTACT_GAP_PER_M * ray_z && gap < thick) {
            vis = min(vis, smoothstep(CONTACT_FADE, 1.0, t));
        }
    }
    return vis;
}

@fragment
fn fs_contact(@builtin(position) fc: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(fc.xy);
    let d = ss_depth(p);
    if (d <= 0.0) {
        return vec4<f32>(1.0);
    }
    let uv = (vec2<f32>(p) + 0.5) / ss.size.xy;
    let world = ss_world(uv, d);
    let n = ss_normal(p);
    let zd = ss_view_depth(d);
    // Where along its steps the pixel's march samples: its place in the Bayer matrix, moved on
    // by one place each frame of the TAA sequence (`g.clock.y`; 0 without TAA). Each march is a
    // yes or no at a few points, so an occluder thinner than a step (a finger near the eye) is
    // met by some pixels' offsets and not their neighbours': held still, that is a stipple TAA
    // cannot average (lit dots in the shadow, a dithered edge; ADR 0039). Moved on, any 16
    // frames in a row see every pixel's march at each of the 16 offsets once: a still's 16
    // samples average them exactly, alike for every pixel.
    let noise = (f32((bayer4(vec2<u32>(p)) + u32(g.clock.y)) & 15u) + 0.5) / 16.0;
    var sun = 1.0;
    var lamp = 1.0;
    let l = normalize(g.sun_dir.xyz);
    if (dot(n, l) > 0.0 && max(g.sun_color.r, max(g.sun_color.g, g.sun_color.b)) > 0.0) {
        sun = contact_march(world, n, l, ss.contact.x, zd, noise);
    }
    if (ss.lamp.w > 0.5) {
        let to = ss.lamp.xyz - world;
        let dist = length(to);
        let ll = to / max(dist, 1e-4);
        if (dot(n, ll) > 0.0) {
            lamp = contact_march(world, n, ll, min(ss.contact.y, 0.8 * dist), zd, noise);
        }
    }
    let k = ss.on.w;
    return vec4<f32>(mix(1.0, sun, k), mix(1.0, lamp, k), 1.0, 1.0);
}
