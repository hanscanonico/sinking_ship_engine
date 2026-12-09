// The open sea (ADR 0033): a camera-centred polar grid displaced by three cascades of FFT waves
// (`ocean_sim.wgsl`: 250 m, 37 m and 5 m patches), each sampled at the mip whose texel is as
// wide as the grid cell (in the vertex stage) or the pixel's reach on the water (in the
// fragment stage).
//
// Drawn as a filtered rough surface (after LEADR, ADR 0021): what a mip leaves out of the
// slopes, the waves too fine for the pixel, goes into the roughness instead (its variance read
// from the spectrum's own table), widening the sun's lobe, spreading the sky's reflection and
// lowering the Fresnel of grazing views. Far off it is the same sea, its waves all in its
// roughness: none aliases into streaks, and none is lost.

#import common
#import sea_contact

// Foam lying on the sea: middle (xy = world xz), along (zw, unit); size across/along (xy),
// surface and deep foam strength (zw).
struct FoamPatchU {
    middle_along: vec4<f32>,
    size_strength: vec4<f32>,
};
// A box the sea may be held off in (`DryBox`): world to its frame, and its half-extents (xyz).
struct DryBoxU {
    to_local: mat4x4<f32>,
    half: vec4<f32>,
};
struct Ocean {
    cascades: array<vec4<f32>, 3>, // x patch (m), y texel (m), z 1 / patch
    slopes: array<vec4<f32>, 8>,   // slope variance of every wave shorter than 512 / √2^j m
    wind: vec4<f32>,        // xy the way the wind blows, z significant height (m), w scattering
    deep: vec4<f32>,        // rgb deep water colour
    shallow: vec4<f32>,     // rgb scatter colour, w foam amount
    params: vec4<f32>,      // x sea level, y fade start (m), z fade end (m), w roughness
    patches: array<FoamPatchU, 32>,
    patch_count: vec4<f32>, // x how many
    dry_boxes: array<DryBoxU, 16>,
    dry_box_count: vec4<f32>,  // x how many; none: LAYER_NO_SEA holds it off wherever nearest
};

// Whether the sea's surface at `p` lies in a dry box, where LAYER_NO_SEA may hold it off.
fn in_dry_box(p: vec3<f32>) -> bool {
    let n = u32(ocean.dry_box_count.x);
    if (n == 0u) { return true; }
    for (var k = 0u; k < n; k = k + 1u) {
        let q = (ocean.dry_boxes[k].to_local * vec4<f32>(p, 1.0)).xyz;
        if (all(abs(q) <= ocean.dry_boxes[k].half.xyz)) { return true; }
    }
    return false;
}
@group(1) @binding(0) var<uniform> ocean: Ocean;
// 1 where the nearest surface is her inside (LAYER_NO_SEA): the sea is not drawn there.
@group(1) @binding(1) var sea_mask: texture_2d<f32>;
// The depth prepass's depth, copied before the sea is drawn: the opaque surface behind it.
@group(1) @binding(2) var scene_depth: texture_depth_2d;
// Per cascade (a layer each), every mip: sideways x, height, sideways z, foam.
@group(1) @binding(3) var cascade_disp: texture_2d_array<f32>;
// Per cascade: the height's slope along x and z, the sideways shift's stretch along x and z.
@group(1) @binding(4) var cascade_deriv: texture_2d_array<f32>;
@group(1) @binding(5) var cascade_sampler: sampler;

// Texels a side of a cascade, and its last mip.
const CASCADE_SIZE: f32 = 256.0;
const LAST_MIP: f32 = 8.0;
// The longest wavelength of the slope table, metres (`ocean_spectrum::SLOPE_LONGEST`).
const SLOPE_LONGEST: f32 = 512.0;
// A mip as wide as a pixel's reach keeps waves longer than about this many reaches; the slopes
// of those shorter are the roughness's.
const LOST_AT: f32 = 3.0;
// Within this many pixels of the horizon the sea gives way to the sky drawn just over it.
const HORIZON_BLEND: f32 = 3.0;
// How much each cascade's folds foam: the swell's and the chop's; the ripples' none.
const CASCADE_FOAM: vec3<f32> = vec3<f32>(1.0, 1.0, 0.0);

