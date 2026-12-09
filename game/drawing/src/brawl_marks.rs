//! The brawl's marks on the deck, drawn from two snapshots (Unity's `BrawlMarks`; the Godot
//! game's BrawlMarks): where a body braces, its boots scuff the planks over the arc its brace
//! covers — a soft smudge of dark wood dust, skid marks dragged in toward the feet and a pale
//! crescent of torn grain at its far edge. A decal laid down onto her decks in her plane, in her
//! ship space so it follows her pose; on a flat floor alone, never on a stair, never under the
//! sea, never once she has broken. It reaches past the body where the floor runs on, and shrinks
//! back toward the body's own edge rather than run through a wall, over a railing or off the
//! floor's edge (`Surfaces`), fitted again only as the planted body is moved or turns. One to a
//! seat, shown while it braces; never on the seat whose eyes the view is in. Presentation only.
//!
//! **Client glue.** At load, make the scuffs' texture once from `picture(PICTURE_SIZE,
//! brace_arc_deg in radians)` (RGBA8, row 0 along the facing's back, straight alpha; clamped,
//! bilinear) and a decal material over it: albedo at full strength, smoothness
//! `SCUFF_SMOOTHNESS` weighted by its alpha, fading out between 60° and 88° off the decal's
//! axis, projected only onto the trodden-deck layer. Each frame, for each seat, call `show`
//! with its snapshot entry (`Braced::of`), the piece and frame its body is drawn in, its feet
//! in ship space and its facing as drawn; while `decal(seat)` is some, project it down onto
//! the deck at `at` (ship space, under her node), its picture's up along `ahead`, `size`
//! across and `2 * DEPTH` deep.

use crate::maths::smoothstep_f64;
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::player_state::PlayerBody;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::snapshot_field::Snapshot;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;
use std::f64::consts::PI;

/// How far the scuffs reach from the middle of the feet at most, in metres, and as shares of
/// that: where the smudge starts, its darkest ring, and its far edge.
pub const SCUFF_REACH: f64 = 0.8;
pub(crate) const SCUFF_FROM: f64 = 0.3;
pub(crate) const SCUFF_DEEPEST: f64 = 0.55;
pub const SCUFF_TO: f64 = 1.0;
/// The smudge's opacity at its darkest, the skid marks' and the crescent's.
pub(crate) const SMUDGE_ALPHA: f64 = 0.45;
pub(crate) const SKID_ALPHA: f64 = 0.7;
pub(crate) const DUST_ALPHA: f64 = 0.65;
/// How far in from either end of the arc a band fades out, as a share of the arc.
pub const FEATHER: f64 = 0.3;
/// Skid marks across the arc, as shares of it, how wide each is at its widest, in metres, and
/// between which shares of the reach each runs.
pub(crate) const SKIDS: [f64; 5] = [0.18, 0.36, 0.5, 0.64, 0.82];
pub(crate) const SKID_WIDTH: f64 = 0.035;
pub(crate) const SKID_FROM: f64 = 0.35;
pub(crate) const SKID_TO: f64 = 0.85;
/// The crescent's depth, as a share of the reach; pulled in by as much as `DUST_RAGGED` of the
/// reach and thinned by as much as `DUST_THIN` between its clumps.
pub(crate) const DUST_DEPTH: f64 = 0.2;
pub(crate) const DUST_RAGGED: f64 = 0.05;
pub(crate) const DUST_THIN: f64 = 0.9;
/// Reaches tried as the scuffs are fitted; how far a planted body is moved, in metres, or
/// turned, in radians, before they are fitted again; how near the floor at the scuffs' edge must
/// lie to the feet's height for the floor to run on.
pub(crate) const FITS: i32 = 4;
pub(crate) const REFIT_MOVE: f64 = 0.05;
pub(crate) const REFIT_TURN: f64 = 0.1;
pub(crate) const FLOOR_STEP: f64 = 0.02;
/// How many pixels the picture is across: it covers twice the reach, the feet at its middle.
pub const PICTURE_SIZE: usize = 256;
/// How deep over and under the feet the decal reaches, in metres.
pub const DEPTH: f32 = 0.15;
/// The scuffs' dark wood dust and the pale torn grain (sRGB bytes).
pub(crate) const SCUFF: [u8; 3] = [0x2b, 0x1d, 0x14];
pub(crate) const SCUFF_DUST: [u8; 3] = [0xe9, 0xd3, 0xa8];
/// How smooth scuffed planks are: dry and matte.
pub const SCUFF_SMOOTHNESS: f32 = 0.15;

/// What a seat's snapshot entry says of its body, as the marks read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Braced {
    pub bracing: bool,
    pub out: bool,
    pub state: i32,
    pub surface: i32,
}

