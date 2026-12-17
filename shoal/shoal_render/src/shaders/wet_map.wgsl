// What indoor water has wet (ADR 0159, wet_map.rs): floors and walls near the eye.

#import common

const WET_LAYERS: u32 = 4u;
const WET_SIZE: vec2<f32> = vec2<f32>(224.0, 128.0);

struct WetMap {
    to_local: mat4x4<f32>,
    // x how many layers, y 1 / a texel (m), z the height byte's start under the floor, w its range.
    scale: vec4<f32>,
    // xy the low corner (x, z), z the floor, w the top.
    layers: array<vec4<f32>, WET_LAYERS>,
};
@group(0) @binding(16) var wet_texels: texture_2d_array<f32>;
@group(0) @binding(29) var<uniform> wet_map: WetMap;

// Metres off a wall its wetness is read at: its own room's, never the next one's.
const WET_OFF_WALL: f32 = 0.16;
// Metres a wall's tide line wanders by, and its runs' breadth.
const WET_LINE_RAGGED: f32 = 0.07;
// Metres over the mark that the water laps and splashes.
const WET_LAPPED: f32 = 0.06;
const WET_RUNS: f32 = 0.06;
// How wet a floor is before water stands on it.
const WET_STANDS: f32 = 0.55;
// Metres a floor is read aside by, so its edge does not show the map's columns.
const WET_STRAYS: f32 = 0.34;

struct Soaked {
    // 1 soaked through, 0 dry.
    wet: f32,
    // 1 where a film of water stands on it and levels it.
    film: f32,
    // How far its colour goes toward its square.
    dark: f32,
};

// `geo` its face's normal in the world, `foot` metres a pixel.
fn soaked_at(world: vec3<f32>, geo: vec3<f32>, foot: f32, clamped: sampler) -> Soaked {
    var out = Soaked(0.0, 0.0, 0.0);
    let count = u32(wet_map.scale.x);
    if (count == 0u) { return out; }
    let p = (wet_map.to_local * vec4<f32>(world, 1.0)).xyz;
    let n = (wet_map.to_local * vec4<f32>(geo, 0.0)).xyz;
    let strays = vec2<f32>(cloud_noise(p.xz * 3.1), cloud_noise(p.zx * 2.7 + 19.3)) + 0.4 * vec2<f32>(cloud_noise(p.xz * 9.0 + 3.1), cloud_noise(p.zx * 8.3));
    let aside = (strays - 0.7) * (WET_STRAYS * smoothstep(0.75, 0.95, n.y));
    for (var k = 0u; k < count; k = k + 1u) {
        let layer = wet_map.layers[k];
        if (p.y < layer.z - wet_map.scale.z || p.y >= layer.w) { continue; }
        let uv = (p.xz + n.xz * WET_OFF_WALL + aside - layer.xy) * wet_map.scale.y / WET_SIZE;
        if (any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) { continue; }
        let held = textureSampleLevel(wet_texels, clamped, uv, i32(k), 0.0).xy;
        if (held.y <= 0.004) { continue; }
        let mark = layer.z - wet_map.scale.z + held.x * wet_map.scale.w;
        let along = p.x * (1.0 - abs(n.x)) + p.z * (1.0 - abs(n.z));
        let calm = clamp(foot / WET_RUNS, 0.0, 1.0);
        let coarse = cloud_noise(vec2<f32>(along * 2.1, p.y * 0.7));
        let runs = mix(cloud_noise(vec2<f32>(along / WET_RUNS, p.y * 1.3)), 0.5, calm);
        let line = mark + WET_LAPPED + WET_LINE_RAGGED * (coarse + runs - 1.3);
        let under = 1.0 - smoothstep(line - 0.06, line + 0.03, p.y);
        if (under <= 0.0) { continue; }
        let level = smoothstep(0.75, 0.95, n.y);
        // A floor dries in patches, a wall evenly but for its runs.
        let patches = 0.65 * cloud_noise(p.xz * 1.3) + 0.35 * mix(cloud_noise(p.xz * 6.1 + 7.7), 0.5, calm);
        let wall = saturate(held.y * 1.6) * (0.75 + 0.25 * runs);
        let floor_ = smoothstep(patches - 0.25, patches + 0.15, held.y * 1.2);
        out.wet = max(out.wet, under * mix(wall, floor_, level));
        let stands = smoothstep(WET_STANDS, WET_STANDS + 0.2, held.y * 0.75 + 0.5 * (1.0 - patches) - 0.12);
        out.film = max(out.film, under * level * stands);
    }
    return out;
}
