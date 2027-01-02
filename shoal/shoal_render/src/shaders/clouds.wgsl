// The clouds' walk (ADR 0078), their faces worn by a wrapping picture of billows (cloud_billow.rs).

#import common

@group(1) @binding(4) var cloud_billow: texture_3d<f32>;
@group(1) @binding(5) var cloud_wrap: sampler;

// Clouds with depth (ADR 0078): the slab's depth (m); how far up it a column of mass 1 stands.
const CLOUD_TALL: f32 = 900.0;
const CLOUD_DOME: f32 = 0.75;
// How fast a cloud thickens inward of its face, and how far the finer noise wears the face.
const CLOUD_FIRM: f32 = 5.0;
const CLOUD_WORN: f32 = 0.9;
// Metres: cloud_billow.rs's picture repeats, for the great billows and for the small.
const CLOUD_BILLOW_TILE: f32 = 1500.0;
const CLOUD_CURL_TILE: f32 = 560.0;
// The great billows' width (m); how far a column leans downwind per metre it rises.
const CLOUD_WORN_SCALE: f32 = 260.0;
const CLOUD_LEAN: f32 = 0.25;
// The walk: clear-air strides at most this long (m), so many at least and at most; steps in all.
const CLOUD_STRIDE: f32 = 400.0;
const CLOUD_STRIDES_LEAST: f32 = 10.0;
const CLOUD_STRIDES_MOST: f32 = 56.0;
const CLOUD_STEPS_MOST: i32 = 112;
// Their sun over the flat layer's (lit faces as white as thick cloud); their bases' share of sky.
const CLOUD_LIT: f32 = 2.0;
const CLOUD_BASE_SKY: f32 = 0.75;
// How much nearer a face the finer octaves may bring a point; how far out the walk strides again.
const CLOUD_FINER_MOST: f32 = 0.35;
const CLOUD_LEFT: f32 = 0.3;

// Past nought inside a cloud, the further the deeper, by the layer's `octaves` largest.
fn cloud_inside(xz: vec2<f32>, h: f32, octaves: u32, foot: f32) -> f32 {
    let y = h / (CLOUD_TALL * CLOUD_DOME);
    return cloud_mass(xz + CLOUD_WIND * (CLOUD_LEAN * h), octaves, foot) - y * y;
}

// r the great billows, g the small ones on them, each 0 between lobes and 1 at their hearts.
fn cloud_billows(xz: vec2<f32>, h: f32) -> vec2<f32> {
    let across = xz - CLOUD_WIND * (g.clouds.w * g.camera_pos.w);
    let p = vec3<f32>(across.x, h, across.y);
    let great = textureSampleLevel(cloud_billow, cloud_wrap, p / CLOUD_BILLOW_TILE, 0.0).r;
    // Turned, so the two tiles' repeats never line up.
    let turned = vec3<f32>(0.8 * p.x - 0.6 * p.z, p.y, 0.6 * p.x + 0.8 * p.z);
    return vec2<f32>(great, textureSampleLevel(cloud_billow, cloud_wrap, turned / CLOUD_CURL_TILE, 0.0).g);
}

// Density 0..1: the face worn between its billows, more the higher (the base stays flat).
fn cloud_worn(inside: f32, xz: vec2<f32>, h: f32, foot: f32) -> f32 {
    let y = clamp(h / CLOUD_TALL, 0.0, 1.0);
    var s = inside;
    var great = 0.5;
    let keep = 1.0 - smoothstep(0.25, 0.5, foot / CLOUD_WORN_SCALE);
    if (keep > 0.0 && s > -CLOUD_WORN && s < 1.0 / CLOUD_FIRM + CLOUD_WORN) {
        let lobes = cloud_billows(xz, h);
        great = lobes.x;
        let finest = 1.0 - smoothstep(0.05, 0.15, foot / CLOUD_WORN_SCALE);
        let worn = 1.0 - 0.72 * lobes.x - 0.28 * mix(0.5, lobes.y, finest);
        s -= CLOUD_WORN * mix(0.45, 1.0, y) * max(worn - 0.38, -0.3) * keep;
    }
    // Its base hangs lower under each billow, its top thinned out under the slab's.
    let ends = smoothstep(0.0, 0.12, y - 0.16 * (1.0 - great)) * (1.0 - smoothstep(0.9, 1.0, y));
    return clamp(s * CLOUD_FIRM, 0.0, 1.0) * ends;
}

// Metres of whole cloud toward the sun: two looks sunward by the layer's largest octaves.
fn cloud_sunward(xz: vec2<f32>, h: f32, foot: f32) -> f32 {
    let sun = normalize(g.sun_dir.xyz);
    var metres = 0.0;
    for (var k = 0; k < 2; k = k + 1) {
        let far = select(400.0, 120.0, k == 0);
        let reach = select(380.0, 180.0, k == 0);
        let up = h + sun.y * far;
        if (up > 0.0 && up < CLOUD_TALL) {
            let inside = cloud_inside(xz + sun.xz * far, up, 3u, foot + 0.5 * far);
            metres += clamp(inside * CLOUD_FIRM, 0.0, 1.0) * reach;
        }
    }
    return metres * cloud_slant(sun.y);
}

