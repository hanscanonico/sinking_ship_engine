//! Where each seat stands this frame, and whether that is under cover.

use super::climbs::Climbs;
use crate::seen::{Between, Seen};
use crate::view;
use drawing::first_person_arms::HeldRing;
use drawing::inside::Indoors;
use drawing::seat_place;
use glam::{Mat4, Quat, Vec2, Vec3};
use shoal_render::Wave;
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::match_state::MatchState;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::ship_pose::ShipPose;
use sim::snapshot_field::{field, Snapshot};
use std::sync::Arc;

/// Metres over its feet a seat's head is looked at by the others.
pub(super) const HEAD: f32 = 1.6;

#[derive(Clone, Debug)]
pub struct Stand {
    pub seat: usize,
    pub piece: Mat4,
    /// In the piece's space (`seat_place::stands`).
    pub feet: Vec3,
    pub stands: Quat,
    pub entry: Arc<Snapshot>,
    /// Over a swimmer's feet (`seat_place::sea_over`), swell and all in the open.
    pub sea: f32,
    pub inside: bool,
    /// In the piece's space.
    pub up: Vec3,
    /// On its feet, on her decks, on her first piece: her walls hold its head back.
    pub held: bool,
    /// In the water, square to her decks, by her first piece: her walls stop it too.
    pub swims: bool,
    /// The seat looked out of: drawn in her mirrors alone (ADR 0189).
    pub own: bool,
    /// The lifebuoy it holds, in the world.
    pub ring: Option<HeldRing>,
    pub climbs: Option<Climbs>,
}

/// The seat looked out of is one, though not drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub seat: usize,
    pub at: Vec3,
    pub shoving: bool,
}

pub(super) fn inside_at(
    then: &Seen,
    now: &Seen,
    indoors: Option<&Indoors>,
    seat: usize,
    alpha: f64,
) -> bool {
    let (feet, _) = view::seat_between(then, now, seat, alpha);
    let pose = now.pose.of_piece(now.seats[seat].piece);
    stands_covered(&pose, indoors, sim::Vec3::new(feet.x, feet.y, feet.z))
}

/// Its own arms are lit where its eye is: a swimmer's feet hang in another space as she heels.
pub(super) fn eye_inside(
    (then, now): (&Seen, &Seen),
    indoors: Option<&Indoors>,
    seat: usize,
    alpha: f64,
    eye: Vec3,
) -> bool {
    let piece = now.seats[seat].piece;
    let (at, turn) = view::place(then, now, piece, alpha);
    let in_her = turn.inverse() * (eye.as_dvec3() - at);
    let at = sim::Vec3::new(in_her.x, in_her.y, in_her.z);
    covered(&now.pose.of_piece(piece), indoors, at)
}

/// Lit as her inside is, by her lamps: as her faces there are sorted (`drawing::cover`).
pub(crate) fn covered(pose: &ShipPose, indoors: Option<&Indoors>, at: sim::Vec3) -> bool {
    !pose.levels.is_empty() && drawing::inside::inside(indoors, pose.cells.as_deref(), at)
}

/// Metres: a deck is the top of the cell below it, so feet on it fall either side by a rounding.
const COVER_OVER_FEET: f64 = 0.5;

/// Whether what stands at `feet` is under cover, read clear of the deck it stands on.
pub(crate) fn stands_covered(pose: &ShipPose, indoors: Option<&Indoors>, feet: sim::Vec3) -> bool {
    covered(
        pose,
        indoors,
        feet + sim::Vec3::new(0.0, COVER_OVER_FEET, 0.0),
    )
}

/// Each body and its head moved by its seat's metres of `lifts`, in its piece's space.
pub(super) fn ride_steps(stands: &mut [Stand], heads: &mut [Head], lifts: &[Vec3]) {
    for stand in stands {
        let lift = lifts.get(stand.seat).copied().unwrap_or(Vec3::ZERO);
        if lift == Vec3::ZERO {
            continue;
        }
        stand.feet += lift;
        if let Some(head) = heads.iter_mut().find(|head| head.seat == stand.seat) {
            head.at += stand.piece.transform_vector3(lift);
        }
    }
}

/// Heads include `hidden`'s; a body the eye is inside is not stood: it would fill the view.
pub(super) fn stands(
    between: Between,
    rules: &BrawlRules,
    count: usize,
    hidden: Option<usize>,
    borne: &[f32],
    eye: Option<Vec3>,
    indoors: Option<&Indoors>,
) -> (Vec<Stand>, Vec<Head>) {
    let Between { then, now, alpha } = between;
    let entries = field(&now.snapshot, "seats").as_records().clone();
    let mut stands = Vec::new();
    let mut heads = Vec::new();
    for seat in 0..now.seats.len().min(then.seats.len()).min(count) {
        let shown = &now.seats[seat];
        if shown.body == PlayerBody::Out {
            continue;
        }
        let Some(entry) = MatchState::entry_of(&entries, seat as i32) else {
            continue;
        };
        let (at, turn) = view::place(then, now, shown.piece, alpha);
        let (feet, facing) = view::seat_between(then, now, seat, alpha);
        let piece = view::matrix(at, turn);
        let world = piece.transform_point3(feet.as_vec3());
        let shoving = matches!(
            PlayerAction::from_i32(field(&entry, "action").as_i32()),
            Some(PlayerAction::Windup | PlayerAction::Charge | PlayerAction::Active)
        );
        heads.push(Head {
            seat,
            at: world + (Vec3::Y * HEAD),
            shoving,
        });
        let own = Some(seat) == hidden;
        let turned = seat_place::stands(shown.up, facing);
        // On a slope it is drawn between square to her deck and upright.
        let square = piece.transform_vector3(turned * Vec3::Y);
        let filled = |eye: Vec3, along: Vec3| {
            let (radius, height) = (rules.body_radius as f32, rules.body_height as f32);
            drawing::eye::inside_body(eye, world, along, radius, height)
        };
        if !own
            && eye.is_some_and(|eye| {
                filled(eye, square.normalize_or(Vec3::Y)) || filled(eye, Vec3::Y)
            })
        {
            continue;
        }
        let piece_pose = now.pose.of_piece(shown.piece);
        let sim_feet = sim::Vec3::new(feet.x, feet.y, feet.z);
        let inside = stands_covered(&piece_pose, indoors, sim_feet);
        let mut sea = seat_place::sea_over(
            &piece_pose,
            shown.up,
            sim_feet,
            rules.swim_depth,
            rules.body_height,
        );
        if shown.body == PlayerBody::Swimming {
            sea += borne.get(seat).copied().unwrap_or(0.0);
        }
        let on_her = shown.piece <= 0 && shown.up == Up::Deck as i32;
        stands.push(Stand {
            seat,
            piece,
            feet: feet.as_vec3(),
            stands: turned,
            entry,
            sea,
            inside,
            up: (turn.inverse() * glam::DVec3::Y).as_vec3(),
            held: on_her && shown.body == PlayerBody::Grounded,
            swims: on_her && shown.body == PlayerBody::Swimming,
            own,
            ring: None,
            climbs: None,
        });
    }
    (stands, heads)
}

/// `OceanSettings::height_at` with the waves' list made once a frame, not at each place.
pub fn swell(waves: &[Wave], xz: Vec2, clock: f32) -> f32 {
    waves
        .iter()
        .map(|w| w.amplitude * (w.k * w.dir.dot(xz) - w.omega * clock + w.phase).sin())
        .sum()
}