// Ice under the sea seen through it (ADR 0049): the sea mask's value where the nearest surface
// is ice (pbr.wgsl's SEA_MASK_ICE, 0.25); how much of the light each channel loses a metre
// on its way down to it and back up the view through the water (linear rgb, per metre: red
// first, so the ice shows pale turquoise near the surface and fades to the sea's blue deeper);
// the ice's albedo under the sea; and how much nearer than round her the foam hugs it (a
// growler is washed by the swell, not ringed).
const SEA_ICE_FROM: f32 = 0.125;
const SEA_ICE_DOWN: vec3<f32> = vec3<f32>(0.6, 0.16, 0.12);
const SEA_ICE_SEEN: vec3<f32> = vec3<f32>(0.9, 0.3, 0.24);
const SEA_ICE_ALBEDO: vec3<f32> = vec3<f32>(0.45, 0.62, 0.66);
const SEA_ICE_HUG: f32 = 0.45;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Where this water rests, before the waves carry it round their orbits: the cascades are
    // read there, and the foam rides the water.
    @location(1) rest: vec2<f32>,
};

// Where cascade `c` is read for rest position `xz`: its texel `i` holds the sea at `i` texels
// from the origin, so its middle is half a texel on.
fn cascade_uv(xz: vec2<f32>, c: u32) -> vec2<f32> {
    return xz * ocean.cascades[c].z + vec2<f32>(0.5 / CASCADE_SIZE);
}

// The mip of cascade `c` whose texel is `foot` metres wide.
fn cascade_mip(foot: f32, c: u32) -> f32 {
    return clamp(log2(max(foot, 1e-6) / ocean.cascades[c].y), 0.0, LAST_MIP);
}

// The variance of the slopes of every wave shorter than `lambda` metres (both ways summed).
fn slope_variance_under(lambda: f32) -> f32 {
    let j = clamp(2.0 * log2(SLOPE_LONGEST / max(lambda, 1e-4)), 0.0, 31.0);
    let a = u32(floor(j));
    let b = min(a + 1u, 31u);
    return mix(ocean.slopes[a / 4u][a % 4u], ocean.slopes[b / 4u][b % 4u], fract(j));
}

