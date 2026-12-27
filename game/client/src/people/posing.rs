//! One seat's figure posed: its clips, then all that holds a body off what is about it, in order.

use super::bones::{blend, over_legs, Bones, Marks};
use super::crowd::{Crowd, Shown};
use super::holds::on_ring;
use super::posture::{
    drawn_in, held_or_eased, out_of_body, parted, Posture, MOST_GIVEN, WRIST_OFF,
};
use super::stands::{Stand, HEAD};
use crate::grasp::{self, Reach};
use drawing::axes::{point, to_sim};
use drawing::figure_detail::Detail;
use drawing::figure_move::FigureMove;
use drawing::foot_hold::FootHolds;
use drawing::grand_stair::Grand;
use drawing::seat_figure::FigureFrame;
use drawing::underfoot::Underfoot;
use glam::{Mat4, Quat, Vec3};
use shoal_asset::figure::Figure;
use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;

/// Metres a second a figure stood back from a wall comes forward once nothing holds it.
pub(super) const BACK_EASE: f32 = 2.0;

/// Metres a second a head moves out of another's way, and back.
const GIVES_AT: f32 = 4.0;

/// Metres between two bodies' feet past which their heads never meet.
const HEADS_REACH: f32 = 1.8;

/// Metres between two bodies' feet past which an arm of one never meets the other.
const ARMS_REACH: f32 = 2.0;

/// Metres an ankle and a shoulder are kept off a wall, and from an ankle up to its knee.
const ANKLE_OFF: f32 = 0.08;
const SHOULDER_OFF: f32 = 0.03;
const TO_KNEE: f32 = 0.4;

/// The whole ship's surfaces, on her decks' frame, under her pose.
pub struct Walls<'a> {
    pub surfaces: &'a Surfaces,
    pub stairs: &'a Grand,
    pub laid: &'a Underfoot,
    pub pose: &'a ShipPose,
}

impl Walls<'_> {
    /// The level move that keeps a crown over `feet` this side of them.
    pub(super) fn hold(&self, feet: Vec3, crown: Vec3) -> Vec3 {
        let (feet, crown) = (to_sim(feet), to_sim(crown));
        point(drawing::eye_hold::crown_held(
            self.surfaces,
            self.pose,
            feet,
            crown,
        ))
    }

    pub(super) fn hold_limb(&self, feet: Vec3, joint: Vec3, off: f32) -> Vec3 {
        let (feet, joint) = (to_sim(feet), to_sim(joint));
        let off = f64::from(off);
        point(drawing::eye_hold::limb_held(
            self.surfaces,
            self.pose,
            feet,
            joint,
            off,
        ))
    }

    /// The same for an ankle, by a wall that is there at its knee too: a step or a sill is none.
    fn hold_foot(&self, feet: Vec3, ankle: Vec3) -> Vec3 {
        let low = self.hold_limb(feet, ankle, ANKLE_OFF);
        if low == Vec3::ZERO {
            return low;
        }
        let high = self.hold_limb(feet, ankle + Vec3::Y * TO_KNEE, ANKLE_OFF);
        if high.length_squared() < low.length_squared() {
            high
        } else {
            low
        }
    }

    /// Her floor under a foot of the body at `feet`, what lies on it too.
    fn floor(&self, feet: Vec3, foot: Vec3, step: f64) -> Option<f32> {
        let (feet, foot) = (to_sim(feet), to_sim(foot));
        drawing::foot_floor::under(self.surfaces, self.stairs, feet, foot, step)
            .map(|y| (y + self.laid.over(foot, y)) as f32)
    }
}

/// How a body was held off what is about it when last posed, all in its piece's space.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Poise {
    /// How far the figure is moved from a wall an upright back still passes.
    pub backed: Vec3,
    /// How far its back is held short of its bend by a wall (`Posture::hold_crown`).
    unbent: Vec3,
    /// Over its feet: its crown before it gives way to another's.
    pub crown: Option<Vec3>,
    /// Its hips, neck and crown as drawn, over its feet; `None` off them.
    trunk: Option<[Vec3; 3]>,
    /// How far its head gives way to others.
    given: Vec3,
    /// How far each hand is held short of its clip's place by a wall.
    arms: [Vec3; 2],
    holds: FootHolds,
}

pub(super) struct Posed {
    pub seat: usize,
    pub palette: Vec<Mat4>,
    pub marks: Marks,
    pub poise: Poise,
}

/// The posing of a frame's seats: each reads what the others were last frame, so none waits.
pub(super) struct Posing<'a> {
    pub crowd: &'a Crowd,
    pub stands: &'a [Stand],
    pub walls: Option<&'a Walls<'a>>,
    pub seconds: f32,
}

