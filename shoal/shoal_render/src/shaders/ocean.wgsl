// The open sea (ADR 0033, 0167): FFT cascades and the wakes on them, seen into and mirroring.

#import common
#import lights
#import motion
#import screen
#import sea_contact
#import sea_wash
#import shadows

// middle_along: middle (world xz), along (unit); size_strength: across, along, surface, deep.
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
    patches: array<FoamPatchU, 64>,
    patch_count: vec4<f32>, // x how many, y how many rings
    dry_boxes: array<DryBoxU, 40>,
    dry_box_count: vec4<f32>,  // x how many; none: LAYER_NO_SEA holds it off wherever nearest
    rings: array<vec4<f32>, 8>,    // xy where (world xz), z seconds since, w metres high
};

fn held_in_box(p: vec3<f32>) -> bool {
    let n = u32(ocean.dry_box_count.x);
    for (var k = 0u; k < n; k = k + 1u) {
        let q = (ocean.dry_boxes[k].to_local * vec4<f32>(p, 1.0)).xyz;
        if (all(abs(q) <= ocean.dry_boxes[k].half.xyz)) { return true; }
    }
    return false;
}

// Where LAYER_NO_SEA may hold the sea off (anywhere when there are no boxes).
fn in_dry_box(p: vec3<f32>) -> bool {
    return u32(ocean.dry_box_count.x) == 0u || held_in_box(p);
}

// Seen from under it by an eye in her (only there may it sink: `over_sea`): her inside (ADR 0250).
fn under_her_deck(p: vec3<f32>) -> bool {
    let eye = g.camera_pos.xyz;
    return eye.y < p.y && held_in_box(eye) && held_in_box(p);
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
// The frame before the sea: what is seen through it and mirrored in it.
@group(1) @binding(6) var scene_color: texture_2d<f32>;
@group(1) @binding(7) var edge_sampler: sampler;
// How late each texel of foam thins away (`sea_foam::lace`).
@group(1) @binding(10) var foam_picture: texture_2d<f32>;
// The froth near the eye: x how late it tears, y how open it lies, zw how it climbs.
@group(1) @binding(11) var foam_froth: texture_2d<f32>;
// `cascade_disp` as it was the frame before.
@group(1) @binding(12) var cascade_was: texture_2d_array<f32>;

const CASCADE_SIZE: f32 = 256.0;
const LAST_MIP: f32 = 8.0;
// The slope table's longest wavelength, metres (`ocean_spectrum::SLOPE_LONGEST`).
const SLOPE_LONGEST: f32 = 512.0;
// A mip a pixel's reach wide keeps waves over about this many reaches; shorter go to roughness.
const LOST_AT: f32 = 3.0;
// Of a low look's long reach, what is lost to roughness: waves across it are still drawn.
const CROSSING_KEPT: f32 = 0.65;
// TAA takes a third of what waves under `LEANS_UNDER` pixels show, so they lean this much more.
const LEANS_MORE: f32 = 0.7;
const LEANS_UNDER: f32 = 5.0;
// Within this many pixels of the horizon the sea gives way to the sky drawn just over it.
const HORIZON_BLEND: f32 = 3.0;
// And from this far off: a near wave taller than the eye had a line of sky ruled across it.
const HORIZON_FROM: vec2<f32> = vec2<f32>(60.0, 250.0);
// The sea's `foam` with which its caps are whole.
const CAPS_WHOLE: f32 = 0.7;

// Lost a metre of the way down and of the way back to the eye; how soon its own colour veils.
const SEA_DOWN: vec3<f32> = vec3<f32>(0.38, 0.10, 0.085);
const SEA_SEEN: vec3<f32> = vec3<f32>(0.52, 0.16, 0.13);
const SEA_VEIL: f32 = 0.30;
const SEA_IOR: f32 = 1.333;
// The bent view is followed this far under the face, metres.
const BEND_REACH: f32 = 3.0;
const MIRROR_STEPS: u32 = 48u;
// A film's look goes on past a head before it, by such shares of the screen: up, then aside.
const HEAD_STEP: f32 = 0.004;
const HEAD_STEPS: i32 = 48;
const HEAD_ROUNDS: i32 = 4;
const HEAD_ASIDE: f32 = 0.003;
// How thick a thing under 5 m from the eye is taken for, a share of that: a flower, not a pillar.
const MIRROR_CLOSE: f32 = 0.06;
// Share of the slopes lost to the pixel that its one mirrored ray is thrown by; a film throws more.
const MIRROR_THROWN: f32 = 0.55;
const FILMED_RAYS: u32 = 4u;
// So much higher than the picture's top, of its distance, it surely goes on, and may no longer.
const PAST_TOP: vec2<f32> = vec2<f32>(0.06, 0.30);
const PAST_SIDE: vec2<f32> = vec2<f32>(0.10, 0.40);
// Her side where the screen does not show it: dark paint.
const HULL_PAINT: f32 = 0.06;
// Radians the sky is blurred by in the sea, at least: facet by facet its clouds break into flecks.
const SKY_BLURRED: f32 = 0.3;
// How soon a facet turned from the eye looks as one that faces it, and by how much at most.
const TURNED: vec2<f32> = vec2<f32>(3.0, 0.22);
// The square of the least that what is seen of the sea faces the eye by.
const FACES_LEAST: f32 = 0.02;
// How far the ripples swell and die with the gusts, and how fast those run down the wind (m/s).
const GUSTS: vec2<f32> = vec2<f32>(0.6, 1.15);
const FILMED_GUSTS: vec2<f32> = vec2<f32>(0.62, 1.35);
const GUSTS_GO: f32 = 4.0;
// And how much of that the waves of a metre or so feel.
const GUSTS_LIFT: f32 = 0.6;
// How squeezed a long wave's crest begins to fall, and is all white.
const CAP_FOLDS: vec2<f32> = vec2<f32>(0.73, 0.61);
const FILMED_FOLDS: vec2<f32> = vec2<f32>(0.89, 0.815);
// How much sooner its front falls than its back, by their slope, and how far it is torn into bars.
const CAP_FRONT: f32 = 0.9;
const CAP_BARS: f32 = 0.16;
// A pixel's metres the near ripples fade out over in a film, and those of a match.
const FINE_NEAR: vec2<f32> = vec2<f32>(0.003, 0.014);
const FINE_FADES: vec2<f32> = vec2<f32>(0.012, 0.06);
// By the eye a third sheet, how small, how far that and the second lean, by a pixel's metres.
const FINEST_SMALL: f32 = 24.0;
const FINEST_LEANS: f32 = 0.8;
const FINEST_NEAR: vec2<f32> = vec2<f32>(0.0012, 0.004);
// How many pixels wide a ripple is that she is mirrored by: by finer ones she was in crumbs.
const MIRROR_WIDE: f32 = 4.0;
// Finer ones spread it up and down: how far apart its looks are, of their lean, and how they fade.
const SPREAD_STEP: f32 = 0.5;
const SPREAD_FADES: f32 = 0.12;
// Aside too, by the sine of the look's height, and near what is mirrored (metres) by no less.
const SPREAD_ASIDE: f32 = 1.5;
const SPREAD_FLAT: f32 = 0.5;
const SPREAD_BY: vec2<f32> = vec2<f32>(10.0, 40.0);
// The least variance of their lean: by the eye hardly any is left out, and she ended in a cut.
const SPREAD_LEAST: f32 = 0.012;
// How much farther than her worked-out side the picture may show a surface, and it still be hers.
const LINES_OFF: f32 = 1.25;
// And how much steeper in beaten water, by a gust's measure.
const STIRRED: f32 = 1.6;
// How much more of a night sky it gives back, face on and edge on: without, it was black.
const STARLIT: vec2<f32> = vec2<f32>(0.015, 0.24);
// And the variance of the slopes between them.
const FINE_ROUGH: f32 = 0.00008;
// Of its roughness, what spreads the sun on each ripple: by all of it, the faces were grey foil.
const SUN_KEEN: f32 = 0.15;
// The cover of the lace a broken crest leaves behind it in a film, and the most in a match.
const CAP_LEAVES: f32 = 0.42;
const CAP_LEAVES_MOST: f32 = 0.9;
// How soft the edge of its oldest is, how much of it is seen, and the film between its strands.
const WORN_EDGE: f32 = 0.55;
const WORN_LEAST: f32 = 0.5;
const WORN_FILM: f32 = 0.35;
// How pale the air it leaves makes the water, and the first cascade's mip that is spread by.
const CAP_AIRS: f32 = 0.5;
const CAP_AIRS_WIDE: f32 = 1.0;
// Of the long swell's height, what is thin: its back lets no light through.
const SWELL_THIN: f32 = 0.35;
// The sun's sparks: the least cell (m), a cell's pixels, and how much of the glitter they are.
const SPARK_CELL: f32 = 0.012;
const SPARK_FEET: f32 = 2.4;
// A pixel's metres under which none is drawn, and all are: nearer, they were white sequins.
const SPARK_NEAR: vec2<f32> = vec2<f32>(0.004, 0.010);
const SPARK_PARTS: f32 = 0.75;
// Share of the time one is lit, at least and at most, and the shine it is a quarter of the most at.
const SPARK_LEAST: f32 = 0.0015;
const SPARK_MOST: f32 = 0.5;
// Rarer than this they are dimmer too: as bright, they were dust on dark water.
const SPARK_DIMS: f32 = 0.04;
const SPARK_HALF: f32 = 14.0;
// Times a second one turns to the sun and away, slowest and fastest.
const SPARK_TURNS: vec2<f32> = vec2<f32>(0.5, 1.6);
// Half its length and breadth in cells, and its mean over its cell: pi/3 of their product.
const SPARK_SLIVER: vec2<f32> = vec2<f32>(0.48, 0.25);
const SPARK_ROUND: f32 = 0.1257;
// A film's key is no moon: this share of the glitter it would lay on the sea.
const FILMED_GLITTER: f32 = 0.008;
// Of a lamp's light the sea gives back, in a film: near it, what goes in comes back spread thin.
const FILMED_LAMPED: f32 = 0.22;
// And what lies in a film's night sea is lost this soon: foam behind a wave was teal through it.
const FILMED_VEIL: f32 = 4.0;
// The most her lights are drawn over their mean along her, where they crowd.
const PORTS_MOST: f32 = 5.0;
// A thin broken line where the face meets what stands in it, metres.
const CONTACT_LINE: f32 = 0.16;
// Metres off her plates the sea thins over, by the mean of its rags.
const JOINS_HER: f32 = 0.14;
// How white the sea is churned at her foot, and metres off her by the mean.
const CHURNED: f32 = 0.95;
const CHURNED_WIDE: f32 = 0.9;
const FAR_FROM_HER: f32 = 1000.0;
const CONTACT_FOAM: f32 = 0.4;
// Metres of wash about what stands in the sea: ice, a boat, wreckage.
const WASH: f32 = 2.8;
const WASH_FOAM: f32 = 0.8;
// The sea's significant heights (m) up to which it hardly slaps at it, and from which all it can.
const WASH_NONE: f32 = 0.1;
const WASH_WHOLE: f32 = 0.55;
// The texels a side of the foam's picture.
const LACE_TEXELS: f32 = 1024.0;
const FOAM_ALBEDO: f32 = 0.72;
// tools/make_sea_froth.py's: the steepest its picture tells.
const FROTH_STEEPEST: f32 = 2.0;
// How much of its bubbles' slopes is lit.
const FROTH_HIGH: f32 = 0.6;
// Metres its bubbles stand by how open they lie, and the most the ray looks for them over the mean.
const FROTH_STANDS: f32 = 0.016;
const FROTH_MOST: f32 = 0.012;
// The ray's stride on the water (m), its most steps, how much longer than wide a pixel reads them.
const FROTH_STRIDE: f32 = 0.004;
const FROTH_STEPS: f32 = 14.0;
const FROTH_LONGEST: f32 = 1.6;
// By a pixel's metres their height falls: what is left, and of that to lace; how thick a heap is.
const FROTH_FALLS: vec2<f32> = vec2<f32>(0.0007, 0.0018);
const FROTH_FAR: f32 = 0.6;
const FROTH_LOW: f32 = 0.35;
const FROTH_HEAPED: f32 = 0.35;
// How much of the clumps' light and shade is left by the eye.
const FROTH_CLUMPS: f32 = 0.6;
const FOAM_WET: f32 = 0.24;
const FOAM_GLINT_MOST: f32 = 40.0;
// How far it whitens the light of a low sun and of a high one: the sky's, and the sun's own.
const FOAM_SKY: vec2<f32> = vec2<f32>(0.3, 0.6);
const FOAM_SUN: vec2<f32> = vec2<f32>(0.25, 0.7);
// Metres it stands over the water, its heaps' least width: by the eye, and past there; up to where.
const FOAM_DEEP: vec2<f32> = vec2<f32>(0.065, 0.10);
const FOAM_DEEP_WIDE: vec2<f32> = vec2<f32>(0.07, 0.045);
const FOAM_DEEP_PAST: vec2<f32> = vec2<f32>(0.003, 0.010);
const FOAM_DEEP_FROM: vec2<f32> = vec2<f32>(0.25, 0.65);
const FOAM_DEEP_NEAR: vec2<f32> = vec2<f32>(0.02, 0.06);
const FOAM_DEEP_TOP: f32 = 0.88;
const FOAM_DEEP_STRIDE: f32 = 0.055;
const FOAM_DEEP_STEPS: f32 = 8.0;
const FOAM_SLANT_LEAST: f32 = 0.15;
// Metres of her wash the face it stands on is the mean of.
const FOAM_FACE: f32 = 0.3;
// The most of its own way its picture is drawn back by its height.
const FOAM_FOLD: f32 = 0.3;
// Metres on that its bend is asked.
const FOAM_BENDS: f32 = 0.05;
// By the sun and by the sky, its dips and tops: far apart, as the tonemap draws whites together.
const FOAM_DIPS: vec2<f32> = vec2<f32>(0.24, 0.62);
const FOAM_TOPS: vec2<f32> = vec2<f32>(2.7, 1.7);
const FOAM_DIPS_TINT: vec3<f32> = vec3<f32>(0.86, 1.0, 1.02);
// The cover between which lace gives way to heaps of beaten water, how far, and their height (m).
const BOILS: vec2<f32> = vec2<f32>(0.55, 0.88);
const BOILS_MOST: f32 = 0.85;
const BOILS_HIGH: f32 = 0.11;
// Metres its heaps and its swells are told over.
const FOAM_SWELLS: vec2<f32> = vec2<f32>(0.35, 1.8);
// Metres from a heap of foam's top to its foot.
const FOAM_HEAPS: f32 = 0.16;
// How far past the edge of its shade light still reaches in it, as a cosine.
const FOAM_WRAP: f32 = 0.25;
// White light come back up through a metre of the sea from the air beaten into it.
const AIRED: vec3<f32> = vec3<f32>(0.13, 0.28, 0.28);
const AIRED_WHITENS: f32 = 0.7;
const AIRED_NEAR: f32 = 0.55;
// How its light goes by the way the water leans: how much, and between what shares.
const AIRED_LEANS: vec3<f32> = vec3<f32>(2.2, 0.15, 1.45);
// Metres the air under her foam is spread over.
const FRINGE: f32 = 1.6;
// How much of her plates it hides.
const HEM_HIDDEN: f32 = 0.92;
// How soon water full of air hides what is in it, a metre.
const WASH_HIDES: f32 = 4.5;
// The foam's picture is drawn out along her by so much.
const WAY_DRAWN: f32 = 0.72;
// Its clumps: how many to a metre in three sizes, how drawn out along her, what they take and add.
const CLUMPS: vec3<f32> = vec3<f32>(0.34, 0.85, 2.1);
const CLUMPS_DRAWN: f32 = 0.6;
const CLUMPS_SWING: vec2<f32> = vec2<f32>(0.55, 0.3);
// Its holes near the eye: how many to a metre in three sizes, how open, and up to what pixel (m).
const OPENS: vec3<f32> = vec3<f32>(1.1, 2.7, 6.7);
const OPENS_MOST: f32 = 0.85;
const OPENS_NEAR: vec2<f32> = vec2<f32>(0.004, 0.014);
const OPENS_AT_HER: f32 = 0.66;

// Of the waves of a ring: m/s its last and its first go, how close they stand times that squared.
const RING_GOES: vec2<f32> = vec2<f32>(0.17, 0.36);
const RING_CLOSE: f32 = 9.0;
// Seconds they die away in, metres they are half as high from.
const RING_DIES: f32 = 1.5;
const RING_THINS: f32 = 0.05;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Where this water rests before its orbit: the cascades are read there, the foam rides it.
    @location(1) rest: vec2<f32>,
    // Unjittered, in the picture: where it is, where it was the frame before.
    @location(2) now: vec4<f32>,
    @location(3) was: vec4<f32>,
};