@vertex
fn vs(@location(0) local: vec2<f32>) -> VsOut {
    let cam = g.camera_pos.xyz;
    // Snap the grid's centre to 1 m so far vertices do not swim as the camera moves.
    let centre = floor(cam.xz);
    let xz = centre + local;
    let dist = length(local);
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, dist);
    var pos = vec3<f32>(xz.x, ocean.params.x, xz.y);
    if (fade > 0.0) {
        // The polar grid's cells grow about 3.5% of their distance: each cascade read at the
        // mip as wide as a cell (`drawing::swell::Swell::shares` takes the same share).
        let foot = 0.04 * dist + 0.1;
        var d = vec3<f32>(0.0);
        for (var c = 0u; c < 3u; c = c + 1u) {
            d += textureSampleLevel(cascade_disp, cascade_sampler, cascade_uv(xz, c), i32(c), cascade_mip(foot, c)).xyz;
        }
        pos += d * fade;
    }
    var o: VsOut;
    o.world = pos;
    o.rest = xz;
    o.clip = g.view_proj * vec4<f32>(pos, 1.0);
    return o;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // How far a pixel reaches on the water, its longest way: taken while every pixel of the
    // quad is still running. At a grazing view it runs away from the eye: a wave running
    // across the view is filtered as much as one running along it, else its crests,
    // unfiltered, would draw the sun's and the sky's glitter out into streaks to the horizon.
    let foot = max(length(dpdx(i.rest)), length(dpdy(i.rest)));
    // Not over her inside. A room probe's capture is not masked (its mask is not bound
    // here): a probe below her waterline mirrors the sea's surface across the room.
    // Not where the sea in front of it lies in no dry box (`in_dry_box`): a deckhouse gone under
    // is under the sea.
    // Ice behind (SEA_ICE_FROM up to the half): seen through the water.
    var mask = 0.0;
    if (!capturing()) {
        mask = textureLoad(sea_mask, vec2<i32>(i.clip.xy), 0).r;
    }
    if (mask > 0.5 && in_dry_box(i.world)) {
        discard;
    }
    let ice_behind = mask > SEA_ICE_FROM && mask < 0.5;
    let t = g.camera_pos.w;
    let to_eye = g.camera_pos.xyz - i.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, length(i.world.xz - g.camera_pos.xz));

    // What stands in the sea behind this pixel (her hull, a swimmer, the berg), as metres of
    // water the view crosses before it; nothing (far) where only the sky is behind. A probe's
    // capture has none: the copy is the frame's.
    var behind = 1e4;
    var behind_at = i.world;
    if (!capturing()) {
        let z = textureLoad(scene_depth, vec2<i32>(i.clip.xy), 0);
        if (z > 0.0) {
            let ndc = vec2<f32>(i.clip.x * g.screen.z * 2.0 - 1.0, 1.0 - i.clip.y * g.screen.w * 2.0);
            let h = g.inv_view_proj * vec4<f32>(ndc, z, 1.0);
            behind_at = h.xyz / h.w;
            behind = max(distance(g.camera_pos.xyz, behind_at) - dist, 0.0);
        }
    }
    // Hugging it: a band of foam within a metre or so, its reach breathing with the swell,
    // and choppier water a few metres out where the sea slaps against it.
    let breath = (1.0 + 0.3 * sin(t * 1.7 + dot(i.rest, vec2<f32>(0.9, 0.6))))
        * select(1.0, SEA_ICE_HUG, ice_behind);
    let hug = 1.0 - smoothstep(0.35 * breath, 1.5 * breath, behind);
    // Round her waterline, from her plan (ADR 0048): seen from every side, wider and whiter as
    // she pushes into the sea, over her where it closes on her.
    let skirt = hull_skirt(i.world, t);
    let near = max(1.0 - smoothstep(1.0, 5.0, behind), skirt.churn);
    let chop = 1.0 + 1.5 * near;

    // The cascades at this pixel, each from the mip as wide as its reach: the slopes, the
    // stretch of the choppy shift, and the foam where it folds. The ripples are choppier
    // where the sea slaps against her.
    var slope = vec2<f32>(0.0);
    var stretch = vec2<f32>(0.0);
    var folds = 0.0;
    let foams = CASCADE_FOAM;
    for (var c = 0u; c < 3u; c = c + 1u) {
        let uv = cascade_uv(i.rest, c);
        let lod = cascade_mip(foot, c);
        let d = textureSampleLevel(cascade_deriv, cascade_sampler, uv, i32(c), lod);
        let f = textureSampleLevel(cascade_disp, cascade_sampler, uv, i32(c), lod).w;
        slope += d.xy * select(1.0, chop, c == 2u);
        stretch += d.zw;
        folds += f * foams[c];
    }
    slope *= fade;
    stretch *= fade;
    // The normal of the shifted surface: the slopes over how much the shift stretched it.
    let squeeze = max(vec2<f32>(1.0) + stretch, vec2<f32>(0.2));
    let n = normalize(vec3<f32>(-slope.x / squeeze.x, 1.0, -slope.y / squeeze.y));

    // Its roughness: its own (the ripples finer than the last cascade), and every slope too
    // fine for the pixel, or faded out far off (GGX alpha squared taken as the variance of the
    // slopes, as for Beckmann). About half the slopes lost near the eye are the ripples'.
    let all_slopes = ocean.slopes[0].x;
    let cut = slope_variance_under(LOST_AT * foot);
    var lost = cut + (1.0 - fade * fade) * (all_slopes - cut);
    lost *= 1.0 + 0.5 * (chop * chop - 1.0);
    let alpha2 = ocean.params.w * ocean.params.w + lost;
    let alpha = sqrt(alpha2);

    let l = normalize(g.sun_dir.xyz);
    let nv = max(dot(n, v), 1e-3);
    let nl = max(dot(n, l), 0.0);
    // The sky in it. A ray reflected under the horizon meets the next wave and sees the sky
    // over it (mirrored). The slopes too fine to draw spread the reflected rays about alpha
    // wide, and those under the horizon are shadowed by the waves: the rest lean that much
    // off it, so the bright band low in the sky is averaged with the sky above instead of
    // glaring. The facets seen face the eye by as much, which takes the edge off grazing
    // views' Fresnel; a rough surface's tops out lower too (Lagarde's rough Schlick, F0 0.02).
    var r = reflect(-v, n);
    r.y = sqrt(r.y * r.y + 0.25 * alpha2);
    let nv_seen = min(sqrt(nv * nv + 0.25 * alpha2), 1.0);
    let fresnel = 0.02 + (max(1.0 - alpha, 0.02) - 0.02) * pow(1.0 - nv_seen, 5.0);
    let reflection = sky_with_clouds_rough(normalize(r), alpha);

    // Light leaving the water from under its surface: the deep colour lit by the sky and the
    // sun, turning towards the scatter colour as the view grazes (its light comes from nearer
    // the surface, through more of the water's fine matter) and over anything a metre or two
    // behind the sea, which throws the light back.
    let sun_up = max(l.y, 0.0);
    let sky_irr = sh_irradiance(vec3<f32>(0.0, 1.0, 0.0));
    let turbid = 0.2 * (1.0 - nv) * (1.0 - nv) + 0.3 * exp(-behind / 3.0);
    let tint = mix(ocean.deep.rgb, ocean.shallow.rgb * 0.3, turbid);
    var body_sun = tint * g.sun_color.rgb * (sun_up * 0.47 / PI);
    var body = tint * sky_irr / PI;
    // Light through the thin top of a wave (HDRP's scattering colour): a crest standing over
    // the mean level glows in the scatter colour, the more the higher it stands against the
    // sea's height and the more edge-on it is seen; most when the eye looks towards the sun
    // (forward scattering), a little from the sky all round.
    let height = i.world.y - ocean.params.x;
    let crest = smoothstep(0.0, 0.6 * max(ocean.wind.z, 0.05), height) * (0.5 + 0.5 * (1.0 - nv));
    let forward = pow(max(dot(v, -l), 0.0), 4.0) * smoothstep(0.0, 0.1, l.y);
    let through = crest * ocean.wind.w;
    body_sun += ocean.shallow.rgb * g.sun_color.rgb * ((forward * 0.1 + sun_up * 0.01) * through);
    body += ocean.shallow.rgb * sky_irr / PI * (0.15 * through) + body_sun;
    // Ice under the surface: lit by the sun and the sky through the water above it, seen back
    // up through the water before it, the sea's own light filling in what the water hides.
    if (ice_behind) {
        let down = exp(-SEA_ICE_DOWN * max(ocean.params.x - behind_at.y, 0.0));
        let seen = exp(-SEA_ICE_SEEN * behind);
        let ice_sun = SEA_ICE_ALBEDO * g.sun_color.rgb * (sun_up * 0.9 / PI) * down;
        let ice_sky = SEA_ICE_ALBEDO * sky_irr / PI * down;
        body = body * (1.0 - seen) + (ice_sun + ice_sky) * seen;
        body_sun = body_sun * (1.0 - seen) + ice_sun * seen;
    }

    // The sun's glitter: GGX over the same roughness (never finer than the sun's disc), with
    // Smith's height-correlated masking.
    let a2_sun = alpha2 + g.sun_dir.w * g.sun_dir.w;
    let hv = normalize(v + l);
    let nh = max(dot(n, hv), 0.0);
    let dd = nh * nh * (a2_sun - 1.0) + 1.0;
    let ggx = a2_sun / (PI * dd * dd);
    let vis = 0.5 / (nl * sqrt(nv * nv * (1.0 - a2_sun) + a2_sun) + nv * sqrt(nl * nl * (1.0 - a2_sun) + a2_sun) + 1e-5);
    let f_sun = 0.02 + 0.98 * pow(1.0 - max(dot(v, hv), 0.0), 5.0);
    let spec = g.sun_color.rgb * ggx * vis * f_sun * nl;

    var col = mix(body, reflection, fresnel) + spec;
    // In a cloud's shadow the sun's share of the sea dims: its glitter, and its light in the water
    // (the body's all but its ambient).
    let shade = 1.0 - cloud_sun_shadow(i.world);
    col -= (spec + body_sun * (1.0 - fresnel)) * shade;
    // A lit ship's long glow (ADR 0042): its light in the water and its glitter on it.
    if (glow_on()) {
        col += sea_glow(i.world, n, v, alpha, tint, fresnel);
    }

    // Foam lying on the sea in patches: pale water under it, and its surface foam.
    let lying = patch_foam(i.rest);
    // Foam where the waves fold (the cascades' Jacobian, kept a while as it fades): whitecaps
    // in clumps where the wave groups run steepest, and the lace they leave behind.
    let breaking = clamp(folds, 0.0, 1.0) * ocean.shallow.w;
    let pale = ocean.shallow.rgb * (sky_irr / PI + g.sun_color.rgb * sun_up * 0.3) * 2.0 + body * 0.5;
    col = mix(col, pale, max(max(lying.y, breaking * 0.5), skirt.churn * SKIRT_PALE) * 0.6);
    // The foam itself, white and matte, where any of them lies, and hugging what stands in the
    // sea and her waterline.
    let cover = max(max(max(breaking, lying.x), hug), skirt.cover);
    if (cover > 0.002) {
        var foam = 0.0;
        if (skirt.cover > 0.002) {
            // Streaming out from her: the pattern carried along her flow, two phases half a
            // period apart, each faded out as it starts again, so it never stretches.
            let phase = fract(t / SKIRT_FLOW_PERIOD);
            let a = foam_at(i.rest - skirt.flow * (phase * SKIRT_FLOW_PERIOD), t, cover, foot);
            let later = fract(phase + 0.5);
            let b = foam_at(i.rest - skirt.flow * (later * SKIRT_FLOW_PERIOD) + vec2<f32>(7.3, 1.9), t, cover, foot);
            foam = mix(a, b, abs(2.0 * phase - 1.0));
        } else {
            foam = foam_at(i.rest, t, cover, foot);
        }
        col = mix(col, 0.85 * (sky_irr + g.sun_color.rgb * nl) / PI, foam);
    }

    col = apply_fog(col, i.world);
    // The last pixels under the horizon give way to the sky drawn just over it, so the two
    // meet without a seam (that far off, the sea is the sky's mirror anyway).
    if (v.y >= 0.0) {
        let blend = 1.0 - smoothstep(0.0, HORIZON_BLEND * 1.4 * g.screen.w, v.y);
        if (blend > 0.0) {
            col = mix(col, sky_radiance(normalize(vec3<f32>(-v.x, 0.0, -v.z))), blend);
        }
    }
    return hdr_out(col);
}