// Bayer place moved on one each TAA frame (`g.clock.y`): any 16 frames see each of the 16 once.
fn cloud_dither(px: vec2<f32>) -> f32 {
    return (f32((bayer4(vec2<u32>(px)) + u32(g.clock.y)) & 15u) + 0.5) / 16.0;
}

// x how dense (`cloud_worn`), y how far inside by the layer alone (`cloud_inside`).
fn cloud_along(dir: vec3<f32>, near: f32, t: f32, blur: f32) -> vec2<f32> {
    let h = t * dir.y;
    let at = g.camera_pos.xz + dir.xz * (near + t);
    let foot = (near + t) * blur;
    let inside = cloud_inside(at, h, 5u, foot);
    // The wear brings a face no nearer than this.
    if (inside < -0.3 * CLOUD_WORN) { return vec2<f32>(0.0, inside); }
    return vec2<f32>(cloud_worn(inside, at, h, foot), inside);
}

// rgb the light to the eye, a how much sky shows through; `blur` radians a pixel.
fn cloud_volume(dir_in: vec3<f32>, blur: f32, px: vec2<f32>) -> vec4<f32> {
    let clear = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let dir = normalize(dir_in);
    let rise = g.clouds.z - g.camera_pos.y;
    if (g.clouds.x <= 0.0 || dir.y < 0.01 || rise <= 0.0) { return clear; }
    let near = rise / dir.y;
    let fade = exp(-near / CLOUD_HAZE) * smoothstep(0.01, 0.07, dir.y);
    if (fade < 0.004) { return clear; }
    let path = CLOUD_TALL / dir.y;
    let stride = path / clamp(ceil(path / CLOUD_STRIDE), CLOUD_STRIDES_LEAST, CLOUD_STRIDES_MOST);
    let step = stride * 0.25;

    let sun = normalize(g.sun_dir.xyz);
    let cos_t = dot(dir, sun);
    let sun_light = air_sun_at(g.clouds.z + 0.5 * CLOUD_TALL) * (CLOUD_SUN_GAIN * CLOUD_LIT);
    // The sky lights them from above, whiter for the cloud.
    var sky = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0)) / PI;
    sky = mix(sky, vec3<f32>(dot(sky, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.4) * CLOUD_SKY_GAIN;
    // Optical depth a metre of whole cloud: the layer's thickest over the flat layer's depth.
    let per_m = g.clouds.y / CLOUD_DEPTH;

    var t = stride * cloud_dither(px);
    var walked = 0.0;
    var walking = false;
    // Under nought where the walk has not yet looked.
    var before = -1.0;
    var through = 1.0;
    var light = vec3<f32>(0.0);
    var under = vec3<f32>(0.0);
    var lit = false;
    // Kept once little shows through.
    var sunward = 0.0;
    for (var i = 0; i < CLOUD_STEPS_MOST; i = i + 1) {
        if (t >= path || through < 0.03) { break; }
        if (!walking) {
            // Clear by the largest octaves, whatever the finer add: a stride on.
            let h = t * dir.y;
            let at = g.camera_pos.xz + dir.xz * (near + t);
            if (cloud_inside(at, h, 3u, (near + t) * blur) + CLOUD_FINER_MOST <= 0.0) {
                t += stride;
                continue;
            }
            // Near cloud: back to the last clear place (never over what is walked), in steps.
            walking = true;
            before = -1.0;
            t = max(t - stride + step, walked);
            continue;
        }
        var here = cloud_along(dir, near, t, blur);
        if (here.y < -CLOUD_LEFT) {
            walking = false;
            walked = t;
            t += stride;
            continue;
        }
        if (here.x > 0.0 && before == 0.0) {
            // A face within the last step: found by halving, so no pixel's stride places it.
            var clear_at = t - step;
            for (var k = 0; k < 3; k = k + 1) {
                let middle = 0.5 * (clear_at + t);
                let there = cloud_along(dir, near, middle, blur);
                if (there.x > 0.0) {
                    t = middle;
                    here = there;
                } else {
                    clear_at = middle;
                }
            }
            before = here.x;
            t += step;
            continue;
        }
        let rho = 0.5 * (max(before, 0.0) + here.x);
        before = here.x;
        if (rho > 0.0) {
            let h = t * dir.y;
            let at = g.camera_pos.xz + dir.xz * (near + t);
            let foot = (near + t) * blur;
            if (!lit) {
                lit = true;
                // A lit ship under them lights their undersides (ADR 0042).
                if (glow_on()) {
                    let fluence = glow_fluence(vec3<f32>(at.x, g.clouds.z, at.y));
                    under = fluence * (CLOUD_GLOW_GAIN * CLOUD_GLOW_ALBEDO / PI);
                }
            }
            if (through > 0.2) { sunward = cloud_sunward(at, h, foot); }
            let tau_sun = per_m * (here.x * 20.0 + sunward);
            // The sky's light on it: the least on its base, and less the more cloud stands over.
            let open = mix(CLOUD_BASE_SKY, 1.0, h / CLOUD_TALL) * mix(1.0, 0.6, clamp(here.y, 0.0, 1.0));
            let l = sun_light * cloud_scattered(tau_sun, cos_t) + sky * open + under;
            let a = 1.0 - exp(-per_m * rho * step);
            light += l * (through * a);
            through *= 1.0 - a;
        }
        t += step;
    }
    let alpha = (1.0 - through) * fade;
    return vec4<f32>(light * fade, 1.0 - alpha);
}