struct Seen {
    @location(0) color: vec4<f32>,
    @location(1) moved: vec2<f32>,
};

// Texel `i` holds the sea `i` texels from the origin, so its middle is half a texel on.
fn cascade_uv(xz: vec2<f32>, c: u32) -> vec2<f32> {
    return xz * ocean.cascades[c].z + vec2<f32>(0.5 / CASCADE_SIZE);
}

fn cascade_mip(foot: f32, c: u32) -> f32 {
    return clamp(log2(max(foot, 1e-6) / ocean.cascades[c].y), 0.0, LAST_MIP);
}

// Of every wave shorter than `lambda` metres, both ways summed.
fn slope_variance_under(lambda: f32) -> f32 {
    let j = clamp(2.0 * log2(SLOPE_LONGEST / max(lambda, 1e-4)), 0.0, 31.0);
    let a = u32(floor(j));
    let b = min(a + 1u, 31u);
    return mix(ocean.slopes[a / 4u][a % 4u], ocean.slopes[b / 4u][b % 4u], fract(j));
}

// 1 at her side and before her stem, where she beats air down under the face; 0 some metres off.
fn hull_near(p: vec3<f32>) -> f32 {
    if (!hull_given()) { return 0.0; }
    let q = hull_local(p);
    let ends = sea_contact.ends;
    let x = clamp(q.x, ends.x, ends.y);
    let off = length(vec2<f32>(q.x - x, max(abs(q.z) - hull_section(x).x, 0.0)));
    return 1.0 - smoothstep(1.5, 6.0, off);
}

@vertex
fn vs(@location(0) local: vec2<f32>) -> VsOut {
    let cam = g.camera_pos.xyz;
    // Snap the grid's centre to 1 m so far vertices do not swim as the camera moves.
    let centre = floor(cam.xz);
    let xz = centre + local;
    let water = xz - sea_contact.stream.xy;
    let dist = length(local);
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, dist);
    let went = motion.sea_went.xz;
    var pos = vec3<f32>(xz.x, ocean.params.x, xz.y);
    var was = pos - vec3<f32>(went.x, 0.0, went.y);
    if (fade > 0.0) {
        // Cells grow ~3.5% of their distance: a cell's mip (`drawing::swell::Swell::shares` too).
        let foot = 0.04 * dist + 0.1;
        var d = vec3<f32>(0.0);
        var before = vec3<f32>(0.0);
        for (var c = 0u; c < 3u; c = c + 1u) {
            let uv = cascade_uv(water, c);
            let mip = cascade_mip(foot, c);
            d += textureSampleLevel(cascade_disp, cascade_sampler, uv, i32(c), mip).xyz;
            before += textureSampleLevel(cascade_was, cascade_sampler, uv, i32(c), mip).xyz;
        }
        pos += d * fade;
        pos.y += wash_high(water, foot);
        was += before * fade;
        // Her wash goes with her, and the water through it.
        was.y += wash_high(water - went, foot);
    }
    var o: VsOut;
    o.now = motion.view_proj * vec4<f32>(pos, 1.0);
    o.was = motion.prev_view_proj * vec4<f32>(was, 1.0);
    o.world = pos;
    o.rest = water;
    o.clip = g.view_proj * vec4<f32>(pos, 1.0);
    return o;
}

// The opaque scene behind uv: its world point, w 0 on the sky or where the sea is held off.
fn behind_at(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(g.screen.xy);
    let px = clamp(vec2<i32>(uv * g.screen.xy), vec2<i32>(0), size - 1);
    let z = textureLoad(scene_depth, px, 0);
    if (z <= 0.0 || textureLoad(sea_mask, px, 0).r > 0.5) { return vec4<f32>(0.0); }
    return vec4<f32>(ss_world(uv, z), 1.0);
}

struct Through {
    // As lit, less what the water took; what share of the sea's own colour veils it.
    light: vec3<f32>,
    veil: f32,
    at: vec3<f32>,
};

// The sun gathered by the ripples over a point `sunk` metres down, about 1.
fn caustic(p: vec3<f32>, sunk: f32, foot: f32) -> f32 {
    let l = g.sun_dir.xyz;
    let at = p.xz - sea_contact.stream.xy + l.xz / max(l.y, 0.25) * (0.75 * sunk);
    let e = max(0.06 + 0.05 * sunk, foot);
    let x = vec2<f32>(e, 0.0);
    let z = vec2<f32>(0.0, e);
    let bend = ripple_slope(at + x, e).x - ripple_slope(at - x, e).x + ripple_slope(at + z, e).y - ripple_slope(at - z, e).y;
    return clamp(1.0 / max(1.0 + 0.25 * sunk * bend / (2.0 * e), 0.25), 0.45, 2.6);
}

fn ripple_slope(xz: vec2<f32>, foot: f32) -> vec2<f32> {
    var slope = wakes_at(xz, foot).yz;
    for (var c = 1u; c < 3u; c = c + 1u) {
        slope += textureSampleLevel(cascade_deriv, cascade_sampler, cascade_uv(xz, c), i32(c), cascade_mip(foot, c)).xy;
    }
    return slope;
}

// Of the rings (`SeaRing`): long waves run ahead, short ones after, and within them it is still.
fn ring_slope(p: vec2<f32>, foot: f32) -> vec2<f32> {
    var slope = vec2<f32>(0.0);
    let n = u32(ocean.patch_count.y);
    for (var k = 0u; k < n; k = k + 1u) {
        let ring = ocean.rings[k];
        let off = p - ring.xy;
        let r = max(length(off), 1e-4);
        let t = max(ring.z, 1e-3);
        let pace = r / t;
        let within = smoothstep(RING_GOES.x, RING_GOES.x + 0.04, pace) * (1.0 - smoothstep(0.7 * RING_GOES.y, RING_GOES.y, pace));
        if (within <= 0.0) { continue; }
        let close = RING_CLOSE / (pace * pace);
        let blurred = 0.4 * close * foot;
        let left = exp(-t / RING_DIES - blurred * blurred) * sqrt(RING_THINS / (RING_THINS + r));
        slope += off / r * (ring.w * close * left * within * sin(RING_CLOSE * t * t / r));
    }
    return slope;
}

// Metres from a point on the face to the solid behind it, square to that solid.
fn off_solid(p: vec3<f32>, uv: vec2<f32>, here: vec3<f32>) -> f32 {
    let east = behind_at(uv + vec2<f32>(g.screen.z, 0.0)).xyz - here;
    let west = here - behind_at(uv - vec2<f32>(g.screen.z, 0.0)).xyz;
    let south = behind_at(uv + vec2<f32>(0.0, g.screen.w)).xyz - here;
    let north = here - behind_at(uv - vec2<f32>(0.0, g.screen.w)).xyz;
    let x = select(west, east, dot(east, east) < dot(west, west));
    let y = select(north, south, dot(south, south) < dot(north, north));
    let out = cross(x, y);
    return abs(dot(p - here, out)) / max(length(out), 1e-9);
}

// What stands in the sea, seen bent through its face.
fn seen_through(p: vec3<f32>, v: vec3<f32>, n: vec3<f32>, uv: vec2<f32>, dist: f32, foot: f32, sun: f32) -> Through {
    var at = behind_at(uv);
    var seen = uv;
    let straight = select(BEND_REACH, max(distance(at.xyz, g.camera_pos.xyz) - dist, 0.0), at.w > 0.5);
    let bend = refract(-v, n, 1.0 / SEA_IOR) - refract(-v, vec3<f32>(0.0, 1.0, 0.0), 1.0 / SEA_IOR);
    // Only what lies under the face may be seen bent: what stands before it is not behind the water.
    var reach = min(straight, BEND_REACH);
    for (var k = 0u; k < 2u; k = k + 1u) {
        let to = ss_project(p - v * reach + bend * reach);
        if (to.w > 0.5 && all(to.xy > vec2<f32>(0.0)) && all(to.xy < vec2<f32>(1.0))) {
            let bent = behind_at(to.xy);
            if (bent.w < 0.5 && at.w < 0.5) { break; }
            if (bent.w > 0.5 && bent.y < p.y + 0.02 && distance(bent.xyz, g.camera_pos.xyz) > dist) {
                at = bent;
                seen = to.xy;
                break;
            }
        }
        reach *= 0.4;
    }
    if (at.w < 0.5) { return Through(vec3<f32>(0.0), 1.0, p); }
    let path = max(distance(at.xyz, g.camera_pos.xyz) - dist, 0.0);
    let sunk = max(p.y - at.y, 0.0);
    var light = textureSampleLevel(scene_color, edge_sampler, seen, 0.0).rgb / pre_exposure();
    if (sunk > 0.02 && dist < 60.0 && g.sun_dir.y > 0.05) {
        light *= mix(1.0, caustic(at.xyz, min(sunk, 4.0), foot), 0.6 * sun * exp(-0.35 * sunk));
    }
    light *= exp(-SEA_DOWN * sunk - SEA_SEEN * path);
    return Through(light, 1.0 - exp(-mix(SEA_VEIL, FILMED_VEIL, air.eye.w) * path), at.xyz);
}

struct Side {
    light: vec3<f32>,
    within: f32,
    // Her glow's glint there, about 1: a streak under each port, run together far off.
    ports: f32,
    at: vec3<f32>,
};

// Share of her lights' mean that shines along `x` of the side at `z`, blurred `soft` metres.
fn port_streaks(x: f32, z: f32, soft: f32) -> f32 {
    let ends = sea_contact.ends;
    let wide = max(soft, 0.15);
    let close = hull_lights_to(x + wide, z) - hull_lights_to(x - wide, z);
    let far = hull_lights_to(x + 2.0 * wide, z) - hull_lights_to(x - 2.0 * wide, z);
    return min((close / (2.0 * wide) + far / (4.0 * wide)) * 0.5 * (ends.y - ends.x), PORTS_MOST);
}

// Her side as the mirrored ray meets it, worked out from her lines.
fn hull_mirrored(p: vec3<f32>, r: vec3<f32>, lost: f32) -> Side {
    let none = Side(vec3<f32>(0.0), 0.0, 1.0, p);
    if (!hull_given()) { return none; }
    let o = hull_local(p);
    let d = hull_local(p + r) - o;
    let side = select(-1.0, 1.0, o.z >= 0.0);
    // Turned from her, the ray still has her lights at its back, all of them run together.
    if (d.z * side > -1e-3) { return Side(vec3<f32>(0.0), 0.0, port_streaks(o.x, o.z, abs(o.z) + 1.0), p); }
    var t = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        t = max(abs(o.z) - hull_section(o.x + d.x * t).x, 0.0) / (-d.z * side);
    }
    let q = o + d * t;
    let ends = sea_contact.ends;
    let section = hull_section(q.x);
    let soft = 0.2 + (0.03 + sqrt(lost)) * t;
    let within = smoothstep(ends.x - soft, ends.x + soft, q.x) * (1.0 - smoothstep(ends.y - soft, ends.y + soft, q.x))
        * (1.0 - smoothstep(section.y - soft, section.y + soft, q.y)) * smoothstep(section.z - soft, section.z + soft, q.y);
    let out = normalize(hull_to_world_dir(vec3<f32>(0.0, 0.0, side)));
    let lit = sh_irradiance(out) + g.sun_color.rgb * max(dot(out, g.sun_dir.xyz), 0.0);
    // Each streak wanders with the waves, and widens by how far out it lies.
    let sway = (value_noise(p.xz * 0.8) + value_noise(p.xz * 2.3) - 1.0) * (0.7 + 0.1 * t);
    let streaks = port_streaks(q.x + sway, o.z, 0.5 + 0.35 * soft + 0.035 * t);
    return Side(lit * HULL_PAINT / PI, within, streaks, p + r * t);
}