// The long glow's light in the water and its glitter on it, as shares of what they are.
const SEA_GLOW_BODY: f32 = 1.0;
const SEA_GLOW_GLINT: f32 = 0.7;

// What the sea at `p` sends the eye (along `v`) of a lit ship's long glow (ADR 0042): its light
// falling into the water and coming back out in the water's colour (`tint`), past the surface's
// Fresnel; and its glitter, GGX over the sea's roughness `alpha` from the point of the line
// nearest the mirrored ray (Karis's tube light), the lobe widened by the line's reach and then
// by its length as the water sees it, each normalised by as much. The glitter is a streak down
// the water under each stretch of her, as long as the waves are rough.
fn sea_glow(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, alpha: f32, tint: vec3<f32>, fresnel: f32) -> vec3<f32> {
    let to_near = glow_nearest(p) - p;
    let falling = glow_fluence(p) * max(dot(n, normalize(to_near + vec3<f32>(0.0, 1e-4, 0.0))), 0.0);
    let body = tint * falling * ((1.0 - fresnel) / PI) * SEA_GLOW_BODY;

    let a = air.glow_from.xyz - p;
    let ab = air.glow_to.xyz - air.glow_from.xyz;
    let len = max(length(ab), 1e-3);
    let r = reflect(-v, n);
    let r_ab = dot(r, ab);
    let t = clamp((dot(r, a) * r_ab - dot(a, ab)) / max(dot(ab, ab) - r_ab * r_ab, 1e-6), 0.0, 1.0);
    let to_l = a + ab * t;
    let d2 = max(dot(to_l, to_l), 1e-4);
    let dist = sqrt(d2);
    let l = to_l / dist;
    let nl = dot(n, l);
    if (nl <= 0.0) { return body; }
    let nv = max(dot(n, v), 1e-3);
    let h = normalize(v + l);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a_near = min(alpha + air.glow_from.w / (2.0 * dist), 1.0);
    let across = dot(ab / len, l);
    let seen = len * sqrt(max(1.0 - across * across, 0.0));
    let a_long = min(a_near + seen / (2.0 * dist), 1.0);
    let norm = (alpha / a_near) * (alpha / a_near) * (a_near / a_long);
    let a2 = a_near * a_near;
    let dd = nh * nh * (a2 - 1.0) + 1.0;
    let ggx = a2 / (PI * dd * dd);
    let s2 = alpha * alpha;
    let vis = 0.5 / (nl * sqrt(nv * nv * (1.0 - s2) + s2) + nv * sqrt(nl * nl * (1.0 - s2) + s2) + 1e-5);
    let f = 0.02 + 0.98 * pow(1.0 - vh, 5.0);
    let candela = air.glow_light.rgb * len;
    return body + candela * (ggx * norm * vis * f * nl / d2 * SEA_GLOW_GLINT);
}