impl Braced {
    /// A seat's entry of a snapshot.
    pub fn of(entry: &Snapshot) -> Braced {
        Braced {
            bracing: entry["bracing"].as_bool(),
            out: entry["out"].as_bool(),
            state: entry["state"].as_i32(),
            surface: entry["surface"].as_i32(),
        }
    }
}

/// A seat's decal this frame: where it lies in her ship space, the way its picture's up runs
/// (level, unit), and how far across it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decal {
    pub at: Vec3,
    pub ahead: Vec3,
    pub size: f32,
}

pub struct BrawlMarks {
    rules: BrawlRules,
    shown: Vec<bool>,
    fitted_at: Vec<Vec3>,
    fitted_facing: Vec<f64>,
    fits: Vec<f64>,
    decals: Vec<Option<Decal>>,
}

impl BrawlMarks {
    /// One mark to each seat.
    pub fn new(seats: usize, rules: &BrawlRules) -> BrawlMarks {
        let mut marks = BrawlMarks {
            rules: rules.clone(),
            shown: vec![false; seats],
            fitted_at: vec![Vec3::ZERO; seats],
            fitted_facing: vec![f64::INFINITY; seats],
            fits: vec![1.0; seats],
            decals: vec![None; seats],
        };
        marks.clear();
        marks
    }

    /// How many marks there are: one to a seat.
    pub fn count(&self) -> usize {
        self.shown.len()
    }

    /// Whether a seat's mark is shown now.
    pub fn shown(&self, seat: usize) -> bool {
        self.shown[seat]
    }

    /// The share of `SCUFF_REACH` a seat's mark was last fitted to.
    pub fn fit(&self, seat: usize) -> f64 {
        self.fits[seat]
    }

    /// A seat's decal, while it is shown.
    pub fn decal(&self, seat: usize) -> Option<Decal> {
        self.decals[seat]
    }

    /// A seat's mark as the snapshots have its body drawn: its entry now, the piece and frame
    /// it stands in, its feet in ship space and its facing as drawn, and whether its eyes are
    /// the view's; the whole ship's surfaces, and her pose now. Whether it is shown.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        seat: i32,
        entry: &Braced,
        piece: i32,
        up: i32,
        feet: Vec3,
        facing: f64,
        eyes: bool,
        surfaces: &Surfaces,
        pose: &ShipPose,
    ) -> bool {
        if seat < 0 || seat as usize >= self.shown.len() {
            return false;
        }

        let seat = seat as usize;
        let was_shown = self.shown[seat];
        let shown =
            piece == 0 && up == Up::Deck as i32 && !eyes && scuffed(entry, feet, surfaces, pose);
        self.shown[seat] = shown;
        if !shown {
            self.decals[seat] = None;
            return false;
        }

        let turned = SimMath::angle_difference(facing, self.fitted_facing[seat]).abs() > REFIT_TURN;
        if !was_shown || turned || feet.distance_to(self.fitted_at[seat]) > REFIT_MOVE {
            self.fitted_at[seat] = feet;
            self.fitted_facing[seat] = facing;
            self.fits[seat] = fitted(feet, facing, entry.surface, surfaces, &self.rules);
        }

        self.decals[seat] = Some(Decal {
            at: feet,
            ahead: ahead(facing),
            size: (2.0 * SCUFF_REACH * self.fits[seat]) as f32,
        });
        true
    }

    /// Every mark gone, to be fitted afresh: a replay sought.
    pub fn clear(&mut self) {
        for seat in 0..self.shown.len() {
            self.shown[seat] = false;
            self.fitted_facing[seat] = f64::INFINITY;
            self.fits[seat] = 1.0;
            self.decals[seat] = None;
        }
    }
}

/// Her way ahead at a yaw, level (Unity's `Axes.Ahead`).
pub fn ahead(yaw: f64) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, yaw.sin())
}

/// Whether the body of a seat's entry, its feet drawn at a point of ship space, scuffs the
/// floor: bracing, standing on a floor that is not a stair, and out of the sea under the pose.
pub fn scuffed(entry: &Braced, feet: Vec3, surfaces: &Surfaces, pose: &ShipPose) -> bool {
    entry.bracing
        && !entry.out
        && entry.state == PlayerBody::Grounded as i32
        && !surfaces.is_ramp(entry.surface)
        && !surfaces.wet(feet, pose)
}

/// The share of `SCUFF_REACH` the scuffs of a body planted at its feet on a surface, facing a
/// way, reach without running through a wall, over a railing or off the floor's edge: the
/// furthest of `FITS` tried, and the body's own radius when none will.
pub fn fitted(
    feet: Vec3,
    facing: f64,
    surface: i32,
    surfaces: &Surfaces,
    rules: &BrawlRules,
) -> f64 {
    let half_arc = rules.brace_arc_deg * PI / 180.0;
    for step in 0..FITS {
        let reach = SimMath::lerp(
            SCUFF_REACH,
            rules.body_radius,
            step as f64 / (FITS - 1) as f64,
        );
        let clear = (0..3).all(|side| {
            let end = feet + ahead(facing + (side - 1) as f64 * half_arc) * reach;
            !surfaces.blocked(feet, end, rules.body_height, rules.step_height)
                && !surfaces.railed(feet, end, surface, rules)
                && surfaces.under(end, FLOOR_STEP, -1) != Surfaces::NONE
        });
        if clear {
            return reach / SCUFF_REACH;
        }
    }

    rules.body_radius / SCUFF_REACH
}