// Share of the looks round `met` where the picture does not show that nothing stands there.
fn borne_out(p: vec3<f32>, met: vec3<f32>, lost: f32) -> f32 {
    if (ss.clear.x <= 0.0) { return 1.0; }
    let spread = spread_of(p, met, lost);
    var gone = 0.0;
    var all = 0.0;
    for (var k = -3; k <= 3; k = k + 1) {
        let share = exp(-SPREAD_FADES * f32(k * k));
        all += share;
        let at = ss_project(spread_look(p, met, spread, k));
        if (at.w < 0.5 || any(at.xy < vec2<f32>(0.0)) || any(at.xy > vec2<f32>(1.0))) { continue; }
        // Seen along her, a hand's breadth off her lines is metres on behind.
        let surface = ss_depth(vec2<i32>(at.xy * ss.size.xy));
        let past = ss_view_depth(at.z) * LINES_OFF + 1.0;
        gone += share * f32(surface <= 0.0 || ss_view_depth(surface) > past);
    }
    return 1.0 - gone / all;
}

// What the screen shows where the mirrored ray lands: rgb as lit, a how far to believe it.
fn screen_mirrored(p: vec3<f32>, r: vec3<f32>, dist: f32, lost: f32, lines: vec3<f32>) -> vec4<f32> {
    if (ss.clear.x <= 0.0) { return vec4<f32>(0.0); }
    let start = ss_project(p);
    let to = ss_segment(p, r, max(1.0, 0.1 * dist));
    if (start.w < 0.5 || to.w < 0.5) { return vec4<f32>(0.0); }
    let filmed = air.eye.w > 0.5;
    var hit = ss_trace(start.xyz, to.xyz - start.xyz, 0, MIRROR_STEPS, 1e30);
    if (filmed) { hit = past_a_head(hit, to.xyz - start.xyz); }
    // Drawn out up and down as the lost slopes smear it.
    let step = clamp(0.05 * sqrt(lost), 1.5 * g.screen.w, 0.02);
    if (hit.w < 0.5) {
        if (!filmed) { return beside_her(p, lines, lost); }
        let sure = max(past_the_top(hit.xyz, r), past_the_side(hit.xyz, r));
        if (sure <= 0.0) { return vec4<f32>(0.0); }
        return vec4<f32>(smeared(vec2<f32>(saturate(hit.x), max(hit.y, 2.0 * step)), step), sure);
    }
    let depth = ss_view_depth(hit.z);
    let met = ss_hit(hit.xyz, start.xy, min(2.0 * (ss.ssr.x + ss.ssr.y * depth), MIRROR_CLOSE * depth));
    if (met.w <= 0.0 || met.y < p.y - 0.1) {
        if (filmed) { return vec4<f32>(0.0); }
        return beside_her(p, lines, lost);
    }
    if (!filmed) {
        let spread = spread_over(p, met.xyz, lost);
        return vec4<f32>(spread.rgb, spread.a * met.w);
    }
    // It goes on past the top and the sides, so it does not fade to them.
    let side = smoothstep(0.0, 0.05 * ss.size.y / ss.size.x, min(hit.x, 1.0 - hit.x));
    let sure = min(met.w / max(smoothstep(0.0, 0.05, hit.y) * side, 1e-3), 1.0);
    return vec4<f32>(smeared(hit.xy, step), sure);
}

// A ray that just misses her: some of the ripples in the pixel still send theirs to her.
fn beside_her(p: vec3<f32>, lines: vec3<f32>, lost: f32) -> vec4<f32> {
    if (distance(p, lines) < 0.01) { return vec4<f32>(0.0); }
    return spread_over(p, lines, lost);
}

// How far apart the looks are that stand in for the ripples too fine for the mirror, metres.
struct Spread {
    up: f32,
    aside: vec3<f32>,
};

fn spread_of(p: vec3<f32>, met: vec3<f32>, lost: f32) -> Spread {
    let way = met - p;
    let far = max(length(way), 1e-4);
    let up = SPREAD_STEP * sqrt(2.0 * max(lost, SPREAD_LEAST)) * far;
    // A lean across the look turns the ray aside by as much less as the look is flat.
    let across = normalize(vec3<f32>(-way.z, 0.0, way.x) + vec3<f32>(1e-5, 0.0, 0.0));
    let least = SPREAD_FLAT * (1.0 - smoothstep(SPREAD_BY.x, SPREAD_BY.y, far));
    return Spread(up, across * (up * SPREAD_ASIDE * max(way.y / far, least)));
}

// The k-th of the seven, -3 to 3: one at each height, one as far aside, none over another.
fn spread_look(p: vec3<f32>, met: vec3<f32>, by: Spread, k: i32) -> vec3<f32> {
    let level = vec3<f32>(met.x, max(met.y + by.up * f32(k), p.y + 0.02), met.z);
    return level + by.aside * f32((k * 3 + 10) % 7 - 3);
}

// What those ripples see round `met`: rgb as lit, a how surely.
fn spread_over(p: vec3<f32>, met: vec3<f32>, lost: f32) -> vec4<f32> {
    let spread = spread_of(p, met, lost);
    var sum = vec4<f32>(0.0);
    var found = 0.0;
    var all = 0.0;
    for (var k = -3; k <= 3; k = k + 1) {
        let share = exp(-SPREAD_FADES * f32(k * k));
        all += share;
        let look = spread_look(p, met, spread, k);
        let at = ss_project(look);
        if (at.w < 0.5 || any(at.xy < vec2<f32>(0.0)) || any(at.xy > vec2<f32>(1.0))) { continue; }
        let surface = ss_depth(vec2<i32>(at.xy * ss.size.xy));
        if (surface <= 0.0) { continue; }
        let depth = ss_view_depth(at.z);
        // Her side runs off at a slant from where the ray met it.
        let near = 2.0 * (ss.ssr.x + ss.ssr.y * depth) + 0.5 * spread.up + 2.0 * length(look.xz - met.xz);
        if (abs(ss_view_depth(surface) - depth) > near) { continue; }
        found += share;
        let c = textureSampleLevel(scene_color, edge_sampler, at.xy, 0.0).rgb;
        sum += vec4<f32>(c, 1.0) * (share / (1.0 + max(c.r, max(c.g, c.b))));
    }
    if (sum.a <= 0.0) { return vec4<f32>(0.0); }
    // Those that land nowhere weigh as the dark: without them one look at a lamp was a spark.
    let light = sum.rgb / (sum.a + all - found) * (all / found);
    return vec4<f32>(light / pre_exposure(), smoothstep(0.0, 1.0, found / all));
}

// A look that ends in mid-picture, behind a head in a boat or out of steps beside it, goes on.
fn past_a_head(first: vec4<f32>, dir: vec3<f32>) -> vec4<f32> {
    var hit = first;
    let step = HEAD_STEP / max(length(dir.xy), 1e-6);
    for (var round = 0; round < HEAD_ROUNDS; round = round + 1) {
        let within = all(hit.xy >= vec2<f32>(0.0)) && all(hit.xy <= vec2<f32>(1.0)) && hit.z > 0.0;
        if (!within || (hit.w > 0.5 && !stands_before(hit.xyz))) { break; }
        var at = hit.xyz;
        for (var k = 0; k < HEAD_STEPS && stands_before(at); k = k + 1) { at += dir * step; }
        hit = ss_trace(at, dir, 0, MIRROR_STEPS, 1e30);
    }
    // Behind an arm all its way up, it goes round by the nearer side: straight on it is a blue gap.
    if (!stands_before(first.xyz) || (hit.w > 0.5 && !stands_before(hit.xyz))) { return hit; }
    for (var k = 1; k <= HEAD_STEPS; k = k + 1) {
        let aside = HEAD_ASIDE * f32((k + 1) / 2) * select(-1.0, 1.0, k % 2 == 0);
        let round = first.xyz + vec3<f32>(aside, 0.0, 0.0);
        if (!stands_before(round)) { return ss_trace(round, dir, 0, MIRROR_STEPS, 1e30); }
    }
    return hit;
}

// What the picture shows there stands well before a look that has come this far.
fn stands_before(at: vec3<f32>) -> bool {
    if (any(at.xy < vec2<f32>(0.0)) || any(at.xy > vec2<f32>(1.0)) || at.z <= 0.0) { return false; }
    let there = ss_depth(vec2<i32>(at.xy * ss.size.xy));
    return there > 0.0 && ss_view_depth(there) < NEAR_BEFORE * ss_view_depth(at.z);
}

// How sure it is that a ray leaving the picture by its top meets what stands there, gone on up.
fn past_the_top(hit: vec3<f32>, r: vec3<f32>) -> f32 {
    if (hit.y >= 0.0 || hit.x <= 0.0 || hit.x >= 1.0 || hit.z <= 0.0) { return 0.0; }
    let there = ss_depth(vec2<i32>(i32(hit.x * ss.size.x), 0));
    if (there <= 0.0 || there > hit.z) { return 0.0; }
    let level = max(length(r.xz), 1e-3);
    let left = ss_world(vec2<f32>(hit.x, 0.0), hit.z);
    let stands = ss_world(vec2<f32>(hit.x, 0.0), there);
    let over = r.y / level * max(dot(stands.xz - left.xz, r.xz) / level, 0.0);
    return 1.0 - smoothstep(PAST_TOP.x, PAST_TOP.y, over / ss_view_depth(there));
}

// The same of one leaving it by a side, along a hull that goes on there.
fn past_the_side(hit: vec3<f32>, r: vec3<f32>) -> f32 {
    if ((hit.x >= 0.0 && hit.x <= 1.0) || hit.y <= 0.0 || hit.y >= 1.0 || hit.z <= 0.0) { return 0.0; }
    let rim = vec2<f32>(saturate(hit.x), hit.y);
    let there = ss_depth(vec2<i32>(rim * ss.size.xy));
    if (there <= 0.0 || there > hit.z) { return 0.0; }
    let ahead = (ss_world(rim, there) - ss_world(rim, hit.z)).xz;
    let aside = abs(ahead.x * r.z - ahead.y * r.x) / max(length(r.xz), 1e-3);
    return 1.0 - smoothstep(PAST_SIDE.x, PAST_SIDE.y, aside / ss_view_depth(there));
}

// The screen about a place, up and down, a glint held to its neighbours' light.
fn smeared(uv: vec2<f32>, step: f32) -> vec3<f32> {
    var sum = vec4<f32>(0.0);
    for (var k = -2; k <= 2; k = k + 1) {
        let c = textureSampleLevel(scene_color, edge_sampler, uv + vec2<f32>(0.0, step * f32(k)), 0.0).rgb;
        sum += vec4<f32>(c, 1.0) / (1.0 + max(c.r, max(c.g, c.b)));
    }
    return sum.rgb / (sum.a * pre_exposure());
}

// How much the wind ruffles it there, about 1: dark gusts run over it, slicks lie between them.
fn gusts(rest: vec2<f32>, t: f32, foot: f32) -> f32 {
    let along = ocean.wind.xy;
    let blown = rest - along * (GUSTS_GO * t);
    let q = vec2<f32>(dot(blown, along), along.x * blown.y - along.y * blown.x);
    let wide = value_noise(q * vec2<f32>(0.009, 0.017)) * 0.6 + value_noise(q * vec2<f32>(0.031, 0.06) + 13.0) * 0.4;
    if (air.eye.w > 0.5) { return mix(FILMED_GUSTS.x, FILMED_GUSTS.y, smoothstep(0.2, 0.8, wide)); }
    // Cat's paws, 8 to 25 m: from a deck all the near sea lay in one gust.
    let paws = value_noise(q * vec2<f32>(0.045, 0.1) + 41.0) * 0.6 + value_noise(q * vec2<f32>(0.11, 0.27) + 67.0) * 0.4;
    return mix(GUSTS.x, GUSTS.y, smoothstep(0.34, 0.66, mix(wide, paws, 0.6)));
}

// One size of sparks, each in a cell of its own, lit for its share of the time.
fn sparks_of(p: vec2<f32>, cell: f32, share: f32, t: f32) -> f32 {
    let q = p / cell;
    let c = vec2<i32>(floor(q));
    let one = foam_hash01(c);
    let two = foam_hash01(c + vec2<i32>(57, 113));
    let turn = abs(2.0 * fract(one + t * mix(SPARK_TURNS.x, SPARK_TURNS.y, two)) - 1.0);
    let lit = smoothstep(1.0 - 1.4 * share, 1.0 - 0.6 * share, turn);
    let off = fract(q) - 0.5 - 0.2 * (vec2<f32>(two, fract(7.0 * one)) - 0.5);
    // A few flashes among many faint ones, 1 on average.
    let strong = fract(13.0 * two);
    let flash = 5.0 * strong * strong * strong * strong;
    // Slivers that lie along the crests, more or less.
    let lies = normalize(vec2<f32>(-ocean.wind.y, ocean.wind.x) + 1.6 * (fract(17.0 * one) - 0.5) * ocean.wind.xy);
    let across = vec2<f32>(dot(off, lies), lies.x * off.y - lies.y * off.x) / SPARK_SLIVER;
    let peak = max(1.0 - dot(across, across), 0.0);
    return flash * lit * peak * peak / (max(share, SPARK_DIMS) * SPARK_ROUND);
}

// Of a face that mirrors the sun, the bits turned to the eye now: where it shines, 1 on average.
fn sparks(p: vec2<f32>, shine: f32, foot: f32, t: f32) -> f32 {
    let faces = shine / (shine + SPARK_HALF);
    let share = clamp(SPARK_MOST * faces * faces, SPARK_LEAST, SPARK_MOST);
    let level = max(log2(max(foot * SPARK_FEET / SPARK_CELL, 1e-3)), 0.0);
    let cell = SPARK_CELL * exp2(floor(level));
    let bits = mix(sparks_of(p, cell, share, t), sparks_of(p + 3.7, 2.0 * cell, share, t), fract(level));
    // Far off a pixel holds so many that they run together.
    let seen = smoothstep(SPARK_NEAR.x, SPARK_NEAR.y, foot) * (1.0 - smoothstep(0.03, 0.35, foot));
    return mix(1.0, bits, SPARK_PARTS * seen);
}

