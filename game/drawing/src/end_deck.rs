//! The open deck at one of her ends, its pieces joined (her generators cut decks round openings).

use crate::axes;
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::vec2::Vec2;

pub const SLIVER: f64 = 0.01;

/// A stair this far under the deck goes down to the deck beneath: no matter to what lies on it.
pub(crate) const STAIR_UNDER: f64 = 0.5;

#[derive(Clone, Debug)]
pub(crate) struct EndDeck {
    pub height: f64,
    /// By index in her layout's platforms, the end's first.
    pub pieces: Vec<usize>,
    pub spread: Rect2,
    areas: Vec<Rect2>,
}

impl EndDeck {
    /// `toward` 1 her bow, -1 her stern; a platform with a deck over its middle is no open deck.
    pub fn of(
        layout: &ShipLayout,
        indoors: Option<&dyn Fn(Vec3) -> bool>,
        toward: f64,
    ) -> Option<EndDeck> {
        let mut end: Option<usize> = None;
        let mut reach = f64::NEG_INFINITY;
        for (index, platform) in layout.platforms.iter().enumerate() {
            let middle = platform.area.get_center();
            if indoors.is_some_and(|indoors| {
                indoors(axes::point_of(middle.x, platform.height + 0.5, middle.y))
            }) {
                continue;
            }

            let along = if toward > 0.0 {
                platform.area.end().x
            } else {
                -platform.area.position.x
            };
            let further = along > reach + SLIVER;
            let higher = (along - reach).abs() <= SLIVER
                && end.is_some_and(|end| platform.height > layout.platforms[end].height);
            if further || higher {
                if roofed(layout, platform) {
                    continue;
                }

                end = Some(index);
                reach = along;
            }
        }

        let end = end?;
        let height = layout.platforms[end].height;
        let mut pieces = vec![end];
        let mut index = 0;
        while index < pieces.len() {
            let touching = layout.platforms[pieces[index]].area.grow(SLIVER);
            for (other, platform) in layout.platforms.iter().enumerate() {
                if !pieces.contains(&other)
                    && (platform.height - height).abs() < 1e-6
                    && touching.intersects(platform.area, true)
                {
                    pieces.push(other);
                }
            }
            index += 1;
        }

        let mut spread = layout.platforms[end].area;
        for &piece in &pieces {
            spread = spread.merge(layout.platforms[piece].area);
        }

        Some(EndDeck {
            height,
            areas: pieces.iter().map(|&p| layout.platforms[p].area).collect(),
            pieces,
            spread,
        })
    }

    /// Least z (port) and greatest z (starboard) its pieces reach at x.
    pub fn across(&self, x: f64) -> Option<(f64, f64)> {
        let mut reach: Option<(f64, f64)> = None;
        for area in &self.areas {
            if x < area.position.x || x > area.end().x {
                continue;
            }

            reach = Some(match reach {
                None => (area.position.y, area.end().y),
                Some((port, starboard)) => (port.min(area.position.y), starboard.max(area.end().y)),
            });
        }

        reach
    }

    pub fn holds(&self, layout: &ShipLayout, point: Vec2) -> bool {
        self.pieces
            .iter()
            .any(|&piece| layout.platforms[piece].contains(point.x, point.y))
    }

    /// Wholly on its pieces, with no blocker nor stair on it up to `top` over the deck.
    pub fn bare(&self, layout: &ShipLayout, area: Rect2, top: f64) -> bool {
        let corners = [
            area.position,
            area.end(),
            area.get_center(),
            Vec2::new(area.position.x, area.end().y),
            Vec2::new(area.end().x, area.position.y),
        ];
        if !corners.iter().all(|&corner| self.holds(layout, corner)) {
            return false;
        }

        for blocker in &layout.blockers {
            if blocker.top <= self.height + SLIVER || blocker.bottom >= self.height + top {
                continue;
            }

            if blocker.shape == BlockerShape::Box {
                if area.grow(-SLIVER).intersects(blocker.area, false) {
                    return false;
                }
            } else if blocker
                .centre
                .clamp(area.position, area.end())
                .distance_to(blocker.centre)
                < blocker.radius
            {
                return false;
            }
        }

        for ramp in &layout.ramps {
            if !area.intersects(ramp.area, false) {
                continue;
            }

            let low = Vec2::new(
                area.position.x.max(ramp.area.position.x),
                area.position.y.max(ramp.area.position.y),
            );
            let high = Vec2::new(
                area.end().x.min(ramp.area.end().x),
                area.end().y.min(ramp.area.end().y),
            );
            let highest = ramp
                .height_at(low.x, low.y)
                .max(ramp.height_at(high.x, high.y));
            if highest > self.height - STAIR_UNDER {
                return false;
            }
        }

        true
    }
}

pub fn roofed(layout: &ShipLayout, platform: &ShipPlatform) -> bool {
    let middle = platform.area.get_center();
    layout
        .platforms
        .iter()
        .any(|other| other.height > platform.height + SLIVER && other.area.has_point(middle))
}

/// Which way her deck lies from a rail at her side; None for a rail with deck on both hands.
pub(crate) fn side_rail(layout: &ShipLayout, from: Vec2, to: Vec2, height: f64) -> Option<Vec2> {
    let length = from.distance_to(to);
    if length < 0.6 {
        return None;
    }
    let along = (to - from) / length;
    let middle = (from + to) * 0.5;
    let decked = |at: Vec2, level: bool| {
        layout.platforms.iter().any(|p| {
            p.area.has_point(at)
                && if level {
                    (p.height - height).abs() < 0.02
                } else {
                    p.height > -0.5 && p.height < height + 0.02
                }
        })
    };
    [Vec2::new(-along.y, along.x), Vec2::new(along.y, -along.x)]
        .into_iter()
        .find(|&inward| {
            decked(middle + inward * 0.3, true) && !decked(middle - inward * 0.3, false)
        })
}