// The foam round her waterline (ADR 0048), from her plan in the frame's `sea_contact`:
// - at rest a ragged band of lace SKIRT_WIDTH out from her side, SKIRT_REST of a sheet;
// - where she pushes into the sea (settling, heeling, trimming or drifting into it there; or
//   rising out of it, the water pouring off her, by RISE_SHARE) it churns, `1 - e^(-push /
//   CHURN_SPEED)` (a Titanic settles at 0.01 m/s mid-sinking, 0.04 just after the hit and
//   0.3–0.7 as she plunges: about a third, nine tenths and all of it): it widens toward
//   SKIRT_MOST and whitens to a sheet, the water under it pale with air (SKIRT_PALE), and
//   streams out from her at SKIRT_FLOW m/s;
// - over her, where the sea has closed on her deck, it boils for OVER_REACH metres deep (more
//   as she churns), most where the sea crosses her sheer;
// - none where she stands clear over the sea (her keel lifted out of it).
const SKIRT_WIDTH: f32 = 2.2;
const SKIRT_MOST: f32 = 10.0;
const SKIRT_REST: f32 = 0.5;
const SKIRT_RAGGED: f32 = 0.45;
const CHURN_SPEED: f32 = 0.02;
const RISE_SHARE: f32 = 0.5;
const SKIRT_PALE: f32 = 0.8;
const SKIRT_FLOW: f32 = 0.5;
const SKIRT_FLOW_PERIOD: f32 = 4.0;
const OVER_REACH: f32 = 1.5;
const CROSSING: f32 = 0.6;