struct Caps {
    // Falling now, on the crest itself; and the lace it left where it has been.
    breaks: f32,
    spent: f32,
    // The air it beat into the water, wider than its foam.
    air: f32,
    // How old that lace is, 1 when it is going.
    worn: f32,
};

// How worn the foam `foam_at` is asked for is: soft at its edges, and seen through.
var<private> foam_worn: f32;

// 1 where beaten water has drawn its foam together, -1 where it has opened.
fn clumped(world: vec2<f32>, rest: vec2<f32>, foot: f32) -> f32 {
    if (air.eye.w > 0.5) { return 0.0; }
    var p = rest;
    if (hull_given()) { p = hers_in_water(world) * vec2<f32>(CLUMPS_DRAWN, 1.0); }
    p += 1.4 * (vec2<f32>(value_noise(p * 0.7 + 21.0), value_noise(p * 0.7 + 47.0)) - 0.5);
    let fine = mix(value_noise(p * CLUMPS.z + 5.0), 0.5, smoothstep(0.15, 0.6, foot));
    let gathers = value_noise(p * CLUMPS.x + 3.0) * 0.45 + value_noise(p * CLUMPS.y + 11.0) * 0.35 + fine * 0.2;
    return 2.0 * smoothstep(0.24, 0.76, gathers) - 1.0;
}

// How torn what lies against her plates is, 0..1.
fn ragged_by_her(world: vec2<f32>, rest: vec2<f32>, t: f32, off: f32) -> f32 {
    if (off >= FAR_FROM_HER) { return 0.5; }
    let by = hers_in_water(world).x;
    return value_noise(vec2<f32>(by * 3.7, 0.4 * t)) * 0.5 + value_noise(vec2<f32>(by * 13.0, 0.9 * t + 5.0)) * 0.3
        + value_noise(rest * 41.0) * 0.2;
}

// Beaten all over alike, her wash was one net of one mesh from her side to a cut edge.
fn broken_up(foam: f32, parts: f32) -> f32 {
    // What she is beating now holds together, all of it under way: torn there, her bow stood bare.
    let takes = CLUMPS_SWING.x * (1.0 - 0.65 * smoothstep(0.55, 0.85, foam)) * (1.0 - under_way());
    let swing = select(takes, CLUMPS_SWING.y, parts > 0.0) * parts;
    return clamp(foam + swing * smoothstep(0.0, 0.45, foam), 0.0, 1.0);
}

// Of the foam where it is thick, what is open near the eye (`fs` tells it).
var<private> foam_open: f32;

// Whole for metres round the eye, it was a dune and no froth.
fn opened(rest: vec2<f32>, foot: f32, churned: f32) -> f32 {
    let close = select(1.0 - smoothstep(OPENS_NEAR.x, OPENS_NEAR.y, foot), 0.0, air.eye.w > 0.5);
    if (close <= 0.0) { return 0.0; }
    let bent = rest + 0.25 * (vec2<f32>(value_noise(rest * 2.7 + 5.0), value_noise(rest * 2.7 + 33.0)) - 0.5);
    let turned = vec2<f32>(bent.x * 0.8 - bent.y * 0.6, bent.x * 0.6 + bent.y * 0.8);
    let gathers = value_noise(bent * OPENS.x) * 0.45 + value_noise(turned * OPENS.y) * 0.35 + value_noise(bent * OPENS.z + 9.0) * 0.2;
    // Torn, not bare, at her foot, where spray still falls: the sea met her there in clean blue water.
    let most = mix(OPENS_MOST, OPENS_AT_HER, smoothstep(0.1, 0.6, churned));
    return close * most * (1.0 - smoothstep(0.38, 0.64, gathers));
}

// Where a long wave folds, by how it is squeezed now and how white the water there has been.
fn whitecaps(rest: vec2<f32>, d: vec4<f32>, been: f32, foot: f32) -> Caps {
    let filmed = air.eye.w > 0.5;
    // On its front, falling down the wind: whole where it folds, a crest was an oval of cotton.
    let folds = (1.0 + d.z) * (1.0 + d.w) + select(CAP_FRONT * dot(d.xy, ocean.wind.xy), 0.0, filmed);
    let falls = select(CAP_FOLDS, FILMED_FOLDS, filmed);
    var airs = 0.0;
    if (!filmed) {
        airs = textureSampleLevel(cascade_disp, cascade_sampler, cascade_uv(rest, 0u), 0, max(cascade_mip(foot, 0u), CAP_AIRS_WIDE)).w;
    }
    if (folds > falls.x + 0.5 * CAP_BARS && been <= 0.0 && airs <= 0.0) { return Caps(0.0, 0.0, 0.0, 0.0); }
    let blown = vec2<f32>(dot(rest, ocean.wind.xy), ocean.wind.x * rest.y - ocean.wind.y * rest.x);
    let torn = value_noise(blown * vec2<f32>(0.35, 0.22)) * 0.55 + value_noise(blown * vec2<f32>(1.3, 0.8) + 9.0) * 0.45;
    var breaks_by = 0.07 * (torn - 0.5);
    if (!filmed) {
        // Into bars across the wind.
        let bars = value_noise(blown * vec2<f32>(0.9, 0.16) + 31.0) * 0.55 + value_noise(blown * vec2<f32>(2.3, 0.6) + 17.0) * 0.45;
        breaks_by = CAP_BARS * (bars - 0.5);
    }
    // Far off a pixel holds whole crests: there what has been stands for what is.
    let now = smoothstep(falls.x, falls.y, folds + breaks_by);
    let breaks = mix(now, 0.6 * been, smoothstep(1.0, 3.0, foot));
    var drawn_out = smoothstep(0.3, 0.75, torn);
    if (!filmed) {
        // What it leaves lies in streaks down the wind.
        let streaks = value_noise(blown * vec2<f32>(0.11, 0.6) + 53.0) * 0.55 + value_noise(blown * vec2<f32>(0.35, 1.7) + 71.0) * 0.45;
        drawn_out = smoothstep(0.35, 0.65, streaks);
    }
    if (filmed) { return Caps(breaks, CAP_LEAVES * smoothstep(0.05, 0.9, been * (0.25 + 1.3 * drawn_out)), 0.0, 0.0); }
    // Dense behind the front, then lace, then a veil: of one cover all over, it was an oval of worms.
    let young = been * (0.6 + 0.6 * drawn_out);
    return Caps(breaks, CAP_LEAVES_MOST * smoothstep(0.3, 1.0, young), smoothstep(0.05, 0.75, airs * (0.35 + 1.3 * torn)), 1.0 - smoothstep(0.5, 0.95, young));
}

// The ripples' slopes on two sheets turned from each other: one alone repeats every few metres.
fn crossed_ripples(rest: vec2<f32>, one: vec2<f32>, lod: f32) -> vec2<f32> {
    let turned = vec2<f32>(rest.x * CROSSED.x - rest.y * CROSSED.y, rest.x * CROSSED.y + rest.y * CROSSED.x);
    let other = textureSampleLevel(cascade_deriv, cascade_sampler, cascade_uv(turned, 2u), 2, lod).xy;
    let back = vec2<f32>(other.x * CROSSED.x + other.y * CROSSED.y, other.y * CROSSED.x - other.x * CROSSED.y);
    return (one + back) * 0.7071068;
}

// A cascade's slopes by the pixel's own shape: by one round width, seen from a deck they were hair.
fn leans_by_shape(rest: vec2<f32>, c: u32) -> vec2<f32> {
    let leans = leans_over(rest, c, 1.0);
    return leans + LEANS_MORE * (leans - leans_over(rest, c, LEANS_UNDER));
}

fn leans_over(rest: vec2<f32>, c: u32, reaches: f32) -> vec2<f32> {
    let by = ocean.cascades[c].z * reaches;
    let one = textureSampleGrad(cascade_deriv, foam_sampler, cascade_uv(rest, c), i32(c), foam_reach.xy * by, foam_reach.zw * by).xy;
    if (c < 2u) { return one; }
    let turned = vec2<f32>(rest.x * CROSSED.x - rest.y * CROSSED.y, rest.x * CROSSED.y + rest.y * CROSSED.x);
    let reach = turned_reach(CROSSED.x, CROSSED.y) * by;
    let other = textureSampleGrad(cascade_deriv, foam_sampler, cascade_uv(turned, c), i32(c), reach.xy, reach.zw).xy;
    let back = vec2<f32>(other.x * CROSSED.x + other.y * CROSSED.y, other.y * CROSSED.x - other.x * CROSSED.y);
    return (one + back) * 0.7071068;
}

fn finest_near(foot: f32) -> f32 {
    return 1.0 - smoothstep(FINEST_NEAR.x, FINEST_NEAR.y, foot);
}

// Ripples too fine for the cascades' texel, near the eye: the finest cascade again, drawn small.
fn fine_ripples(rest: vec2<f32>, foot: f32) -> vec2<f32> {
    let fades = select(FINE_FADES, FINE_NEAR, air.eye.w > 0.5);
    let near = 1.0 - smoothstep(fades.x, fades.y, foot);
    if (near <= 0.0) { return vec2<f32>(0.0); }
    let one = crossed_ripples(rest * FINE_SMALL.x, vec2<f32>(0.0), cascade_mip(foot * FINE_SMALL.x, 2u));
    let two = crossed_ripples(rest.yx * FINE_SMALL.y, vec2<f32>(0.0), cascade_mip(foot * FINE_SMALL.y, 2u)).yx;
    let coarse = (one + two * 0.8) * (FINE_LEANS * near);
    let close = finest_near(foot);
    if (close <= 0.0) { return coarse; }
    let turned = vec2<f32>(rest.x * 0.6 - rest.y * 0.8, rest.x * 0.8 + rest.y * 0.6);
    let last = crossed_ripples(turned * FINEST_SMALL, vec2<f32>(0.0), cascade_mip(foot * FINEST_SMALL, 2u));
    let three = vec2<f32>(last.x * 0.6 + last.y * 0.8, last.y * 0.6 - last.x * 0.8);
    finest = (two + three * close) * (FINEST_LEANS * close);
    return coarse + finest;
}

// The finest sheet's share of that: what lies under is not bent by it, or a sleeve was in rags.
var<private> finest: vec2<f32>;

// The normal leant by the k-th of the slopes the pixel lost, another each frame.
fn thrown(n: vec3<f32>, lost: f32, frag: vec2<f32>, k: u32) -> vec3<f32> {
    let turn = shadow_turn(frag) + 2.3999632 * f32(k);
    let far = fract(shadow_turn(frag + vec2<f32>(29.0, 43.0)) / 6.2831853 + 0.618034 * f32(k));
    let lean = min(sqrt(-lost * log(max(1.0 - far, 0.02))), 0.5) * MIRROR_THROWN;
    return normalize(vec3<f32>(n.x + cos(turn) * lean * n.y, n.y, n.z + sin(turn) * lean * n.y));
}

// The sky or what is drawn over the face, for an eye under it: under.wgsl puts the water on it.
fn from_under(i: VsOut, v: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let bent = ss_project(i.world - v * 2.0 + vec3<f32>(n.x, 0.0, n.z) * 0.7);
    let uv = select(i.clip.xy * g.screen.zw, clamp(bent.xy, vec2<f32>(0.002), vec2<f32>(0.998)), bent.w > 0.5);
    let z = textureLoad(scene_depth, vec2<i32>(uv * g.screen.xy), 0);
    if (z > 0.0) { return vec4<f32>(textureSampleLevel(scene_color, edge_sampler, uv, 0.0).rgb, 1.0); }
    let up = normalize(vec3<f32>(-v.x + n.x * 0.3, max(-v.y, 0.05), -v.z + n.z * 0.3));
    return hdr_out(sky_with_clouds_rough(up, 0.02));
}

@fragment
fn fs(i: VsOut, @builtin(front_facing) front: bool) -> Seen {
    return Seen(sea_seen(i, front), velocity_of(i.now, i.was));
}