/// The scuffs' picture, a square of pixels a side, row by row: twice the reach across, the feet
/// at its middle and the facing up it, its brace covering a half arc either side of that, in
/// radians. Its colour is the dust's, its alpha how thick it lies.
pub fn picture(size: usize, half_arc: f64) -> Vec<[u8; 4]> {
    let mut pixels = Vec::with_capacity(size * size);
    for row in 0..size {
        for column in 0..size {
            let across = 2.0 * (column as f64 + 0.5) / size as f64 - 1.0;
            let along = 2.0 * (row as f64 + 0.5) / size as f64 - 1.0;
            pixels.push(at(along, across, half_arc));
        }
    }

    pixels
}

/// The scuffs at a point, in shares of the reach along the body's facing and across it: the
/// smudge, the skid marks over it and the crescent over them.
pub fn at(along: f64, across: f64, half_arc: f64) -> [u8; 4] {
    let clear = [SCUFF[0], SCUFF[1], SCUFF[2], 0];
    let reach = (along * along + across * across).sqrt();
    let angle = across.atan2(along);
    if reach >= SCUFF_TO || angle.abs() >= half_arc {
        return clear;
    }

    let share = (angle + half_arc) / (2.0 * half_arc);
    let fade = smoothstep_f64(0.0, FEATHER, share.min(1.0 - share));
    let mut rgba = [0.0; 4];
    over(
        &mut rgba,
        SCUFF,
        SMUDGE_ALPHA * band(reach, SCUFF_FROM, SCUFF_DEEPEST, SCUFF_TO) * fade,
    );
    for skid_at in SKIDS {
        over(
            &mut rgba,
            SCUFF,
            SKID_ALPHA * skid(along, across, 2.0 * skid_at * half_arc - half_arc),
        );
    }

    let clump = clump(share);
    let dust = band(
        reach + DUST_RAGGED * clump,
        SCUFF_TO - DUST_DEPTH,
        SCUFF_TO - DUST_DEPTH * 0.5,
        SCUFF_TO,
    );
    over(
        &mut rgba,
        SCUFF_DUST,
        DUST_ALPHA * dust * fade * (1.0 - DUST_THIN * clump),
    );
    let [r, g, b, a] = rgba;
    if a <= 0.0 {
        return clear;
    }

    [byte(r / a), byte(g / a), byte(b / a), byte(a * 255.0)]
}

/// How thin the dust lies a share of the way round the arc, 0…1: a few soft clumps of unequal
/// size, the same every brace.
pub(crate) fn clump(share: f64) -> f64 {
    let wave = (share * 17.0 + (share * 7.0).sin() * 1.6).sin() * 0.6 + (share * 41.0).sin() * 0.4;
    (0.5 + 0.5 * wave).clamp(0.0, 1.0)
}

fn band(reach: f64, from: f64, deepest: f64, to: f64) -> f64 {
    if reach <= from || reach >= to {
        0.0
    } else if reach < deepest {
        smoothstep_f64(from, deepest, reach)
    } else {
        smoothstep_f64(to, deepest, reach)
    }
}

fn skid(along: f64, across: f64, angle: f64) -> f64 {
    let (sin, cos) = angle.sin_cos();
    let on = along * cos + across * sin;
    let off = across * cos - along * sin;
    let t = (on - SKID_FROM) / (SKID_TO - SKID_FROM);
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }

    let taper = 1.0 - (2.0 * t - 1.0).abs();
    let half = SKID_WIDTH * 0.5 * taper / SCUFF_REACH;
    let side = off.abs() / half;
    if side >= 1.0 {
        0.0
    } else {
        taper * (1.0 - side * side)
    }
}

/// A colour laid over what is under it at an opacity, kept as premultiplied sums.
fn over(rgba: &mut [f64; 4], colour: [u8; 3], alpha: f64) {
    if alpha <= 0.0 {
        return;
    }

    let under = 1.0 - alpha;
    for channel in 0..3 {
        rgba[channel] = colour[channel] as f64 * alpha + rgba[channel] * under;
    }

    rgba[3] = alpha + rgba[3] * under;
}

fn byte(value: f64) -> u8 {
    // C#'s Math.Round: to even.
    value.round_ties_even().clamp(0.0, 255.0) as u8
}