struct Skirt {
    // How much foam lies (0…1), the way it streams (world xz, m/s), how hard the sea churns
    // there (0…1).
    cover: f32,
    flow: vec2<f32>,
    churn: f32,
};

fn hull_skirt(p: vec3<f32>, t: f32) -> Skirt {
    var s = Skirt(0.0, vec2<f32>(0.0), 0.0);
    if (!hull_given() || capturing()) { return s; }
    let q = hull_local(p);
    let ends = sea_contact.ends;
    let dx = max(ends.x - q.x, q.x - ends.y);
    if (dx > SKIRT_MOST) { return s; }
    let section = hull_section(q.x);
    let dz = abs(q.z) - section.x;
    if (dz > SKIRT_MOST) { return s; }
    // How far out from her side (or her ends) the sea is; under 0 within her lines.
    let d = length(max(vec2<f32>(dx, dz), vec2<f32>(0.0))) + min(max(dx, dz), 0.0);
    // Outward from her there (the way her lines' distance grows), in the world.
    let mid = 0.5 * (ends.x + ends.y);
    let way = vec2<f32>(select(-1.0, 1.0, q.x >= mid), select(-1.0, 1.0, q.z >= 0.0));
    let e = max(vec2<f32>(dx, dz), vec2<f32>(0.0));
    var out_local = vec3<f32>(0.0, 0.0, way.y);
    if (length(e) > 1e-3) {
        let n = e / length(e);
        out_local = vec3<f32>(way.x * n.x, 0.0, way.y * n.y);
    } else if (dx > dz) {
        out_local = vec3<f32>(way.x, 0.0, 0.0);
    }
    let out_w = hull_to_world_dir(out_local).xz;
    let outward = out_w / max(length(out_w), 1e-4);
    // How hard she pushes into the sea here.
    let v = hull_velocity(p);
    let push = max(-v.y, 0.0) + RISE_SHARE * max(v.y, 0.0) + max(dot(v.xz, outward), 0.0);
    let churn = 1.0 - exp(-push / CHURN_SPEED);
    // The band, ragged along her and slowly breathing.
    let rag = contact_noise(q.x * 0.21 + 0.05 * t) * 0.6 + contact_noise(q.x * 0.9 - 0.11 * t + 31.0) * 0.4;
    let width = mix(SKIRT_WIDTH, SKIRT_MOST, churn) * (1.0 - SKIRT_RAGGED + 2.0 * SKIRT_RAGGED * rag);
    var band = 1.0 - smoothstep(0.0, width, max(d, 0.0));
    // Where her sheer is under the sea (it closes over her deck), and where her keel is out of it.
    let over = q.y - section.y;
    let drowned = 1.0 - smoothstep(0.0, OVER_REACH * (1.0 + 2.0 * churn), over);
    let lifted = 1.0 - smoothstep(0.0, 1.0, section.z - q.y);
    band *= drowned * lifted;
    let crossing = exp(-over * over) * churn * CROSSING;
    s.cover = clamp(band * (mix(SKIRT_REST, 1.0, churn) + crossing), 0.0, 1.0);
    s.flow = outward * (SKIRT_FLOW * (0.3 + 0.7 * churn)) * band;
    s.churn = churn * band;
    return s;
}