fn sea_seen(i: VsOut, front: bool) -> vec4<f32> {
    // A pixel's longest reach on the water, filtered both ways or glitter streaks when grazing.
    let foot = max(length(dpdx(i.rest)), length(dpdy(i.rest)));
    // Foam keeps its grain at a low look: by the mean of the pixel's two reaches, not its longest.
    let short = min(length(dpdx(i.rest)), length(dpdy(i.rest)));
    let foam_foot = sqrt(foot * max(short, 0.1 * foot));
    foam_reach = vec4<f32>(dpdx(i.rest), dpdy(i.rest));
    let drawn = !capturing();
    // Not over a dry inside in a dry box; a probe's capture is unmasked, to mirror the sea.
    let masked = textureLoad(sea_mask, vec2<i32>(i.clip.xy), 0).r > 0.5 && in_dry_box(i.world);
    if (drawn && (masked || under_her_deck(i.world))) {
        discard;
    }
    let t = g.camera_pos.w;
    let to_eye = g.camera_pos.xyz - i.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let view_z = -(g.view * vec4<f32>(i.world, 1.0)).z;
    let fade = 1.0 - smoothstep(ocean.params.y, ocean.params.z, length(i.world.xz - g.camera_pos.xz));

    // Round her waterline from her plan (ADR 0048), wider and whiter as she pushes into the sea.
    var skirt = hull_skirt(i.world, t);
    let chop = 1.0 + skirt.churn;
    let wake = wakes_at(i.rest, foot);
    // Where the water rests: laid as drawn, her wash slid over the waves. A film keeps that.
    let rides = select(i.rest + sea_contact.stream.xy, i.world.xz, air.eye.w > 0.5);
    let wash = way_wash(rides, foot);
    // Under way, what she beats up is her wash.
    skirt.cover *= (1.0 - wakes_known(i.rest)) * (1.0 - under_way());
    skirt.churn *= 1.0 - under_way();

    // Each cascade from the mip as wide as its reach; the ripples choppier where the sea slaps.
    var slope = vec2<f32>(0.0);
    var stretch = vec2<f32>(0.0);
    // Of its waves alone, without its ripples: the face the foam stands on.
    var broad = vec2<f32>(0.0);
    var caps = Caps(0.0, 0.0, 0.0, 0.0);
    // How high the water stands there on what is thin enough to let the light through.
    var stands = 0.0;
    let gust = gusts(i.rest, t, foot);
    let by_shape = drawn && air.eye.w < 0.5;
    for (var c = 0u; c < 3u; c = c + 1u) {
        let uv = cascade_uv(i.rest, c);
        let lod = cascade_mip(foot, c);
        var d = textureSampleLevel(cascade_deriv, cascade_sampler, uv, i32(c), lod);
        let f = textureSampleLevel(cascade_disp, cascade_sampler, uv, i32(c), lod);
        if (c == 0u) { caps = whitecaps(i.rest, d, f.w, foot); }
        if (by_shape) {
            d = vec4<f32>(leans_by_shape(i.rest, c), d.zw);
        } else if (c == 2u) {
            d = vec4<f32>(crossed_ripples(i.rest, d.xy, lod), d.zw);
        }
        let ruffled = select(1.0, mix(1.0, gust, GUSTS_LIFT), c == 1u && by_shape) * (1.0 - 0.35 * wash.smoothed * f32(c));
        slope += d.xy * select(ruffled, chop * gust * (1.0 - 0.5 * wash.smoothed), c == 2u);
        stretch += d.zw;
        stands += f.y * select(1.0, SWELL_THIN, c == 0u);
        if (c == 1u) { broad = slope; }
    }
    var mirrors = slope;
    if (drawn && air.eye.w < 0.5) {
        let calmed = gust * (1.0 - 0.5 * wash.smoothed);
        let steeper = mix(calmed, STIRRED, smoothstep(0.05, 0.5, max(wake.w, wash.foam)));
        let wide = MIRROR_WIDE * foot;
        let lod = cascade_mip(wide, 2u);
        let one = textureSampleLevel(cascade_deriv, cascade_sampler, cascade_uv(i.rest, 2u), 2, lod).xy;
        mirrors = broad + crossed_ripples(i.rest, one, lod) * chop * calmed + fine_ripples(i.rest, wide) * steeper;
        slope += fine_ripples(i.rest, foam_foot) * steeper;
        finest *= steeper * fade;
    }
    slope *= fade;
    stretch *= fade;
    // The shifted surface's normal: the slopes over how much the shift stretched it.
    let squeeze = max(vec2<f32>(1.0) + stretch, vec2<f32>(0.2));
    var lean = slope / squeeze + wake.yz + ring_slope(i.world.xz, foot);
    let at = i.rest + sea_contact.stream.xy;
    let bow = bow_wave(at, foot);
    if (abs(bow.high) > 0.0005) {
        let e = max(0.12, foot);
        lean += vec2<f32>(bow_wave(at + vec2<f32>(e, 0.0), foot).high - bow.high, bow_wave(at + vec2<f32>(0.0, e), foot).high - bow.high) / e;
    }
    broad = broad * fade / squeeze + lean - slope / squeeze;
    mirrors = mirrors * fade / squeeze + lean - slope / squeeze;
    let n = normalize(vec3<f32>(-lean.x, 1.0, -lean.y));
    let mirror = normalize(vec3<f32>(-mirrors.x, 1.0, -mirrors.y));
    if (!front && drawn) { return from_under(i, v, n); }

    // Slopes too fine for the pixel or faded far off go to roughness (GGX alpha² as variance).
    let all_slopes = ocean.slopes[0].x;
    let cut = slope_variance_under(LOST_AT * select(foot, max(short, CROSSING_KEPT * foot), by_shape));
    var lost = cut + (1.0 - fade * fade) * (all_slopes - cut);
    lost *= (1.0 + 0.5 * (chop * chop - 1.0)) * mix(1.0, gust * gust, 0.7);
    let alpha2 = ocean.params.w * ocean.params.w + lost;
    let alpha = sqrt(alpha2);

    let l = normalize(g.sun_dir.xyz);
    let nv = max(dot(n, v), 1e-3);
    let nl = max(dot(n, l), 0.0);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    // A cloud's shadow, and hers.
    var sun = cloud_sun_shadow(i.world);
    if (drawn && sun > 0.0 && l.y > 0.0 && view_z < g.cascade_splits[3]) {
        sun *= sun_shadow_at(i.world, up, view_z, i.clip.xy);
    }

    // Water that faces the eye hides what is turned from it: mirrored whole, that lay in flat plates.
    let turned = dot(n, v);
    let facing = select(turned, min(-TURNED.x * turned, TURNED.y), turned < 0.0);
    let faces = select(sqrt(facing * facing + FACES_LEAST), nv, air.eye.w > 0.5);
    let bent = select(normalize(n + v * (faces - turned)), n, air.eye.w > 0.5);
    var r = reflect(-v, bent);
    // Rays under the horizon see the sky over the next wave; Lagarde's rough Schlick, F0 0.02.
    r.y = sqrt(r.y * r.y + 0.25 * alpha2);
    let nv_seen = min(sqrt(faces * faces + 0.25 * alpha2), 1.0);
    let fresnel = 0.02 + (max(1.0 - alpha, 0.02) - 0.02) * pow(saturate(1.0 - nv_seen), 5.0);
    var reflection = sky_with_clouds_rough(normalize(r), max(alpha, SKY_BLURRED));
    let night = select(smoothstep(0.0, 0.2, -l.y), 0.0, air.eye.w > 0.5);
    let starlit = reflection * (night * mix(STARLIT.x, STARLIT.y, (1.0 - facing) * (1.0 - facing)));
    var ports = 1.0;
    if (drawn) {
        let filmed = air.eye.w > 0.5;
        var to_her = reflect(-v, mirror);
        to_her.y = sqrt(to_her.y * to_her.y + 0.25 * alpha2);
        let side = hull_mirrored(i.world, normalize(select(to_her, r, filmed)), lost);
        ports = side.ports;
        let rays = select(1u, FILMED_RAYS, filmed);
        let left_out = slope_variance_under(LOST_AT * MIRROR_WIDE * foot);
        let unseen = select(ocean.params.w * ocean.params.w + max(lost, left_out), lost, filmed);
        var seen = vec4<f32>(0.0);
        for (var k = 0u; k < rays; k = k + 1u) {
            var ray = reflect(-v, select(mirror, thrown(n, lost, i.clip.xy, k), filmed));
            ray.y = abs(ray.y) + 0.01;
            let screen = screen_mirrored(i.world, normalize(ray), dist, unseen, side.at);
            seen += vec4<f32>(screen.rgb * screen.a, screen.a) / f32(rays);
        }
        var within = side.within;
        if (!filmed && within > 0.0 && seen.a < 0.99) {
            // Of the looks the picture did not answer, those it does not show to be past her.
            within *= saturate((borne_out(i.world, side.at, unseen) - seen.a) / (1.0 - seen.a));
        }
        reflection = mix(reflection, side.light, within) * (1.0 - seen.a) + seen.rgb;
    }

    // The deep colour lit from under, turning to the scatter colour grazing.
    let sun_up = max(l.y, 0.0);
    let sky_irr = sh_irradiance(up);
    let turbid = 0.2 * (1.0 - nv) * (1.0 - nv);
    let tint = mix(ocean.deep.rgb, ocean.shallow.rgb * 0.3, turbid);
    // Light comes into the water from all round: her shadow on it is never black.
    let sun_in = mix(1.0, sun, 0.8);
    var body = tint * (sky_irr / PI + g.sun_color.rgb * (sun_up * 0.47 / PI * sun_in));
    // Light through a wave's thin top (HDRP's scattering colour), most toward the sun.
    let crest = smoothstep(0.0, 0.45 * max(ocean.wind.z, 0.05), stands * fade + wake.x + max(bow.high, 0.0)) * (1.0 - nv) * (1.0 - 0.5 * nv);
    let forward = pow(max(dot(v, -l), 0.0), 4.0) * smoothstep(0.0, 0.1, l.y);
    // Not through beaten water: full of air it is no clear green glass.
    let beaten_so = select(smoothstep(0.1, 0.6, max(wake.w, max(bow.foam, wash.foam))), 0.0, air.eye.w > 0.5);
    let through = crest * ocean.wind.w * (1.0 - 0.8 * beaten_so);
    body += ocean.shallow.rgb * g.sun_color.rgb * ((forward * 0.1 + sun_up * 0.01) * through * sun_in);
    body += ocean.shallow.rgb * sky_irr / PI * (0.15 * through);

    // Foam lying, breaking, thrown up by what moves in the sea; water full of air glows under it.
    let lying = patch_foam(i.rest + sea_contact.stream.xy, i.rest);
    // Compact where a crest falls: drawn thin as well, it is loose threads.
    let breaking = max(caps.breaks, caps.spent) * min(ocean.shallow.w / CAPS_WHOLE, 1.0);
    var line = 0.0;
    // How far the sea gives way to foam on her plates, and to a bare one.
    var joins = vec2<f32>(0.0);
    // Bubbles drift out a metre or two under its edge: cut off with it, the foam was a decal.
    let fringe = select(wakes_at(i.rest, FRINGE).w, 0.0, air.eye.w > 0.5);
    let beside = max(max(fringe, wake.w), max(wash.foam, bow.foam));
    // By her lines: by what is seen behind, the foam was cut along her bilge and where she ends.
    let at_her = hull_local(i.world);
    let by_lines = select(FAR_FROM_HER, off_her(at_her), drawn && hull_given() && air.eye.w < 0.5);
    let ragged = ragged_by_her(rides, i.rest, t, by_lines);
    if (drawn) {
        let uv = i.clip.xy * g.screen.zw;
        let here = behind_at(uv);
        if (here.w > 0.5) {
            let gap = max(distance(g.camera_pos.xyz, here.xyz) - dist, 0.0);
            let wide = CONTACT_LINE * (0.4 + 1.2 * value_noise(i.rest * 3.1 + t * 0.4)) + 0.5 * foot;
            line = (1.0 - smoothstep(0.0, wide, gap)) * CONTACT_FOAM * (1.0 - smoothstep(40.0, 160.0, dist));
            let laps = value_noise(i.rest * 0.9 + t * 0.25) * 0.7 + value_noise(i.rest * 2.7 - t * 0.3) * 0.6;
            let off = min(off_solid(i.world, uv, here.xyz), gap);
            // Torn, not a collar; and none along her side, whose wash is her skirt's.
            let torn = smoothstep(0.3, 0.7, value_noise(i.rest * 4.3 - t * 0.35) * 0.6 + lying.x * 0.8 + 0.25 * laps);
            let ends = sea_contact.ends;
            let wide_by = abs(at_her.z) - hull_section(at_her.x).x;
            let by_her = hull_given() && at_her.x > ends.x - 8.0 && at_her.x < ends.y + 8.0 && wide_by < 8.0;
            let slaps = smoothstep(WASH_NONE, WASH_WHOLE, ocean.wind.z);
            let reach = WASH * mix(0.12, 1.0, slaps) * laps + 0.5 * foot;
            let wash = (1.0 - smoothstep(0.1, 1.0, off / reach)) * mix(0.35, 1.0, torn);
            line = max(line, select(wash, 0.0, by_her) * (WASH_FOAM * mix(0.3, 1.0, slaps)) * (1.0 - smoothstep(350.0, 900.0, dist)));
            if (by_her && air.eye.w < 0.5) {
                // By her lines too, less what she flares: a hand's or a rivet's edge alone scratched the sea.
                let plates = max(off, wide_by - 0.25) / (JOINS_HER * (0.15 + 1.7 * ragged));
                joins = 1.0 - smoothstep(vec2<f32>(0.25, 0.0), vec2<f32>(1.0, 0.14), vec2<f32>(plates));
                // No deeper than the foam on her goes, and to her plates alone: a fender stands off her.
                let hung = hull_local(here.xyz);
                joins *= (1.0 - smoothstep(0.03, 0.12, foot)) * (1.0 - smoothstep(0.05, 0.11, i.world.y - here.y))
                    * (1.0 - smoothstep(0.10, 0.22, abs(hung.z) - hull_section(hung.x).x));
            }
        }
        let bends = lean - finest / squeeze;
        let seen = seen_through(i.world, v, normalize(vec3<f32>(-bends.x, 1.0, -bends.y)), uv, dist, foot, sun);
        // What is behind beaten water is not seen: her side stood through it as a dark wedge.
        var beaten = max(1.6 * max(wash.air, bow.foam), sea_contact.told.y * hull_near(i.world));
        // Nor her plates through stirred water: the white hem on them was bent into marble.
        if (air.eye.w < 0.5 && hull_given()) {
            let hung = hull_local(seen.at);
            let plates = 1.0 - smoothstep(0.10, 0.25, abs(hung.z) - hull_section(hung.x).x);
            beaten = max(beaten, HEM_HIDDEN * plates * smoothstep(0.0, 0.12, fringe));
        }
        // Bubbles hide what is a hand down: a swimmer's arms lay under the foam as paper shapes.
        let down = max(distance(g.camera_pos.xyz, seen.at) - dist, 0.0);
        let hides = select(1.0 - exp(-WASH_HIDES * smoothstep(0.0, 0.5, max(fringe, wake.w)) * down), 0.0, air.eye.w > 0.5);
        body = mix(seen.light, body, max(max(seen.veil, hides), min(beaten, 1.0)));
    }
    var churned = 0.0;
    if (by_lines < FAR_FROM_HER) {
        // What falls back off her is churned white at her foot: bare, the sea was cut there with a knife.
        let heaps = 0.6 * value_noise(vec2<f32>(hers_in_water(rides).x * 1.1, 0.25 * t + 17.0)) + 0.4 * ragged;
        let reach = CHURNED_WIDE * (0.2 + 1.6 * heaps) + 0.5 * foot;
        churned = smoothstep(0.02, 0.25, beside) * (1.0 - smoothstep(0.15, 1.0, by_lines / reach));
        line = max(line, CHURNED * churned);
    }
    var parts = 0.0;
    if (max(max(wake.w, skirt.cover), wash.foam) > 0.0) { parts = clumped(rides, i.rest, foot); }
    let cover = max(max(max(breaking, lying.x), line), broken_up(max(wake.w, skirt.cover), parts));
    let hers = max(broken_up(wash.foam, parts), bow.foam);
    if (max(cover, hers) > 0.3) { foam_open = opened(i.rest, foam_foot, churned); }
    var clouded = 0.35 + 0.65 * value_noise(i.rest * 1.7 + t * 0.2) * value_noise(i.rest * 0.6 - t * 0.1) * 2.0;
    // A plume, paler where the foam is gathered: blotched by itself, it was a reef under her.
    if (air.eye.w < 0.5) { clouded = 0.62 + 0.22 * parts + 0.16 * (2.0 * value_noise(i.rest * 0.6 - t * 0.1) - 1.0); }
    let stirred = max(max(max(wake.w, bow.foam) * 0.75, wash.air), 0.9 * smoothstep(0.02, 0.6, fringe));
    // Where the window tells her foam, no air past it: ten metres of it round her was a reef.
    let guessed = select(1.0 - wakes_known(i.rest), 1.0, air.eye.w > 0.5);
    var airy = max(max(lying.y, max(breaking * 0.5, CAP_AIRS * caps.air)), max(skirt.churn * SKIRT_PALE * guessed, stirred)) * min(clouded, 1.0);
    // Bubbles hang under it in clouds a hand wide: even, the water between the foam was paint.
    let bubbled = smoothstep(0.05, 0.35, max(wake.w, max(wash.foam, bow.foam)));
    let in_reach = select((1.0 - smoothstep(0.003, 0.012, foam_foot)) * bubbled, 0.0, air.eye.w > 0.5);
    if (in_reach > 0.0 && airy > 0.0) {
        let clouds = value_noise(i.rest * 5.1 - t * 0.15) * 0.45 + value_noise(i.rest * 14.0 + t * 0.2) * 0.33 + value_noise(i.rest * 41.0) * 0.22;
        airy *= mix(1.0, 1.7 * smoothstep(0.25, 0.8, clouds) + 0.25, in_reach);
    }
    // A low sun's gold through it was bottle green.
    let in_air = mix(g.sun_color.rgb, vec3<f32>(dot(g.sun_color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722))), select(AIRED_WHITENS, 0.0, air.eye.w > 0.5));
    // Lit just under its skin, by the way that leans: by the sun's height alone it was flat paint.
    let more = clamp(1.0 + AIRED_LEANS.x * (dot(n, l) - sun_up) / max(sun_up, 0.3), AIRED_LEANS.y, AIRED_LEANS.z);
    let leant = sun_up * select(more, 1.0, air.eye.w > 0.5);
    let pale = AIRED * (sky_irr / PI + in_air * (leant * 0.3 * sun_in)) + body * 0.6;
    // By the eye darker: at its full, it drowned what little the ripples there mirror.
    let milky = select(mix(1.0, AIRED_NEAR, finest_near(foam_foot)), 1.0, air.eye.w > 0.5);
    body = mix(body, pale * milky, airy * 0.6);

    // The sun's glitter: GGX no finer than its disc, all but that near the eye; Smith's masking.
    let smooth_by = select(0.0, 1.0 - smoothstep(FINE_NEAR.x, FINE_NEAR.y, foam_foot), drawn && air.eye.w < 0.5);
    let keen = select(1.0, mix(SUN_KEEN, 1.0, smoothstep(0.03, 0.35, foam_foot)), drawn && air.eye.w < 0.5);
    let a2_sun = mix(alpha2, lost + FINE_ROUGH, smooth_by) * keen + g.sun_dir.w * g.sun_dir.w;
    let hv = normalize(v + l);
    let nh = max(dot(n, hv), 0.0);
    let dd = nh * nh * (a2_sun - 1.0) + 1.0;
    let ggx = a2_sun / (PI * dd * dd);
    let vis = 0.5 / (nl * sqrt(nv * nv * (1.0 - a2_sun) + a2_sun) + nv * sqrt(nl * nl * (1.0 - a2_sun) + a2_sun) + 1e-5);
    let f_sun = 0.02 + 0.98 * pow(saturate(1.0 - dot(v, hv)), 5.0);

    var glitter = ggx * vis * f_sun * nl * sun * mix(1.0, FILMED_GLITTER, air.eye.w);
    if (glitter > 1e-4 && drawn && air.eye.w < 0.5) { glitter *= sparks(i.rest, ggx, foam_foot, t); }
    var col = mix(body, reflection, fresnel) + starlit + g.sun_color.rgb * glitter;
    // A lit ship's long glow (ADR 0042).
    var row = vec3<f32>(0.0);
    if (glow_on()) {
        col += sea_glow(i.world, n, v, alpha, tint, fresnel, ports);
        if (drawn && air.eye.w < 0.5) {
            // No sparks: they were sequins. Farther off by longer ripples, in patches: all were flakes.
            let ruffled = value_noise(i.rest * 0.31 + t * 0.05) * 0.6 + value_noise(i.rest * vec2<f32>(0.9, 1.1) - t * 0.08) * 0.4;
            let long = smoothstep(ROW_LONG.x, ROW_LONG.y, foam_foot) * (1.0 - smoothstep(0.3, 0.7, ruffled));
            let leant_by = mix(lean, broad, ROW_SMOOTHED * long);
            let thrown = lamps_glint(i.world, normalize(vec3<f32>(-leant_by.x, 1.0, -leant_by.y)), v, sqrt(mix(alpha2, lost + FINE_ROUGH, smooth_by) * keen));
            // Little through bubbles: between the strands of torn foam they were confetti.
            row = air.glow_light.rgb * (ports * thrown * (1.0 - ROW_AIRED * bubbled));
        }
    }
    var diffuse = tint * mix(1.0, FILMED_LAMPED, air.eye.w);
    // What her lamps fall on: the foam's own relief where it lies.
    var lamped = n;
    if (max(cover, hers) > 0.002) {
        var flow = skirt.flow;
        // The skirt's alone: slid as well, what the window carries was two pictures blurred into one.
        if (air.eye.w < 0.5) { flow *= smoothstep(0.0, 0.3, skirt.cover); }
        if (dot(flow, flow) < 1e-6) { flow = vec2<f32>(0.0); }
        var foam = Foam(0.0, 0.0, vec2<f32>(0.0), 1.0, 0.0);
        if (drawn && air.eye.w < 0.5 && foam_foot < max(FOAM_DEEP_NEAR.y, FROTH_NEAR.y)) {
            // Her wash's too: on its steep faces the heaps were laid as on flat water.
            let stands_on = face_slope(i.rest, foot);
            foam_slant = slant_over(v, stands_on);
            foam_folds = max(folds_along(i.rest, to_eye, stands_on, foam_reach.xy, foot), folds_along(i.rest, to_eye, stands_on, foam_reach.zw, foot));
        }
        foam_worn = select(0.0, caps.worn, caps.spent > caps.breaks && breaking >= cover);
        if (cover > 0.002) { foam = foam_at(i.rest, flow, t, cover, foam_foot); }
        foam_worn = 0.0;
        if (hers > 0.002) {
            // Her own is drawn out along her: two sheets, one over the other.
            let along = hers_in_water(rides) * vec2<f32>(WAY_DRAWN, 1.0);
            let across = foam_reach;
            foam_reach = vec4<f32>(hull_from_world(across.xy), hull_from_world(across.zw)) * vec4<f32>(WAY_DRAWN, 1.0, WAY_DRAWN, 1.0);
            foam_slant = hull_from_world(foam_slant) * vec2<f32>(WAY_DRAWN, 1.0);
            let own = foam_at(along, vec2<f32>(0.0), 0.0, hers, foam_foot);
            foam_reach = across;
            let turned = hull_to_world_dir(vec3<f32>(own.relief.x * WAY_DRAWN, 0.0, own.relief.y)).xz;
            foam = Foam(1.0 - (1.0 - foam.cover) * (1.0 - own.cover), max(foam.thick, own.thick), foam.relief + turned, min(foam.tone, own.tone), mix(foam.stands, own.stands, own.cover));
        }
        // Its own relief, over a bed it fills where steep: else a ridge's lee is a blue crease.
        let bed = lean / (1.0 + length(lean));
        let nf = normalize(vec3<f32>(-bed.x - foam.relief.x, 1.0, -bed.y - foam.relief.y));
        // Sent on from bubble to bubble the sky's light whitens; at dusk its blue parts shade from gold.
        let greys = mix(FOAM_SKY.x, FOAM_SKY.y, smoothstep(0.15, 0.45, l.y));
        let paled = mix(sky_irr, vec3<f32>(dot(sky_irr, vec3<f32>(0.2126, 0.7152, 0.0722))), select(greys, 0.0, air.eye.w > 0.5));
        let sunlit = select(foam_sun(FOAM_SUN), g.sun_color.rgb, air.eye.w > 0.5);
        // A dip loses the sun before the sky: of one tone all over, it was a sheet of paint.
        let up_heap = 0.5 + 0.5 * foam.stands;
        let heaps = select(FOAM_DIPS * pow(FOAM_TOPS / FOAM_DIPS, vec2<f32>(up_heap)), vec2<f32>(1.0), air.eye.w > 0.5);
        var lit = paled * ((0.75 + 0.25 * foam.thick) * heaps.y) + sunlit * (saturate((dot(nf, l) + FOAM_WRAP) / (1.0 + FOAM_WRAP)) * sun * heaps.x);
        // By her glow too (a film lays none on it): unlit, it lay as dark scum on the shining water.
        if (glow_on() && air.eye.w < 0.5) {
            let to_glow = normalize(glow_nearest(i.world) - i.world + vec3<f32>(0.0, 1e-4, 0.0));
            lit += glow_fluence(i.world) * ((0.35 + 0.65 * max(dot(nf, to_glow), 0.0)) * SEA_GLOW_FOAM * heaps.y);
        }
        let white = FOAM_ALBEDO * foam.tone * select(mix(FOAM_DIPS_TINT, vec3<f32>(1.0), up_heap), vec3<f32>(1.0), air.eye.w > 0.5);
        col = mix(col, white * mix(0.62, 1.0, foam.thick) * lit / PI, foam.cover);
        diffuse = mix(diffuse, min(white * heaps.y, vec3<f32>(0.95)), foam.cover);
        // Foam is no mirror: through its lace the lamps' glints lay on it like confetti.
        row *= 1.0 - smoothstep(0.0, ROW_FOAMED, foam.cover);
        if (air.eye.w < 0.5) { lamped = normalize(mix(n, nf, foam.cover)); }
        // The film of water on its bubbles: matt all over, it is snow (as her rooms', ADR 0494).
        let wet = foam.cover * select(1.0 - smoothstep(FROTH_NEAR.x, FROTH_NEAR.y, foam_foot), 0.0, air.eye.w > 0.5);
        if (wet > 0.0) {
            let h = normalize(l + v);
            let nh = max(dot(nf, h), 0.0);
            let a2 = FOAM_WET * FOAM_WET * FOAM_WET * FOAM_WET;
            let d = nh * nh * (a2 - 1.0) + 1.0;
            let f = 0.02 + 0.98 * pow(saturate(1.0 - dot(v, h)), 5.0);
            let shines = min(a2 / (PI * d * d), FOAM_GLINT_MOST) * f * 0.25;
            col += g.sun_color.rgb * (shines * sun * saturate(dot(nf, l) * 4.0) * wet);
        }
    }
    col += row;
    if (drawn) {
        col += local_light_radiance(i.clip.xy, view_z, i.world, lamped, up, v, vec3<f32>(0.02), diffuse, sqrt(alpha), 1u);
    }

    col = apply_fog(col, i.world);
    // Thin where it laps her, by hands of it here and fingers there: whole, it was cut with a rule.
    if (joins.x > 0.0) {
        let behind = textureSampleLevel(scene_color, edge_sampler, i.clip.xy * g.screen.zw, 0.0).rgb / pre_exposure();
        // No brighter than foam: a glint on a rivet was a white speck on the sea.
        let plate = min(behind, (sky_irr + g.sun_color.rgb) * 0.35 + col);
        // Wide to the foam on it, but no more than a rag to bare plate: else a dark gap opened by her.
        let grey = vec3<f32>(0.2126, 0.7152, 0.0722);
        let whiter = smoothstep(0.85, 1.4, dot(plate, grey) / max(dot(col, grey), 1e-4));
        col = mix(col, plate, mix(joins.y, joins.x, whiter));
    }
    // The last pixels give way to the sky as its pass draws it (clouds, fog), so there is no seam.
    if (v.y >= 0.0) {
        let level = 1.0 - smoothstep(0.0, HORIZON_BLEND * 1.4 * g.screen.w, v.y);
        let blend = level * smoothstep(HORIZON_FROM.x, HORIZON_FROM.y, dist);
        if (blend > 0.0) {
            var sky = sky_radiance(normalize(vec3<f32>(-v.x, 0.0, -v.z)));
            if (drawn) {
                let uv = i.clip.xy * g.screen.zw;
                let clouds = cloud_seen(uv);
                sky = sky_fogged(sky * clouds.a + clouds.rgb, uv);
            }
            col = mix(col, sky, blend);
        }
    }
    return hdr_out(col);
}

