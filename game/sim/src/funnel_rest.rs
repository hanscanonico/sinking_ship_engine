//! How a funnel the sinking fells (SH31, FunnelFall) comes to rest on her, as her layout lays
//! out what is in its way (D6): where it breaks off — its foot, or where it rises out of a roof
//! it stands through — and how far over it goes, tipped over its rim there on the side it falls
//! until its underside meets a wall's top, a roof or a deck. One answer for the two that ask:
//! FallenFunnels, for what the funnel lying there holds back, and FunnelArt, which draws it — a
//! funnel propped on a deckhouse holds nobody inside the deckhouse under it (#790). Ship-local
//! metres.
//!
//! Ported from the C# `FunnelRest.cs`.

use crate::fallen_funnels::FallenFunnels;
use crate::funnel_fall::FunnelFall;
use crate::rect2::Rect2;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_layout::ShipLayout;
use crate::ship_platform::ShipPlatform;
use crate::sim_math::SimMath;
use crate::sinking::ship_fitting::ShipFitting;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// How a funnel the sinking fells (SH31, FunnelFall) comes to rest on her, as her layout lays out what is in its way (D6): where it breaks off — its foot, or where it rises out of a roof it stands through — and how far over it goes, tipped over its rim there on the side it falls until its underside meets a wall's top, a roof or a deck. One answer for the two that ask: FallenFunnels, for what the funnel lying there holds back, and FunnelArt, which draws it — a funnel propped on a deckhouse holds nobody inside the deckhouse under it (#790). Ship-local metres.
pub struct FunnelRest;

impl FunnelRest {
    /// How far over, in degrees, it lies with nothing in its way: flat on its deck.
    pub const DOWN_DEG: f64 = 90.0;

    /// How far apart, in metres, its path is sampled for what it lands on, and how far over a top must stand above its foot to hold it.
    pub const SAMPLE: f64 = 0.1;

    pub const CLEAR: f64 = 0.02;

    /// How high a fitting's funnel breaks off as it falls on a layout: at its foot, or where it rises out of a roof or a deck it stands through — a deck over its foot that holds it as it goes over, never one it falls into.
    pub fn breaks_at(layout: &Arc<ShipLayout>, fitting: &ShipFitting) -> f64 {
        let foot = fitting.base.y;
        let top = foot + fitting.height;
        let at = Vec2::new(fitting.base.x, fitting.base.z);
        let mut pierced = foot;
        let found = over(layout, fitting, foot, Rect2::new(at, Vec2::ZERO));
        for span in spans_at(&found, at) {
            if span.y < top {
                pierced = SimMath::max(pierced, span.y);
            }
        }

        pierced
    }

    /// How far over, in degrees, a fall's funnel comes to rest on a layout, broken off so high (BreaksAt): tipped over the rim there, where its underside first meets the top of a blocker — a deckhouse's wall or roof — or a deck standing over its foot in its path, as the layout lays them out (D6); DownDeg, flat on what it broke off from, when nothing is in its way. Its path is its width wide, as long as it stands over its break.
    pub fn resting(layout: &Arc<ShipLayout>, fall: &FunnelFall, foot: f64) -> f64 {
        let fitting = &fall.fitting;
        let length = fitting.base.y + fitting.height - foot;
        let across = Vec2::new(fall.along.y, -fall.along.x);
        let tips = Self::rim(fall, foot);
        let from = Vec2::new(tips.x, tips.z);
        let tip_at = from + (fall.along * length);
        let path = Rect2::new(from, Vec2::ZERO)
            .expand(tip_at)
            .grow(fitting.radius);
        let found = over(layout, fitting, foot, path);
        let mut best = SimMath::deg_to_rad(Self::DOWN_DEG);
        let count = SimMath::ceil_to_int(length / Self::SAMPLE);
        let sides = [-1.0, 0.0, 1.0];
        for at in 1..count {
            let reach = length * at as f64 / count as f64;

            // How high the tip stands as it first reaches this far: anything wholly over that
            // it passes under.
            let tip = SimMath::sqrt((length * length) - (reach * reach));
            let meets = SimMath::asin(reach / length);
            if meets >= best {
                break;
            }

            for side in sides {
                let point = from + (fall.along * reach) + (across * (fitting.radius * side));
                for span in spans_at(&found, point) {
                    let low = span.x - foot;
                    let high = span.y - foot;
                    if high <= Self::CLEAR || low > tip {
                        continue;
                    }

                    let angle = if high >= tip {
                        meets
                    } else {
                        SimMath::atan2(reach, high)
                    };
                    best = SimMath::min(best, angle);
                }
            }
        }

        SimMath::rad_to_deg(best)
    }

    /// The point it tips over of a fall's funnel broken off so high: its rim there on the side it falls.
    pub fn rim(fall: &FunnelFall, foot: f64) -> Vec3 {
        let fitting = &fall.fitting;
        let along = Vec2::new(fitting.base.x, fitting.base.z) + (fall.along * fitting.radius);
        Vec3::new(along.x, foot, along.y)
    }
}

/// What of a layout stands over a height within an area: a blocker — none the funnel stands
/// on — or a platform, each in the layout's order, blockers first.
enum Over<'a> {
    Blocker(&'a ShipBlocker),
    Platform(&'a ShipPlatform),
}

fn over<'a>(
    layout: &'a ShipLayout,
    fitting: &ShipFitting,
    foot: f64,
    area: Rect2,
) -> Vec<Over<'a>> {
    let mut found = Vec::new();
    for blocker in &layout.blockers {
        if blocker.top <= foot || FallenFunnels::stands_on(fitting, blocker) {
            continue;
        }

        let round = Vec2::new(blocker.radius, blocker.radius);
        let mut bounds = blocker.area;
        if blocker.shape == BlockerShape::Cylinder {
            bounds = Rect2::new(blocker.centre - round, round * 2.0);
        }

        if meets(bounds, area) {
            found.push(Over::Blocker(blocker));
        }
    }

    for platform in &layout.platforms {
        if platform.height > foot && meets(platform.area, area) {
            found.push(Over::Platform(platform));
        }
    }

    found
}

/// The heights, bottom then top, each thing found stands over a point between.
fn spans_at(found: &[Over<'_>], point: Vec2) -> Vec<Vec2> {
    let mut spans = Vec::new();
    for thing in found {
        match thing {
            Over::Platform(platform) => {
                if platform.contains(point.x, point.y) {
                    spans.push(Vec2::new(platform.height, platform.height));
                }
            }
            Over::Blocker(blocker) => {
                let inside = if blocker.shape == BlockerShape::Cylinder {
                    point.distance_to(blocker.centre) <= blocker.radius
                } else {
                    covers(blocker.area, point)
                };
                if inside {
                    spans.push(Vec2::new(blocker.bottom, blocker.top));
                }
            }
        }
    }

    spans
}

fn meets(a: Rect2, b: Rect2) -> bool {
    a.position.x <= b.end().x
        && b.position.x <= a.end().x
        && a.position.y <= b.end().y
        && b.position.y <= a.end().y
}

fn covers(area: Rect2, point: Vec2) -> bool {
    point.x >= area.position.x
        && point.x <= area.end().x
        && point.y >= area.position.y
        && point.y <= area.end().y
}
