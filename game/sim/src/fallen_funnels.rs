//! Her funnels as Surfaces meets them once they have come down (FunnelFall): each lying along the
//! strip it fell across holds a body back as a wall does and stops a shove's line. Propped on a
//! deckhouse, it holds nobody in the room under it (FunnelRest). Ship-local metres.

use crate::funnel_fall::FunnelFall;
use crate::funnel_rest::FunnelRest;
use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_fitting::{FittingKind, ShipFitting};
use crate::surfaces;
use crate::surfaces::Contact;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Her funnels as Surfaces meets them once they have come down, as far as the pose says.
#[derive(Clone, Debug)]
pub struct FallenFunnels {
    /// Per funnel, the layout's blocker it stands on (-1 for none); per fall landed, its foot as
    /// high as it broke off and how far along it lies a metre over that (infinity: flat).
    layout: Arc<ShipLayout>,
    funnels: Vec<ShipFitting>,
    blockers: Vec<i32>,
    down: Vec<FunnelFall>,
    feet: Vec<Vec3>,
    runs: Vec<f64>,
}

impl FallenFunnels {
    /// How far, in metres, a funnel's foot may sit under a blocker's bottom, and must under its
    /// top: its foot is single precision, the blocker's heights double (2.2999999523 for 2.3).
    pub const FOOT_SLACK: f64 = 0.001;

    pub fn new(layout: Arc<ShipLayout>) -> Self {
        let mut funnels = Vec::new();
        let mut blockers = Vec::new();
        if let Some(structure) = &layout.structure {
            for fitting in &structure.fittings {
                if fitting.kind != FittingKind::Funnel {
                    continue;
                }

                funnels.push(fitting.clone());
                let mut on = -1;
                for (index, blocker) in layout.blockers.iter().enumerate() {
                    if Self::stands_on(fitting, blocker) {
                        on = index as i32;
                    }
                }

                blockers.push(on);
            }
        }

        FallenFunnels {
            layout,
            funnels,
            blockers,
            down: Vec::new(),
            feet: Vec::new(),
            runs: Vec::new(),
        }
    }

    /// Whether a fitting — a funnel — stands on a blocker: its foot within the blocker's round and its height, FootSlack lower at both ends.
    pub fn stands_on(fitting: &ShipFitting, blocker: &ShipBlocker) -> bool {
        if blocker.shape != BlockerShape::Cylinder {
            return false;
        }

        let foot = Vec2::new(fitting.base.x, fitting.base.z);
        let round = foot.distance_to(blocker.centre) <= blocker.radius;
        let from = blocker.bottom - Self::FOOT_SLACK;
        let to = blocker.top - Self::FOOT_SLACK;
        round && fitting.base.y >= from && fitting.base.y < to
    }

    /// Takes the falls a pose has landed of its funnels — a piece of her has its own (Pieces) —; whether they differ from those it had.
    pub fn honour(&mut self, pose: &ShipPose) -> bool {
        let mut down = Vec::new();
        for fall in &pose.felled {
            if self.funnel_of(&fall.fitting).is_some() {
                down.push(fall.clone());
            }
        }

        if down.len() == self.down.len()
            && down.iter().zip(&self.down).all(|(a, b)| same_fall(a, b))
        {
            return false;
        }

        self.down = down;
        self.feet.clear();
        self.runs.clear();
        for fall in &self.down {
            let base = fall.fitting.base;
            let foot = FunnelRest::breaks_at(&self.layout, &fall.fitting);
            let rest = FunnelRest::resting(&self.layout, fall, foot);
            self.feet.push(Vec3::new(base.x, foot, base.z));
            self.runs.push(if rest >= FunnelRest::DOWN_DEG {
                f64::INFINITY
            } else {
                SimMath::tan(SimMath::deg_to_rad(rest))
            });
        }

        true
    }

    /// Whether any of her funnels is down: none, and every blocker stands to its own top.
    pub fn any_down(&self) -> bool {
        !self.down.is_empty()
    }

    /// Whether a blocker of the layout bears a funnel: its top comes down with the funnel
    /// (`top_of`), where every other blocker stands to its own top whatever the pose.
    pub fn bears(&self, blocker: i32) -> bool {
        self.blockers.contains(&blocker)
    }

    /// The top a blocker of the layout stands to now: a fallen funnel's, where it broke off — its foot, or the roof it stood through, its casing standing on in the room under that —; any other's, its own.
    pub fn top_of(&self, blocker: i32, top: f64) -> f64 {
        for (index, fall) in self.down.iter().enumerate() {
            let funnel = self
                .funnel_of(&fall.fitting)
                .expect("a fall taken is of a funnel of hers");
            if self.blockers[funnel] == blocker {
                return self.feet[index].y;
            }
        }

        top
    }