const SEA_GLOW_BODY: f32 = 0.24;
const SEA_GLOW_GLINT: f32 = 0.22;
const SEA_GLOW_FOAM: f32 = 0.03;
// Shares of its length over which a film's fades out at each end.
const GLOW_TAPERS: f32 = 0.3;
// In a match it is a row of lamps: how far apart and how wide (m), and how unlike in strength.
const ROW_APART: f32 = 9.0;
const ROW_LAMP: f32 = 0.4;
const ROW_STRONG: vec2<f32> = vec2<f32>(0.35, 1.65);
const ROW_GLINT: f32 = 0.12;
// Metres of her glow's end over which a lamp fades, and the foam's cover by which it throws none.
const ROW_FADES: f32 = 2.0;
const ROW_FOAMED: f32 = 0.5;
// What water full of bubbles takes of it.
const ROW_AIRED: f32 = 0.85;
// The pixel (m) from which the finest ripples shape it less, and by how much at the most.
const ROW_LONG: vec2<f32> = vec2<f32>(0.008, 0.05);
const ROW_SMOOTHED: f32 = 0.55;
// The share of it spread twice as wide: with none, each glint was cut out with scissors.
const ROW_SOFT: f32 = 0.35;

// What of her glow's lamps a ripple throws to the eye: of one long line, it was a tan sheet.
fn lamps_glint(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, alpha: f32) -> f32 {
    let a = air.glow_from.xyz - p;
    let ab = air.glow_to.xyz - air.glow_from.xyz;
    let len = max(length(ab), 1e-3);
    // Each at its own place along her: shared out over what the sea leaves of her, all would jump.
    let starts = select(0.0, hull_local(air.glow_from.xyz).x, hull_given());
    let way = select(1.0, sign(hull_local(air.glow_to.xyz).x - starts), hull_given());
    let r = reflect(-v, n);
    let r_ab = dot(r, ab);
    let t = clamp((dot(r, a) * r_ab - dot(a, ab)) / max(dot(ab, ab) - r_ab * r_ab, 1e-6), 0.0, 1.0);
    let first = floor((starts + way * t * len) / ROW_APART - 0.5);
    let nv = max(dot(n, v), 1e-3);
    let s2 = alpha * alpha;
    var sum = 0.0;
    // Six to each side: of two, far off the Titanic lost a twelfth of her light.
    for (var k = -5; k <= 6; k = k + 1) {
        let at = first + f32(k);
        let along = ((at + 0.5) * ROW_APART - starts) * way;
        // Going under at an end of it, one fades.
        let left = saturate(min(along, len - along) / ROW_FADES);
        if (left <= 0.0) { continue; }
        let to_l = a + ab * (along / len);
        let d2 = max(dot(to_l, to_l), 1e-4);
        let l = to_l / sqrt(d2);
        let nl = dot(n, l);
        if (nl <= 0.0) { continue; }
        let h = normalize(v + l);
        let nh = max(dot(n, h), 0.0);
        // Its keen heart and its soft skirt.
        let wide = min(vec2<f32>(alpha, 2.0 * alpha) + ROW_LAMP / (2.0 * sqrt(d2)), vec2<f32>(1.0));
        let dd = nh * nh * (wide * wide - 1.0) + 1.0;
        let ggx = dot(vec2<f32>(1.0 - ROW_SOFT, 4.0 * ROW_SOFT) * s2 / (PI * dd * dd), vec2<f32>(1.0));
        let vis = 0.5 / (nl * sqrt(nv * nv * (1.0 - s2) + s2) + nv * sqrt(nl * nl * (1.0 - s2) + s2) + 1e-5);
        let f = 0.02 + 0.98 * pow(saturate(1.0 - max(dot(v, h), 0.0)), 5.0);
        sum += left * mix(ROW_STRONG.x, ROW_STRONG.y, foam_hash01(vec2<i32>(i32(at), 77))) * ggx * vis * f * nl / d2;
    }
    return sum * ROW_APART * ROW_GLINT;
}