// A lying patch's corners rounded off: the power of its superellipse (2 an ellipse).
const PATCH_ROUND: f32 = 3.0;
// How far in from its rim a lying patch fades in, as a share of its reach.
const PATCH_FADE: f32 = 0.45;

// How strong the lying foam is at a point of the sea: surface (x) and deep (y).
fn patch_foam(p: vec2<f32>) -> vec2<f32> {
    var out = vec2<f32>(0.0);
    let count = u32(ocean.patch_count.x);
    for (var k = 0u; k < count; k = k + 1u) {
        let f = ocean.patches[k];
        let along = f.middle_along.zw;
        let across = vec2<f32>(-along.y, along.x);
        let d = p - f.middle_along.xy;
        let local = abs(vec2<f32>(dot(d, across), dot(d, along)));
        let half = max(f.size_strength.xy * 0.5, vec2<f32>(0.05));
        // Its shape: a rounded box, no corners (a superellipse of PATCH_ROUND, 1 at its
        // rectangle's edges), so a splash's round lies round and a stretch along a gash lies
        // long. Its rim wanders with the water, in and out by a fifth of its reach, and the
        // fade runs over PATCH_FADE of it inside that.
        let q = local / half;
        let r = pow(pow(q.x, PATCH_ROUND) + pow(q.y, PATCH_ROUND) + 1e-6, 1.0 / PATCH_ROUND);
        let rag = value_noise(p * 0.9 + f.middle_along.xy) * 0.6
            + value_noise(p * 2.3 + vec2<f32>(5.2, 1.3)) * 0.4;
        let reach = 0.8 + 0.2 * rag;
        let inside = 1.0 - smoothstep(reach - PATCH_FADE, reach, r);
        out = max(out, f.size_strength.zw * inside);
    }
    return out;
}