impl Posing<'_> {
    pub fn pose(&self, shown: &Shown) -> Posed {
        let stand = &self.stands[shown.stand];
        let (figure, bones) = self.crowd.built(stand.seat);
        let frame = &shown.frame;
        let mut posture = played(figure, bones, frame);
        let (_, turned, _) = (stand.piece * frame.transform).to_scale_rotation_translation();
        posture.hold_back(turned.inverse() * Vec3::Y);

        let afloat = matches!(frame.figure_move, FigureMove::Swim | FigureMove::Tread);
        let on_feet = stand.held && !afloat;
        let stood_by = self.walls.filter(|_| on_feet);
        let swum_by = self.walls.filter(|_| stand.swims && afloat);
        let was = &self.crowd.kept(stand.seat).poise;
        let mut poise = Poise::default();
        if on_feet {
            self.give_way(stand, frame.transform, &mut posture, &mut poise);
        }
        let mut wanted = Vec3::ZERO;
        if let Some(walls) = stood_by {
            wanted = self.hold_upright(walls, stand, frame.transform, &mut posture, &mut poise);
        }
        // Laid out along the water it has no back to straighten: all of it is moved.
        if let Some(walls) = swum_by {
            let crown = posture.marks().crown();
            wanted = walls.hold(stand.feet, frame.transform.transform_point3(crown));
        }
        // What an upright back still has past a wall, the whole figure is moved by.
        poise.backed = held_or_eased(was.backed, wanted, self.ease());
        let on_her = Mat4::from_translation(poise.backed) * frame.transform;
        let transform = stand.piece * on_her;

        if let Some(walls) = stood_by {
            // Far off and posed now and then, no foot is held.
            if shown.detail == Detail::Near {
                poise.holds = was.holds;
            }
            let holds = &mut poise.holds;
            self.stand_on(walls, stand, on_her, &mut posture, |ankles, over| {
                holds.step(ankles, over, self.seconds)
            });
        }
        // Trailed behind it, its legs draw up under it at a wall.
        if let Some(walls) = swum_by {
            let kept = |ankle| ankle + walls.hold_limb(stand.feet, ankle, ANKLE_OFF);
            let ahead = on_her.transform_vector3(Vec3::Z);
            posture.plant_feet(on_her, ahead, |_| None, |ankles, _| ankles.map(kept));
        }
        if let Some(walls) = stood_by.or(swum_by) {
            poise.arms = was.arms;
            self.hold_arms(walls, stand, on_her, &mut posture, &mut poise.arms);
        }
        self.take_hold(stand, frame.figure_move, on_her, &mut posture);
        posture.hang_skirt(transform, afloat, |posture| {
            if let Some(walls) = stood_by {
                self.stand_on(walls, stand, on_her, posture, drawn_in(stand.feet));
            }
        });
        if !afloat && !holds_on(stand, frame.figure_move) {
            self.clear_skirt(stand, on_her, &mut posture);
        }

        let (palette, marks) = posture.finished();
        poise.trunk = on_feet.then(|| {
            [marks.hips, marks.neck, marks.crown()]
                .map(|at| on_her.transform_point3(at) - stand.feet)
        });
        Posed {
            seat: stand.seat,
            palette,
            marks,
            poise,
        }
    }

    /// Metres anything held back is let go by this frame.
    fn ease(&self) -> f32 {
        BACK_EASE * self.seconds
    }

    /// The others on their feet within `reach` of it.
    fn beside<'s>(&'s self, stand: &'s Stand, reach: f32) -> impl Iterator<Item = &'s Stand> {
        self.stands.iter().filter(move |other| {
            other.held && other.seat != stand.seat && other.feet.distance(stand.feet) < reach
        })
    }

    /// Its head out of the way of those beside it.
    fn give_way(&self, stand: &Stand, figure: Mat4, posture: &mut Posture, poise: &mut Poise) {
        let was = self.crowd.kept(stand.seat).poise.given;
        // From where each would have its head, not where it gave way to: none hunts.
        let own = &mut poise.crown;
        let gives = |crown: Vec3| {
            *own = Some(crown - stand.feet);
            let wanted: Vec3 = self
                .beside(stand, HEADS_REACH)
                .filter_map(|other| {
                    let theirs = other.feet + self.crowd.kept(other.seat).poise.crown?;
                    Some(parted([stand.feet, other.feet], [crown, theirs]))
                })
                .sum();
            let wanted = wanted.clamp_length_max(MOST_GIVEN);
            was + (wanted - was).clamp_length_max(GIVES_AT * self.seconds)
        };
        (poise.given, _) = posture.hold_crown(figure, MOST_GIVEN, gives);
    }

    /// Its back straightened till a wall is clear of it, and the move that clears what is not.
    fn hold_upright(
        &self,
        walls: &Walls,
        stand: &Stand,
        figure: Mat4,
        posture: &mut Posture,
        poise: &mut Poise,
    ) -> Vec3 {
        let was = self.crowd.kept(stand.seat).poise.unbent;
        let held = |crown| held_or_eased(was, walls.hold(stand.feet, crown), self.ease());
        let crown;
        (poise.unbent, crown) = posture.hold_crown(figure, 0.0, held);
        let mut wanted = walls.hold(stand.feet, crown);
        for shoulder in posture.marks().shoulders {
            let at = figure.transform_point3(shoulder) + wanted;
            wanted += walls.hold_limb(stand.feet, at, SHOULDER_OFF);
        }
        wanted
    }

    /// Its feet on her floor where `hold` has them, short of any wall.
    fn stand_on(
        &self,
        walls: &Walls,
        stand: &Stand,
        on_her: Mat4,
        posture: &mut Posture,
        hold: impl FnOnce([Vec3; 2], [Option<f32>; 2]) -> [Vec3; 2],
    ) {
        let step = self.crowd.rules().step_height;
        let short = |ankle: Vec3| ankle + walls.hold_foot(stand.feet, ankle);
        posture.plant_feet(
            on_her,
            stand.stands * Vec3::X,
            |foot| walls.floor(stand.feet, foot, step),
            |ankles, over| hold(ankles, over).map(short),
        );
    }

    /// Its arms out of the walls and out of the bodies beside it.
    fn hold_arms(
        &self,
        walls: &Walls,
        stand: &Stand,
        on_her: Mat4,
        posture: &mut Posture,
        arms: &mut [Vec3; 2],
    ) {
        let beside = self.beside(stand, ARMS_REACH).filter(|_| stand.held);
        let trunk_of = |other: &Stand| {
            let trunk = self.crowd.kept(other.seat).poise.trunk?;
            Some(trunk.map(|at| other.feet + at))
        };
        let trunks: Vec<[Vec3; 3]> = beside.filter_map(trunk_of).collect();
        let held = |joint: Vec3, off: f32| {
            let by = walls.hold_limb(stand.feet, joint, off);
            trunks.iter().fold(by, |by, trunk| {
                by + out_of_body(stand.feet, joint + by, off, trunk)
            })
        };
        posture.hold_arms(on_her, held, (arms, self.ease()));
    }

    /// Its hands out of its skirt, if it wears one, short of any wall.
    fn clear_skirt(&self, stand: &Stand, on_her: Mat4, posture: &mut Posture) {
        let Some(skirt) = self.crowd.skirt(stand.seat) else {
            return;
        };
        let back = on_her.inverse();
        posture.hands_out(skirt, |wrist| {
            let at = on_her.transform_point3(wrist);
            let by = self.walls.map_or(Vec3::ZERO, |walls| {
                walls.hold_limb(stand.feet, at, WRIST_OFF)
            });
            back.transform_vector3(by)
        });
    }

    /// Its hands on the ring it carries, else on what it climbs, its feet lifted over the edge.
    fn take_hold(&self, stand: &Stand, told: FigureMove, on_her: Mat4, posture: &mut Posture) {
        let whole = self.crowd.built(stand.seat);
        let placed = (stand.piece * on_her, (Vec3::Y * HEAD, Quat::IDENTITY));
        if let Some(ring) = stand.ring.as_ref().filter(|_| !strikes(told)) {
            grasp::bring(whole, placed, &on_ring(ring), &[], &mut posture.pose);
        } else if let Some(climbs) = &stand.climbs {
            let lifted = |ankles: [Vec3; 2], _| ankles.map(|ankle| climbs.lifted(ankle));
            posture.plant_feet(on_her, climbs.ahead, |_| None, lifted);
            let taken = self.crowd.kept(stand.seat).climbing;
            let reaches = climbs.hands.clone().map(|reach| {
                vec![Reach {
                    share: reach.share * taken,
                    ..reach
                }]
            });
            grasp::bring(whole, placed, &reaches, &[], &mut posture.pose);
        }
    }
}

fn strikes(told: FigureMove) -> bool {
    matches!(told, FigureMove::Windup | FigureMove::Shove)
}

/// Its hands have hold of something (`Posing::take_hold`).
fn holds_on(stand: &Stand, told: FigureMove) -> bool {
    stand.climbs.is_some() || (stand.ring.is_some() && !strikes(told))
}

/// Its clips, its legs' own where a move goes over going legs, and its bend.
fn played<'a>(figure: &'a Figure, bones: &'a Bones, frame: &FigureFrame) -> Posture<'a> {
    let (mut scratch, mut pose) = (Vec::new(), Vec::new());
    blend(figure, &frame.clips, &mut scratch, &mut pose);
    if frame.legs != frame.clips || frame.legs_turn.abs() > 1e-3 {
        let legs = (&frame.legs[..], frame.legs_turn);
        over_legs(figure, bones, legs, &mut scratch, &mut pose);
    }
    let mut posture = Posture::of(&figure.skeleton, bones, pose);
    posture.bend(&frame.bend);
    posture
}