// The long glow's light out of the water and its glitter (Karis's tube light, ADR 0042).
fn sea_glow(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, alpha: f32, tint: vec3<f32>, fresnel: f32, ports: f32) -> vec3<f32> {
    let to_near = glow_nearest(p) - p;
    // Scattered back from within, it barely follows the ripples it came in by.
    let face = normalize(vec3<f32>(n.x * 0.25, n.y, n.z * 0.25));
    let falling = glow_fluence(p) * max(dot(face, normalize(to_near + vec3<f32>(0.0, 1e-4, 0.0))), 0.0);
    let body = tint * falling * ((1.0 - fresnel) / PI) * SEA_GLOW_BODY;
    if (!capturing() && air.eye.w < 0.5) { return body; }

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
    let f = 0.02 + 0.98 * pow(saturate(1.0 - vh), 5.0);
    // A film sees it from the water, where a line cut short would end in a wall of light.
    let ends = smoothstep(0.0, GLOW_TAPERS, t) * (1.0 - smoothstep(1.0 - GLOW_TAPERS, 1.0, t));
    let candela = air.glow_light.rgb * (len * mix(1.0, ends, air.eye.w));
    return body + candela * (ggx * norm * vis * f * nl / d2 * SEA_GLOW_GLINT * ports);
}

// Waterline foam (ADR 0048): churn 1 - e^(-push / CHURN_SPEED); a Titanic settles at 0.01 m/s.
const SKIRT_WIDTH: f32 = 2.2;
const SKIRT_MOST: f32 = 10.0;
const SKIRT_REST: f32 = 0.5;
const SKIRT_RAGGED: f32 = 0.45;
const CHURN_SPEED: f32 = 0.02;
const RISE_SHARE: f32 = 0.5;
const SKIRT_PALE: f32 = 0.8;
const SKIRT_FLOW: f32 = 0.5;
const SKIRT_FLOW_PERIOD: f32 = 4.0;
// m/s from which sliding foam is wholly the two pictures it turns between.
const FLOW_TURNS: f32 = 0.06;
// Under way: how wide it is at her stem (m), and how much wider for each metre aft.
const SKIRT_STEM: f32 = 0.7;
const SKIRT_OPENS: f32 = 0.14;
const SKIRT_TONGUES: f32 = 1.7;
const OVER_REACH: f32 = 1.5;
const CROSSING: f32 = 0.6;