// A detail too fine for a pixel `span` of its own size wide fades into its mean: whole under a
// tenth, gone by a quarter.
fn detail_lod(span: f32) -> f32 {
    return 1.0 - smoothstep(0.1, 0.25, span);
}

// A fixed hash of a lattice point: the same sea every run.
fn foam_hash(c: vec2<i32>) -> u32 {
    var h = bitcast<u32>(c.x) * 0x8da6b343u + bitcast<u32>(c.y) * 0xd8163841u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn foam_hash01(c: vec2<i32>) -> f32 {
    return f32(foam_hash(c) >> 8u) * (1.0 / 16777216.0);
}

// Smooth value noise, 0…1, one lattice cell a unit.
fn value_noise(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = foam_hash01(c);
    let b = foam_hash01(c + vec2<i32>(1, 0));
    let e = foam_hash01(c + vec2<i32>(0, 1));
    let h = foam_hash01(c + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(e, h, u.x), u.y);
}

// The holes burst bubbles leave in foam at `p` (a bubble to each unit cell, somewhere in it):
// 1 in a hole, 0 between. They grow with `age` (0…1).
fn bubble_holes(p: vec2<f32>, age: f32) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    var hole = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let h = foam_hash(c + vec2<i32>(x, y));
            let at = vec2<f32>(f32(x), f32(y)) + 0.1
                + 0.8 * vec2<f32>(f32(h & 0xffu), f32((h >> 8u) & 0xffu)) / 255.0;
            let size = (0.12 + 0.3 * age) * (0.4 + 0.6 * f32(h >> 24u) / 255.0);
            hole = max(hole, 1.0 - smoothstep(size * 0.6, size, length(f - at)));
        }
    }
    return hole;
}

// How much foam shows at rest position `p` where `cover` (0…1) of it lies. Fresh foam (1)
// is a sheet; as it ages towards 0 it thins into patches and lace, its bubbles bursting into
// holes: its age is a threshold over a pattern of value noise drifting with the wind and
// churned by a slow warp. `foot` is a pixel's reach on the water: detail finer than that gives
// way to its mean, and the edges soften, so far foam is a smooth haze of the same cover.
fn foam_at(p: vec2<f32>, t: f32, cover: f32, foot: f32) -> f32 {
    let wind = ocean.wind.xy;
    let q = p - wind * (0.4 * t);
    let swirl = value_noise(q * 0.23 + vec2<f32>(0.0, 0.05 * t)) * 6.2831;
    let r = q + vec2<f32>(cos(swirl), sin(swirl)) * 0.9;
    let coarse = detail_lod(foot * 0.8);
    let fine = detail_lod(foot * 2.7);
    var pattern = mix(0.5, value_noise(r * 0.8), coarse) * 0.62
        + mix(0.5, value_noise(r * 2.7 + vec2<f32>(17.3, 5.1)), fine) * 0.38;
    // Bubbles, about 25 cm apart: seen near only.
    let bubbly = detail_lod(foot * 4.0);
    if (bubbly > 0.0) {
        pattern -= bubble_holes(r * 4.0, 1.0 - cover) * 0.3 * bubbly;
    }
    let edge = 0.03 + 0.25 * (1.0 - fine);
    let threshold = 0.8 - 0.62 * cover;
    return smoothstep(threshold - edge, threshold + edge, pattern) * smoothstep(0.0, 0.1, cover);
}
