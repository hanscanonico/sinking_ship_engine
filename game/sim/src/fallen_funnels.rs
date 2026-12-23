//! Her fallen funnels as walls along the strip each fell across (FunnelFall, FunnelRest).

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

#[derive(Clone, Debug)]
pub struct FallenFunnels {
    layout: Arc<ShipLayout>,
    funnels: Vec<ShipFitting>,
    /// Per funnel, the blocker it stands on, or -1.
    blockers: Vec<i32>,
    down: Vec<FunnelFall>,
    /// Per fall, its foot as high as it broke off.
    feet: Vec<Vec3>,
    /// Per fall, how far along it lies a metre over its foot; infinity flat.
    runs: Vec<f64>,
}

impl FallenFunnels {
    /// Metres: a funnel's foot is single precision, a blocker's heights double (2.2999999523).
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

    /// Its foot within the blocker's round and height, FOOT_SLACK lower at both ends.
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

    /// Whether the pose's landed falls differ from those it had.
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

    /// Its top comes down with the funnel (`top_of`).
    pub fn bears(&self, blocker: i32) -> bool {
        self.blockers.contains(&blocker)
    }

    /// A fallen funnel's blocker stands to where it broke off; its casing stays in the room below.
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

    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        self.reach(point, reach_up, head, radius, None)
    }

    /// Across the line anywhere between `low` and `high`, as far along as it lies under `high`.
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

    /// The lowest underside over the point more than `clearance` over it; infinite with none.
    pub fn over(&self, point: Vec3, clearance: f64) -> f64 {
        let mut lowest = f64::INFINITY;
        for (index, fall) in self.down.iter().enumerate() {
            let fitting = &fall.fitting;
            let at = into(fall, Vec2::new(point.x, point.z));
            if at.x < 0.0 || at.x > fitting.height || SimMath::abs(at.y) > fitting.radius {
                continue;
            }

            let past = SimMath::max(at.x - fitting.radius, 0.0);
            let underside = self.feet[index].y + (past / self.runs[index]);
            if underside > point.y + clearance {
                lowest = SimMath::min(lowest, underside);
            }
        }

        lowest
    }

    /// From its foot: all its height lying flat; propped, to where its underside reaches `top`.
    fn lies(&self, index: usize, top: f64) -> f64 {
        let fitting = &self.down[index].fitting;
        SimMath::min(
            fitting.height,
            fitting.radius + ((top - self.feet[index].y) * self.runs[index]),
        )
    }

    /// Without `found`, stops at the first that reaches.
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

    fn funnel_of(&self, fitting: &ShipFitting) -> Option<usize> {
        self.funnels
            .iter()
            .position(|funnel| same_fitting(funnel, fitting))
    }
}

/// C#'s reference equality, as near as copies can say it.
fn same_fitting(a: &ShipFitting, b: &ShipFitting) -> bool {
    a.kind == b.kind && a.name == b.name && a.base == b.base
}

/// C#'s reference equality, as near as copies can say it.
fn same_fall(a: &FunnelFall, b: &FunnelFall) -> bool {
    same_fitting(&a.fitting, &b.fitting)
        && a.along == b.along
        && a.warned_at == b.warned_at
        && a.falls_at == b.falls_at
        && a.lands_at == b.lands_at
}

/// x/z into the strip's axes: along it from its foot, and across it.
fn into(fall: &FunnelFall, point: Vec2) -> Vec2 {
    let off = point - Vec2::new(fall.fitting.base.x, fall.fitting.base.z);
    Vec2::new(
        off.dot(fall.along),
        (off.x * fall.along.y) - (off.y * fall.along.x),
    )
}

fn out_of(fall: &FunnelFall, local: Vec2) -> Vec2 {
    let along = fall.along;
    (along * local.x) + (Vec2::new(along.y, -along.x) * local.y)
}
