//! Her side as drawn, her sections' outline, solid to a swimmer beside her. Ours only (ADR 0461).

use crate::faces::Faces;
use crate::geometry2d::Geometry2D;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::sinking::hull_section::HullSection;
use crate::sinking::ship_opening::{OpeningKind, ShipOpening};
use crate::sinking::ship_structure::ShipStructure;
use crate::surfaces::Contact;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// The nearest of her side at one height, in the ship plane (x, z).
struct Nearest {
    at: Vec2,
    distance: f64,
    end: bool,
}

pub struct HerSide;

impl HerSide {
    /// Heights a body is held to her side at, from its step to its head.
    const HEIGHTS: i32 = 4;

    /// What holds a body `radius` wide from `low` to `high` off her side: the deepest, if any.
    pub fn contact(
        layout: &ShipLayout,
        at: Vec3,
        radius: f64,
        [low, high]: [f64; 2],
    ) -> Option<Contact> {
        let structure = layout.structure.as_deref()?;
        let point = Vec2::new(at.x, at.z);
        let mut deepest: Option<Contact> = None;
        for index in 0..Self::HEIGHTS {
            let share = f64::from(index) / f64::from(Self::HEIGHTS - 1);
            let y = SimMath::lerp(low, high, share);
            let Some(nearest) = Self::nearest(layout, structure, point, y) else {
                continue;
            };
            let inside = Self::inside(structure, point, y);
            let depth = match inside {
                true => radius + nearest.distance,
                false => radius - nearest.distance,
            };
            if depth <= 0.0 || nearest.distance < Self::ON_IT {
                continue;
            }

            if nearest.end && Self::doorway(structure, nearest.at, [low, high]) {
                return None;
            }

            if deepest.as_ref().is_none_or(|kept| depth > kept.depth) {
                let off = match inside {
                    true => nearest.at - point,
                    false => point - nearest.at,
                };
                deepest = Some(Contact::new(off.normalized(), depth, -1));
            }
        }

        deepest
    }

    /// How high her side stands abreast of a point; none past her ends.
    pub fn top(layout: &ShipLayout, at: Vec3) -> Option<f64> {
        let section = layout.structure.as_deref()?.section_at(at.x)?;
        let top = Faces::deck_edge(&section, if at.z >= 0.0 { 1 } else { -1 });
        top.is_finite().then_some(top)
    }

    /// Whether a point lies within her outline.
    pub fn holds(layout: &ShipLayout, at: Vec3) -> bool {
        let structure = layout.structure.as_deref();
        structure.is_some_and(|made| Self::inside(made, Vec2::new(at.x, at.z), at.y))
    }

    /// The top of her outline by `x`, bulwark and all.
    pub fn sheer(layout: &ShipLayout, x: f64) -> f64 {
        let sections = layout.structure.iter().flat_map(|made| &made.sections);
        let by = sections.filter(|section| {
            SimMath::abs(section.x - x) <= SimMath::max(section.length, Self::STRETCH * 0.25)
        });
        by.flat_map(|section| &section.outline)
            .fold(f64::NEG_INFINITY, |top, point| SimMath::max(top, point.y))
    }

    /// Nearer her side than this, a body has no way off it to be told.
    const ON_IT: f64 = 1e-6;

    fn nearest(
        layout: &ShipLayout,
        structure: &ShipStructure,
        point: Vec2,
        y: f64,
    ) -> Option<Nearest> {
        let sections = &structure.sections;
        let (first, last) = (sections.first()?, sections.last()?);
        let way = if point.y >= 0.0 { 1 } else { -1 };
        let side = |x: f64, breadth: f64| Vec2::new(x, breadth * f64::from(way));
        let mut nearest: Option<Nearest> = None;
        let mut meet = |a: Vec2, b: Vec2, end: bool| {
            let at = Geometry2D::get_closest_point_to_segment(point, a, b);
            let distance = point.distance_to(at);
            if nearest.as_ref().is_none_or(|kept| distance < kept.distance) {
                nearest = Some(Nearest { at, distance, end });
            }
        };

        let stern = first.x - (first.length * 0.5);
        let aft = breadth(first, y, way);
        if aft > 0.0 {
            if !layout.torn[0] {
                meet(Vec2::new(stern, 0.0), side(stern, aft), true);
            }
            meet(side(stern, aft), side(first.x, aft), false);
        }
        for pair in sections.windows(2) {
            // Beyond a ship's half breadth of it, another stretch of her is nearer.
            if pair[1].x < point.x - Self::STRETCH || pair[0].x > point.x + Self::STRETCH {
                continue;
            }

            let (from, to) = (breadth(&pair[0], y, way), breadth(&pair[1], y, way));
            if from > 0.0 || to > 0.0 {
                meet(side(pair[0].x, from), side(pair[1].x, to), false);
            }
        }
        let fore = breadth(last, y, way);
        if fore > 0.0 && !layout.torn[1] {
            let stem = Vec2::new(last.x + (last.length * 0.5), 0.0);
            meet(side(last.x, fore), stem, true);
        }

        nearest
    }

    /// Metres fore and aft of a body in which her side is looked for.
    const STRETCH: f64 = 6.0;

    fn inside(structure: &ShipStructure, point: Vec2, y: f64) -> bool {
        let way = if point.y >= 0.0 { 1 } else { -1 };
        SimMath::abs(point.y) < structure.half_breadth(point.x, y, way)
    }

    /// A door in her end that opens on the sea: a car ferry's.
    fn doorway(structure: &ShipStructure, at: Vec2, [low, high]: [f64; 2]) -> bool {
        structure.openings.iter().any(|door| {
            let half = door.size * 0.5;
            door.kind == OpeningKind::Door
                && door.joins.iter().any(|place| place == ShipOpening::SEA)
                && SimMath::abs(at.y - door.centre.z) <= half.z
                && SimMath::abs(at.x - door.centre.x) <= Self::STRETCH
                && high > door.centre.y - half.y
                && low < door.centre.y + half.y
        })
    }
}

fn breadth(section: &HullSection, y: f64, way: i32) -> f64 {
    let shell = section.shell_at(y, way);
    if shell.is_nan() {
        0.0
    } else {
        SimMath::abs(shell)
    }
}