struct Skirt {
    // cover 0..1, flow the way it streams (world xz, m/s), churn 0..1.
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
    // How far out from her side or ends; under 0 within her lines.
    let d = length(max(vec2<f32>(dx, dz), vec2<f32>(0.0))) + min(max(dx, dz), 0.0);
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
    let v = hull_velocity(p);
    let push = max(-v.y, 0.0) + RISE_SHARE * max(v.y, 0.0) + max(dot(v.xz, outward), 0.0) + hull_meets(q);
    let churn = 1.0 - exp(-push / CHURN_SPEED);
    // Torn out from her as well as along her: by her length alone it is a comb.
    let rag = contact_noise2(vec2<f32>(q.x, d) * 0.21 + 0.05 * t) * 0.6 + contact_noise2(vec2<f32>(q.x, d) * 0.9 - 0.11 * t + 31.0) * 0.4;
    let width = min(mix(SKIRT_WIDTH, SKIRT_MOST, churn) * (1.0 - SKIRT_RAGGED + 2.0 * SKIRT_RAGGED * rag), SKIRT_MOST);
    var band = 1.0 - smoothstep(0.0, width, max(d, 0.0));
    if (dot(sea_contact.stream.zw, sea_contact.stream.zw) > 1e-2 && sea_contact.told.y <= 0.0) {
        // In a film, under way, it opens aft of her stem: none lies ahead of it.
        let aft = ends.y - q.x;
        let opened = clamp(SKIRT_STEM + SKIRT_OPENS * aft, SKIRT_STEM, width);
        // Torn into tongues that run by her with the water: whole, it is a shelf along her side.
        let by = hull_local(vec3<f32>(p.x - sea_contact.stream.x, p.y, p.z - sea_contact.stream.y)).x;
        let torn = contact_noise(by * 0.16) * 0.5 + contact_noise(by * 0.61 + 17.0) * 0.32 + contact_noise(by * 2.3 + 5.0) * 0.18;
        let tongue = opened * mix(1.0, SKIRT_TONGUES * torn, smoothstep(4.0, 30.0, aft));
        band = 1.0 - smoothstep(0.25 * tongue, tongue, max(d, 0.0));
        band *= mix(1.0, smoothstep(0.22, 0.62, torn), smoothstep(4.0, 30.0, aft) * 0.75);
        band *= smoothstep(-0.6, 0.8, aft) * smoothstep(sea_contact.told.x - 8.0, sea_contact.told.x + 0.1, aft + 0.1);
    }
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

// Surface (x) and deep (y); `water` the same place in the water, which may stream by.
fn patch_foam(p: vec2<f32>, water: vec2<f32>) -> vec2<f32> {
    var out = vec2<f32>(0.0);
    let count = u32(ocean.patch_count.x);
    for (var k = 0u; k < count; k = k + 1u) {
        let f = ocean.patches[k];
        let along = f.middle_along.zw;
        let across = vec2<f32>(-along.y, along.x);
        let d = p - f.middle_along.xy;
        let local = abs(vec2<f32>(dot(d, across), dot(d, along)));
        let half = max(f.size_strength.xy * 0.5, vec2<f32>(0.05));
        // A superellipse (1 at the rectangle's edges), its rim wandering by a fifth of its reach.
        let q = local / half;
        if (max(q.x, q.y) >= 1.0) { continue; }
        let r = pow(pow(q.x, PATCH_ROUND) + pow(q.y, PATCH_ROUND) + 1e-6, 1.0 / PATCH_ROUND);
        let rag = value_noise(water * 0.9 + f.middle_along.xy) * 0.6
            + value_noise(water * 2.3 + vec2<f32>(5.2, 1.3)) * 0.4;
        let reach = 0.8 + 0.2 * rag;
        let inside = 1.0 - smoothstep(reach - PATCH_FADE, reach, r);
        out = max(out, f.size_strength.zw * inside);
    }
    return out;
}

struct Foam {
    cover: f32,
    // How thick it lies, and its slopes.
    thick: f32,
    relief: vec2<f32>,
    // How light it is of itself: its bubbles' mouths are darker.
    tone: f32,
    // 1 on a heap's top, -1 in a dip.
    stands: f32,
};

struct Froth {
    // How much later than the mean it tears.
    tears: f32,
    // How open to the sky it lies, about 1: less in a crease or by a heap.
    opens: f32,
    climbs: vec2<f32>,
};

// How far on the water the pixel to the right and the one under it are (`fs` tells it).
var<private> foam_reach: vec4<f32>;

fn turned_reach(cos_by: f32, sin_by: f32) -> vec4<f32> {
    let r = foam_reach;
    return vec4<f32>(r.x * cos_by - r.y * sin_by, r.x * sin_by + r.y * cos_by, r.z * cos_by - r.w * sin_by, r.z * sin_by + r.w * cos_by);
}

// By the pixel's own shape: by one round width, as films keep it, foam seen low was smeared.
fn foam_tap(picture: texture_2d<f32>, p: vec2<f32>, wide: f32, texels: f32, foot: f32, reach: vec4<f32>) -> vec4<f32> {
    if (air.eye.w > 0.5) {
        return textureSampleLevel(picture, cascade_sampler, p / wide, log2(max(foot * texels / wide, 1.0)));
    }
    return textureSampleGrad(picture, foam_sampler, p / wide, reach.xy / wide, reach.zw / wide);
}

// How high its bubbles stand over their mean there (m).
fn froth_stood(p: vec2<f32>, wide: f32) -> f32 {
    let turned = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
    let lod = log2(max(wide * LACE_TEXELS / FROTH_TILE, 1.0));
    let one = textureSampleLevel(foam_froth, cascade_sampler, p / FROTH_TILE, lod).y;
    let other = textureSampleLevel(foam_froth, cascade_sampler, turned / (FROTH_TILE * FROTH_SECOND), max(lod - log2(FROTH_SECOND), 0.0)).y;
    return FROTH_STANDS * ((0.9 * one - 0.5) + FROTH_SECOND * (0.9 * other - 0.5));
}

// How far down a clump's front its finer bubbles are read, or they hung there in curtains.
var<private> froth_down: vec2<f32>;

// Where the eye's ray strikes them: flat, seen from a hand over the water they were hair.
fn froth_struck(p: vec2<f32>, foot: f32, near: f32) -> vec2<f32> {
    let way = foam_slant * (FROTH_MOST * near);
    let long = 2.0 * length(way);
    froth_down = vec2<f32>(0.0);
    if (long <= foot) { return p; }
    let steps = clamp(ceil(long / FROTH_STRIDE), 3.0, FROTH_STEPS);
    let wide = max(foot, 0.4 * long / steps);
    var struck = 1.0;
    var over_was = 0.0;
    var gone_was = -1.0;
    for (var k = 0.0; k <= steps; k = k + 1.0) {
        let gone = 2.0 * k / steps - 1.0;
        let over = -gone * FROTH_MOST - froth_stood(p + way * gone, wide);
        if (over <= 0.0) {
            struck = mix(gone_was, gone, over_was / max(over_was - over, 1e-6));
            break;
        }
        over_was = over;
        gone_was = gone;
    }
    froth_down = foam_slant * ((1.0 + struck) * FROTH_MOST * near / (0.8 + length(foam_slant)));
    return p + way * struck;
}

// Its own picture twice, the second turned and wider: of one alone the holes come round in rows.
fn froth_at(p: vec2<f32>, foot: f32) -> Froth {
    let turned = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
    let one = foam_tap(foam_froth, p - froth_down, FROTH_TILE, LACE_TEXELS, foot, foam_reach);
    let other = foam_tap(foam_froth, turned, FROTH_TILE * FROTH_SECOND, LACE_TEXELS, foot, turned_reach(0.8, 0.6));
    let across = (one.zw - 0.5) * (2.0 * FROTH_STEEPEST);
    let turns = (other.zw - 0.5) * (2.0 * FROTH_STEEPEST);
    // The wider one's bubbles are too large to stand near the eye, and are what is left farther off.
    let off = mix(FROTH_CLUMPS, 1.0, smoothstep(0.0007, 0.0025, foot));
    var out: Froth;
    // Its edge where the ray strikes, its grain lower: moved with that, the clumps were rags.
    out.tears = mix(foam_tap(foam_froth, p, FROTH_TILE, LACE_TEXELS, foot, foam_reach).x, other.x, FROTH_SHARES) - 0.5;
    out.opens = (0.25 + 0.9 * one.y) * mix(1.0, (0.25 + 0.9 * other.y) / 0.75, off) / 0.75;
    out.climbs = across + vec2<f32>(turns.x * 0.8 + turns.y * 0.6, turns.y * 0.8 - turns.x * 0.6) * off;
    // A hand from the eye a texel is wider than a pixel: finer bubbles on those, or it blurred.
    let close = 1.0 - smoothstep(FROTH_CLOSE.x, FROTH_CLOSE.y, foot);
    if (close > 0.0) {
        let finer = foam_tap(foam_froth, (p - froth_down).yx, FROTH_TILE * FROTH_THIRD, LACE_TEXELS, foot, foam_reach.yxwz);
        out.tears += close * 0.16 * (finer.x - 0.5);
        out.opens *= mix(1.0, (0.25 + 0.9 * finer.y) / 0.75, close);
        out.climbs += finer.wz * (2.0 * FROTH_STEEPEST * close) - FROTH_STEEPEST * close;
    }
    return out;
}

fn foam_raft(p: vec2<f32>, foot: f32) -> f32 {
    return textureSampleLevel(foam_picture, cascade_sampler, p / FOAM_TILE, log2(max(foot * LACE_TEXELS / FOAM_TILE, 1.0))).r;
}

// The picture at `p`: rafts broken by finer bubbles, less of them the coarser the pixel.
fn foam_height(p: vec2<f32>, foot: f32) -> f32 {
    let on = p - foam_down;
    let turned = vec2<f32>(on.x * 0.803 - on.y * 0.596, on.x * 0.596 + on.y * 0.803);
    let fine = foam_tap(foam_picture, turned, FOAM_FINE_TILE, LACE_TEXELS, foot, turned_reach(0.803, 0.596)).r;
    let raft = foam_tap(foam_picture, on, FOAM_TILE, LACE_TEXELS, foot, foam_reach).r + foam_lifts;
    // Its bubbles, by which an edge is grain and no line; nothing of them is left some metres off.
    let near = 1.0 - smoothstep(0.004, 0.02, foot);
    let grain = select(0.5, foam_tap(foam_picture, on.yx, FOAM_GRAIN_TILE, LACE_TEXELS, foot, foam_reach.yxwz).r, near > 0.0);
    let laced = 0.5 + 1.25 * (raft * 0.62 + fine * 0.30 + mix(0.5, grain, near) * 0.12 - 0.52);
    if (foam_boils <= 0.0) { return laced; }
    return mix(laced, 0.25 + 0.7 * boiled(p, foot) + 0.25 * (fine - 0.5), foam_boils);
}

// How freshly beaten the foam read here is (`foam_at` tells it): heaps, no lace.
var<private> foam_boils: f32;
// How far down a heap's front it is read, or it hung there in curtains; what of the heap that lost.
var<private> foam_down: vec2<f32>;
var<private> foam_lifts: f32;

// Heaps of three sizes, round above and creased between.
fn boiled(p: vec2<f32>, foot: f32) -> f32 {
    let blurs = smoothstep(0.03, 0.12, foot);
    var small = 0.5;
    if (blurs < 1.0) { small = mix(heaped_by(p * 8.6 + 29.0), 0.5, blurs); }
    return heaped_by(p * 1.3 + 3.0) * 0.4 + heaped_by(p * 3.4 + 17.0) * 0.35 + small * 0.25;
}

fn heaped_by(p: vec2<f32>) -> f32 {
    let off = 2.0 * value_noise(p) - 1.0;
    return min(1.55 * (sqrt(off * off + 0.012) - 0.06), 1.0);
}

// How far she sees a step on the water go, along her and across her.
fn hull_from_world(d: vec2<f32>) -> vec2<f32> {
    return (sea_contact.to_hull * vec4<f32>(d.x, 0.0, d.y, 0.0)).xz;
}

// How far over the water the eye's ray goes for each metre it sinks (`fs` tells it).
var<private> foam_slant: vec2<f32>;
// And how fast that turns back along the water, a metre (`fs` tells it).
var<private> foam_folds: f32;

fn slant_over(v: vec3<f32>, stands_on: vec2<f32>) -> vec2<f32> {
    let face = normalize(vec3<f32>(-stands_on.x, 1.0, -stands_on.y));
    let falls = dot(v, face);
    return (face * falls - v).xz / max(falls, FOAM_SLANT_LEAST);
}

// Of the face foam stands on: the sea's longer waves, and her wash.
fn face_slope(rest: vec2<f32>, foot: f32) -> vec2<f32> {
    let long = textureSampleLevel(cascade_deriv, cascade_sampler, cascade_uv(rest, 0u), 0, cascade_mip(foot, 0u)).xy;
    let short = textureSampleLevel(cascade_deriv, cascade_sampler, cascade_uv(rest, 1u), 1, cascade_mip(foot, 1u)).xy;
    return long + short + wakes_at(rest, max(foot, FOAM_FACE)).yz;
}

// Asked of the water a hand on, not of the next pixel: by that it was speckled.
fn folds_along(rest: vec2<f32>, to_eye: vec3<f32>, stands_on: vec2<f32>, reach: vec2<f32>, foot: f32) -> f32 {
    let on = reach * max(1.0, FOAM_BENDS / max(length(reach), 1e-6));
    let there = face_slope(rest + on, foot);
    let v = normalize(to_eye - vec3<f32>(on.x, dot(stands_on, on), on.y));
    return -dot(slant_over(v, there) - foam_slant, on) / max(dot(on, on), 1e-12);
}

// Of the foam's depth, how high it stands there: as its picture, but for its bubbles.
fn foam_stood(p: vec2<f32>, least: f32, foot: f32) -> f32 {
    var high = 1.15 * foam_raft(p, foot) - 0.075;
    if (foam_boils > 0.0) { high = mix(high, 0.25 + 0.7 * boiled(p, 0.12), foam_boils); }
    return saturate((high - least) / (1.0 - least));
}

// How far on the ray strikes it, and metres down: flat, a heap seen low was a hair.
fn foam_sunk(at: vec2<f32>, later: vec2<f32>, turn: f32, least: f32, foot: f32) -> vec3<f32> {
    let past = smoothstep(FOAM_DEEP_PAST.x, FOAM_DEEP_PAST.y, foot);
    // Lace lies on the water: as deep as a heap, its threads stood up in teeth.
    let heaped = smoothstep(FOAM_DEEP_FROM.x, FOAM_DEEP_FROM.y, 1.0 - least);
    let whole = mix(FOAM_DEEP.x, FOAM_DEEP.y, past) * heaped * (1.0 - smoothstep(FOAM_DEEP_NEAR.x, FOAM_DEEP_NEAR.y, foot));
    // Lower where the water bends: drawn back as fast as it goes on, a heap stood as a column.
    let deep = min(whole, FOAM_FOLD / max(foam_folds, 1e-3));
    if (deep <= 0.001 || dot(foam_slant, foam_slant) <= 0.0) { return vec3<f32>(0.0); }
    let along = vec3<f32>(foam_slant, 1.0) * deep;
    // From as high as a heap can be.
    let first = 1.0 - saturate((FOAM_DEEP_TOP - least) / (1.0 - least));
    let way = length(along.xy) * (1.0 - first);
    let steps = clamp(ceil(way / FOAM_DEEP_STRIDE), 3.0, FOAM_DEEP_STEPS);
    // No finer than a step, or the ray leaps over what it should strike.
    let grain = max(mix(FOAM_DEEP_WIDE.x, FOAM_DEEP_WIDE.y, past), max(foot, way / steps));
    var over_was = 0.0;
    var gone_was = first;
    for (var k = 0.0; k <= steps; k = k + 1.0) {
        let gone = mix(first, 1.0, k / steps);
        var high = foam_stood(at + along.xy * gone, least, grain);
        if (turn > 0.0) { high = mix(high, foam_stood(later + along.xy * gone, least, grain), turn); }
        let over = 1.0 - gone - high;
        if (over <= 0.0) {
            return along * mix(gone_was, gone, over_was / max(over_was - over, 1e-4));
        }
        over_was = over;
        gone_was = gone;
    }
    return along;
}

// A sheet where fresh, lace as it thins; drawn along `flow` in two phases, never stretched.
fn foam_at(p: vec2<f32>, flow: vec2<f32>, t: f32, whole: f32, foot: f32) -> Foam {
    let rides = foam_rides(p, t, FOAM_DRIFT * air.eye.w);
    let phase = fract(t / SKIRT_FLOW_PERIOD);
    var at = rides - flow * ((phase - 0.5) * SKIRT_FLOW_PERIOD);
    let step = max(0.015, foot);
    let near_eye = 1.0 - smoothstep(FROTH_NEAR.x, FROTH_NEAR.y, foot);
    foam_boils = select(BOILS_MOST * smoothstep(BOILS.x, BOILS.y, whole) * (1.0 - near_eye), 0.0, air.eye.w > 0.5);
    var later = rides - flow * ((fract(phase + 0.5) - 0.5) * SKIRT_FLOW_PERIOD) + vec2<f32>(3.3, 1.9);
    var turn = select(0.0, abs(2.0 * phase - 1.0), any(flow != vec2<f32>(0.0)));
    // By how fast it slides: whole from the least on, it cut the foam along a ruled line.
    if (air.eye.w < 0.5) { turn *= smoothstep(0.0, FLOW_TURNS, length(flow)); }
    // As if whole: by what is open here and there, the ray would bend round each hole.
    let sunk = foam_sunk(at, later, turn, 1.05 - 1.15 * whole, foot);
    let cover = whole * (1.0 - foam_open * smoothstep(0.3, 0.8, whole));
    let least = 1.05 - 1.15 * cover;
    at += sunk.xy;
    later += sunk.xy;
    // None where it is looked at square on: a front has no down there, and foam turned round it.
    foam_down = foam_slant * (sunk.z / (0.8 + length(foam_slant)));
    let wide = max(FOAM_DEEP_WIDE.y, foot);
    foam_lifts = 0.0;
    if (sunk.z > 0.0) { foam_lifts = foam_raft(at, wide) - foam_raft(at - foam_down, wide); }
    var here = foam_height(at, foot);
    var east = foam_height(at + vec2<f32>(step, 0.0), foot);
    var south = foam_height(at + vec2<f32>(0.0, step), foot);
    if (turn > 0.0) {
        if (sunk.z > 0.0) { foam_lifts = foam_raft(later, wide) - foam_raft(later - foam_down, wide); }
        here = mix(here, foam_height(later, foot), turn);
        east = mix(east, foam_height(later + vec2<f32>(step, 0.0), foot), turn);
        south = mix(south, foam_height(later + vec2<f32>(0.0, step), foot), turn);
    }
    let blur = smoothstep(0.02, 0.5, foot);
    var edge = max(mix(0.17, 0.5, blur), WORN_EDGE * foam_worn);
    var f: Foam;
    var froth = Froth(0.0, 1.0, vec2<f32>(0.0));
    let bumps = vec2<f32>(east - here, south - here);
    let near = select(1.0 - smoothstep(FROTH_NEAR.x, FROTH_NEAR.y, foot), 0.0, air.eye.w > 0.5);
    f.stands = 0.0;
    if (air.eye.w < 0.5) {
        // Over the mean of the picture a hand and a stride round it, on `foam_height`'s scale.
        let hand = foam_raft(at, max(FOAM_SWELLS.x, foot));
        let stride = foam_raft(at, max(FOAM_SWELLS.y, foot));
        let laces = clamp((here - 0.1125 - 0.775 * hand) * 2.4 + (hand - stride) * 1.6, -1.0, 1.0);
        // Near the eye by its own creases: by these soft ones it was cloud.
        f.stands = mix(laces, clamp((here - 0.53) * 5.0, -1.0, 1.0), foam_boils) * (1.0 - 0.7 * near);
    }
    if (near > 0.0) {
        // A bubble's face is seen square on: by the flat water's long reach it was smeared along it.
        let flat_reach = foam_reach;
        let longs = vec2<f32>(length(foam_reach.xy), length(foam_reach.zw));
        let most = FROTH_LONGEST * min(longs.x, longs.y);
        foam_reach *= vec4<f32>(min(vec2<f32>(1.0), most / max(longs, vec2<f32>(1e-6))).xx, min(vec2<f32>(1.0), most / max(longs, vec2<f32>(1e-6))).yy);
        // Some metres off only what is heaped stands, and less: all as tall, lace was fingers.
        let far_up = FROTH_FAR * mix(FROTH_LOW, 1.0, smoothstep(0.0, FROTH_HEAPED, here - least));
        let tall = near * mix(1.0, far_up, smoothstep(FROTH_FALLS.x, FROTH_FALLS.y, foot));
        froth = froth_at(froth_struck(at - foam_down, foot, tall), foot);
        foam_reach = flat_reach;
        f.stands = clamp(f.stands + near * 1.6 * (froth.opens - 1.0), -1.0, 1.0);
        here += near * FROTH_TEARS * froth.tears;
        edge = mix(edge, max(FROTH_EDGE, WORN_EDGE * foam_worn), near);
    }
    let lies = smoothstep(least - edge, least + edge, here);
    f.thick = clamp((here - least) * 1.5, 0.0, 1.0);
    f.cover = lies * mix(0.35, 0.95, smoothstep(0.1, 0.8, cover) * (0.4 + 0.6 * f.thick)) * smoothstep(0.0, 0.08, cover);
    f.tone = 1.0;
    if (near > 0.0) {
        // Whole where it is heaped; at its rim one bubble deep, and past that a breath of them.
        let whole_so = lies * mix(0.7, 1.0, smoothstep(0.0, 0.3, f.thick));
        let film = mix(0.1, WORN_FILM, foam_worn) * smoothstep(least - 0.3, least, here);
        f.cover = mix(f.cover, max(whole_so, film) * 0.97 * smoothstep(0.0, 0.08, cover), near);
        f.tone = mix(1.0, clamp(froth.opens, 0.35, 1.15), near);
    }
    f.cover *= mix(1.0, WORN_LEAST, foam_worn);
    // Heaps as well as bubbles: what is white is lit and shaded across, or it lies like paint.
    let heap = max(FOAM_HEAPS, 2.0 * foot);
    let heaped = vec2<f32>(foam_raft(at + vec2<f32>(heap, 0.0), heap) - foam_raft(at - vec2<f32>(heap, 0.0), heap), foam_raft(at + vec2<f32>(0.0, heap), heap) - foam_raft(at - vec2<f32>(0.0, heap), heap));
    f.relief = bumps * (mix(0.024, BOILS_HIGH, foam_boils) / step) * (1.0 - blur) + heaped * (0.10 / heap) * lies * smoothstep(0.3, 0.9, cover);
    f.relief += froth.climbs * (FROTH_HIGH * near * lies);
    // Light goes round in it: steep and unlit, its far sides were stains.
    f.relief /= 1.0 + near * length(f.relief);
    return f;
}