    /// What the funnels lying down hold back a circle of a radius at a point (x/z) with its feet able to step to a height and its head at another: per one it reaches — as far along as it lies under that head (Lies) —, out of its strip by the least way.
    pub fn contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
    ) -> Vec<surfaces::Contact> {
        let mut found = Vec::new();
        self.reach(point, reach_up, head, radius, Some(&mut found));
        found
    }

    /// Contacts(...) added onto the end of a list of the asker's, in their order: what an asker gathering every contact a body meets hands in (ObstacleContacts).
    pub fn add_contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        into: &mut Vec<surfaces::Contact>,
    ) {
        self.reach(point, reach_up, head, radius, Some(into));
    }

    /// Whether a funnel lying down holds that circle back at all: Contacts(...).Count != 0.
    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        self.reach(point, reach_up, head, radius, None)
    }

    /// Whether a funnel lying down stands across the line from a start to an end (x/z) anywhere between a low and a high, as far along as it lies under the high (Lies).
    pub fn crossed(&self, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        for (index, fall) in self.down.iter().enumerate() {
            let fitting = &fall.fitting;
            let foot = self.feet[index].y;
            if high <= foot || low >= foot + (fitting.radius * 2.0) {
                continue;
            }

            let strip = Rect2::from_xywh(
                0.0,
                -fitting.radius,
                self.lies(index, high),
                fitting.radius * 2.0,
            );
            if PlaneShapes::segment_meets_rect(into(fall, start), into(fall, end), strip) {
                return true;
            }
        }

        false
    }

    /// How far along its strip, from its foot, a fall landed lies under a top, a height over its foot: all its height lying flat; propped, from its foot to where its underside — tipped up from its rim on the side it fell — stands that high.
    fn lies(&self, index: usize, top: f64) -> f64 {
        let fitting = &self.down[index].fitting;
        SimMath::min(
            fitting.height,
            fitting.radius + ((top - self.feet[index].y) * self.runs[index]),
        )
    }

    /// Contacts' working, into found; with none to fill, whether one reaches the circle, asked no further than the first that does.
    fn reach(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        mut found: Option<&mut Vec<Contact>>,
    ) -> bool {
        for (index, fall) in self.down.iter().enumerate() {
            let fitting = &fall.fitting;
            let foot = self.feet[index].y;
            if reach_up >= foot + (fitting.radius * 2.0) || head <= foot {
                continue;
            }

            let local = into(fall, point);
            let strip = Rect2::from_xywh(
                0.0,
                -fitting.radius,
                self.lies(index, head),
                fitting.radius * 2.0,
            );
            if let Some(mut contact) = PlaneShapes::rect_contact(strip, local, radius) {
                let Some(found) = found.as_deref_mut() else {
                    return true;
                };

                contact.normal = out_of(fall, contact.normal);
                found.push(contact);
            }
        }

        found.is_some_and(|found| !found.is_empty())
    }

    /// Which of her funnels a fitting is, by number, or none.
    fn funnel_of(&self, fitting: &ShipFitting) -> Option<usize> {
        self.funnels
            .iter()
            .position(|funnel| same_fitting(funnel, fitting))
    }
}

/// Whether two fittings are the one funnel: C#'s reference, as near as copies can say it.
fn same_fitting(a: &ShipFitting, b: &ShipFitting) -> bool {
    a.kind == b.kind && a.name == b.name && a.base == b.base
}

/// Whether two falls are the one fall: C#'s reference, as near as copies can say it.
fn same_fall(a: &FunnelFall, b: &FunnelFall) -> bool {
    same_fitting(&a.fitting, &b.fitting)
        && a.along == b.along
        && a.warned_at == b.warned_at
        && a.falls_at == b.falls_at
        && a.lands_at == b.lands_at
}

/// A point (x/z) in a fall's strip's own axes: along it from its foot, and across it.
fn into(fall: &FunnelFall, point: Vec2) -> Vec2 {
    let off = point - Vec2::new(fall.fitting.base.x, fall.fitting.base.z);
    Vec2::new(
        off.dot(fall.along),
        (off.x * fall.along.y) - (off.y * fall.along.x),
    )
}

/// A way in a fall's strip's axes, back in the ship's x/z.
fn out_of(fall: &FunnelFall, local: Vec2) -> Vec2 {
    let along = fall.along;
    (along * local.x) + (Vec2::new(along.y, -along.x) * local.y)
}
