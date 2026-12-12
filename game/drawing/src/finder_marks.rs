//! What the Finder shows the seat whose eyes the view is in (ADR 0112): an arrow to each of the
//! bonuses nearest it, one per find it holds, and over every other seat near enough the bands of
//! what it carries; both through her walls. Pure: world points in, the overlay's pixels out.

use crate::cell_overlay::{self, OverlayCamera};
use crate::charge_look::{self, Band};
use glam::{Vec2, Vec3};
use sim::bonus_kind::BonusKind;
use sim::player_state::PlayerBody;
use sim::snapshot_field::{field, Snapshot};
use std::sync::Arc;

/// How far off another seat still shows what it carries, in metres: the finder's ping's range.
pub const SEAT_RANGE: f32 = 30.0;

/// How far over a seat's head the row of what it carries floats, in metres.
pub const SEAT_LIFT: f32 = 0.6;

/// A row at the range's end is drawn this much of its size.
pub const FAR_SCALE: f32 = 0.6;

/// How far inside the screen's edge an arrow to a bonus out of view stands, and how near the
/// edge one in view may be before it is pointed to from the edge instead, in pixels.
pub const EDGE_INSET: f32 = 56.0;
pub const IN_VIEW: f32 = 24.0;

/// How the HUD draws the marks, in pixels: an arrow's badge's radius and how far over the bonus
/// it floats in view, the room a distance's words take, and a row's badges' radius at full size,
/// the HUD's own badges' (whose gaps and tallies a row scales), and the most tallies shown.
pub const ARROW_R: f32 = 12.0;
pub const ARROW_LIFT: f32 = ARROW_R + 22.0;
pub const LABEL: Vec2 = Vec2::new(52.0, 20.0);
pub const ROW_R: f32 = 10.0;
pub const BADGE_R: f32 = 13.0;
pub const MOST_TALLIES: u32 = 5;

/// How far apart the places an arrow is tried at when it would cover a HUD box, in pixels.
const NUDGE: f32 = 8.0;

/// A box the marks keep clear of (the HUD's), or one a mark takes: its corners, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keep {
    pub min: Vec2,
    pub max: Vec2,
}

impl Keep {
    /// Whether it and another share any of their insides.
    pub fn overlaps(&self, other: &Keep) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }

    fn joined(self, other: Keep) -> Keep {
        Keep {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    fn centred(middle: Vec2, half: Vec2) -> Keep {
        Keep {
            min: middle - half,
            max: middle + half,
        }
    }
}

/// A bonus lying aboard or afloat as drawn this frame: its kind and its middle in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub kind: usize,
    pub at: Vec3,
}

/// Another seat as the view finds it: its number, its head in the world and the kinds it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Carrier {
    pub seat: i32,
    pub head: Vec3,
    pub held: Vec<i32>,
}

/// An arrow to a bonus: its kind, how far it is (m), where it stands on the screen, and the way
/// it points there (unit, screen-wise, y down) when the bonus is out of view; none in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    pub kind: usize,
    pub distance: f32,
    pub at: Vec2,
    pub toward: Option<Vec2>,
}

/// A row over a seat of what it carries: its seat, the middle of the row's foot on the screen,
/// how much of its size it is drawn, its bands (a kind each, with its copies), and how far off.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub seat: i32,
    pub at: Vec2,
    pub shrink: f32,
    pub bands: Vec<Band>,
    pub distance: f32,
}

/// What the Finder shows this frame: nothing but for a seat holding one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FinderMarks {
    pub arrows: Vec<Arrow>,
    pub rows: Vec<Row>,
}

/// What an arrow covers as the HUD draws it: in view, its badge over the bonus and its distance
/// beside the badge; else its badge, the chevron beyond it and its distance inside it.
pub fn footprint(arrow: &Arrow) -> Keep {
    let reach = ARROW_R + 14.0;
    match arrow.toward {
        None => {
            let badge = arrow.at - Vec2::new(0.0, ARROW_LIFT);
            Keep {
                min: badge - Vec2::splat(ARROW_R + 2.0),
                max: Vec2::new(badge.x + ARROW_R + 6.0 + LABEL.x, arrow.at.y + 2.0),
            }
        }
        Some(toward) => {
            let half = (toward.x.abs() * LABEL.x + toward.y.abs() * LABEL.y) * 0.5;
            let label = arrow.at - toward * (ARROW_R + 6.0 + half);
            Keep::centred(arrow.at, Vec2::splat(reach)).joined(Keep::centred(label, LABEL * 0.5))
        }
    }
}

/// The box a row's plate covers as the HUD draws it (`hud::draw_finder`): its badges side by
/// side, a gap and tallies each to its scale, centred over `at`.
pub fn row_box(row: &Row) -> Keep {
    let r = ROW_R * row.shrink;
    let k = r / BADGE_R;
    let wide: f32 = row
        .bands
        .iter()
        .map(|band| {
            let tally = if band.copies > 1 {
                (4.0 + band.copies.min(MOST_TALLIES) as f32 * 5.0) * k
            } else {
                0.0
            };
            r * 2.0 + tally + 10.0 * k
        })
        .sum::<f32>()
        - 10.0 * k;
    Keep {
        min: Vec2::new(row.at.x - wide * 0.5 - 4.0, row.at.y - r * 2.0 - 3.0),
        max: Vec2::new(row.at.x + wide * 0.5 + 4.0, row.at.y + 3.0),
    }
}

/// The marks moved clear of the HUD's boxes (`keep`) and of each other: an arrow at the edge slid
/// along it, one in view stood aside pointing at its bonus, each to the nearest place clear; one
/// with nowhere clear, and a row over a box, not drawn (ADR 0112).
pub fn clear_of(marks: FinderMarks, keep: &[Keep], screen: Vec2) -> FinderMarks {
    let mut taken = keep.to_vec();
    let mut arrows = Vec::new();
    for arrow in marks.arrows {
        let clear = |arrow: &Arrow, taken: &[Keep]| {
            let foot = footprint(arrow);
            foot.min.x >= 0.0
                && foot.min.y >= 0.0
                && foot.max.x <= screen.x
                && foot.max.y <= screen.y
                && !taken.iter().any(|box_| box_.overlaps(&foot))
        };
        let placed = if clear(&arrow, &taken) {
            Some(arrow)
        } else {
            match arrow.toward {
                Some(_) => along_edge(arrow, screen)
                    .into_iter()
                    .find(|tried| clear(tried, &taken)),
                None => aside(arrow, screen)
                    .into_iter()
                    .find(|tried| clear(tried, &taken)),
            }
        };
        if let Some(placed) = placed {
            taken.push(footprint(&placed));
            arrows.push(placed);
        }
    }
    let rows = marks
        .rows
        .into_iter()
        .filter(|row| !keep.iter().any(|box_| box_.overlaps(&row_box(row))))
        .collect();
    FinderMarks { arrows, rows }
}

/// The places along the edge's frame (EDGE_INSET in) an arrow at the edge may stand, nearest
/// its own first, either way round in turn, pointing as it did.
fn along_edge(arrow: Arrow, screen: Vec2) -> Vec<Arrow> {
    let low = Vec2::splat(EDGE_INSET);
    let high = (screen - low).max(low);
    let size = high - low;
    let round = 2.0 * (size.x + size.y);
    if round <= 0.0 {
        return Vec::new();
    }
    // Where on the frame's round a point stands, clockwise from its top left, and back.
    let at = arrow.at.clamp(low, high) - low;
    let start = if at.y <= 0.0 {
        at.x
    } else if at.x >= size.x {
        size.x + at.y
    } else if at.y >= size.y {
        size.x + size.y + (size.x - at.x)
    } else {
        2.0 * size.x + size.y + (size.y - at.y)
    };
    let point = |t: f32| {
        let t = t.rem_euclid(round);
        low + if t < size.x {
            Vec2::new(t, 0.0)
        } else if t < size.x + size.y {
            Vec2::new(size.x, t - size.x)
        } else if t < 2.0 * size.x + size.y {
            Vec2::new(size.x - (t - size.x - size.y), size.y)
        } else {
            Vec2::new(0.0, size.y - (t - 2.0 * size.x - size.y))
        }
    };
    let steps = (round * 0.5 / NUDGE) as usize;
    (1..=steps)
        .flat_map(|step| [step as f32 * NUDGE, -(step as f32) * NUDGE])
        .map(|off| Arrow {
            at: point(start + off),
            ..arrow
        })
        .collect()
}

/// The places beside it an arrow in view may stand, nearest first, each pointing at its bonus.
fn aside(arrow: Arrow, screen: Vec2) -> Vec<Arrow> {
    let ways = [
        Vec2::NEG_Y,
        Vec2::Y,
        Vec2::NEG_X,
        Vec2::X,
        Vec2::new(-1.0, -1.0).normalize(),
        Vec2::new(1.0, -1.0).normalize(),
        Vec2::new(-1.0, 1.0).normalize(),
        Vec2::new(1.0, 1.0).normalize(),
    ];
    let steps = (screen.max_element() / NUDGE) as usize;
    (1..=steps)
        .flat_map(|step| ways.map(|way| arrow.at + way * (step as f32 * NUDGE)))
        .map(|at| Arrow {
            at,
            toward: Some((arrow.at - at).normalize_or(Vec2::Y)),
            ..arrow
        })
        .collect()
}

/// How many bonuses the kinds held point to: each copy's `finds` (one a Finder), summed.
pub fn finds(held: &[i32], kinds: &[Arc<BonusKind>]) -> usize {
    held.iter()
        .filter_map(|&kind| usize::try_from(kind).ok().and_then(|at| kinds.get(at)))
        .map(|kind| usize::try_from(kind.finds).unwrap_or(0))
        .sum()
}

/// How high over a seat's feet its head is, as its entry has it: `crawl` scrambling on hands and
/// feet (ADR 0106) or swimming, else `standing`; a hanger climbs upright, so stands.
pub fn head_over(entry: &Snapshot, standing: f32, crawl: f32) -> f32 {
    let swimming =
        PlayerBody::from_i32(field(entry, "state").as_i32()) == Some(PlayerBody::Swimming);
    let scrambling = field(entry, "scrambling").as_bool() && field(entry, "hang").as_i32() == 0;
    if swimming || scrambling {
        crawl
    } else {
        standing
    }
}

/// The `count` bonuses nearest `from`, nearest first; of two as near, the first listed.
pub fn nearest(from: Vec3, lying: &[Lying], count: usize) -> Vec<Lying> {
    let mut by: Vec<(f32, usize)> = lying
        .iter()
        .enumerate()
        .map(|(at, bonus)| (bonus.at.distance(from), at))
        .collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    by.into_iter()
        .take(count)
        .map(|(_, at)| lying[at])
        .collect()
}

/// The arrow to a bonus seen through a camera from `from`: on it where it is in view, else at
/// the screen's edge (EDGE_INSET in) on the line from the middle toward it, pointing that way.
pub fn arrow(camera: &OverlayCamera, from: Vec3, bonus: Lying) -> Arrow {
    let distance = bonus.at.distance(from);
    let size = camera.size;
    if let Some(at) = cell_overlay::project(camera, bonus.at) {
        let inside = at.x >= IN_VIEW
            && at.y >= IN_VIEW
            && at.x <= size.x - IN_VIEW
            && at.y <= size.y - IN_VIEW;
        if inside {
            return Arrow {
                kind: bonus.kind,
                distance,
                at,
                toward: None,
            };
        }
    }

    // Its bearing on the screen from the camera's own axes: the side it lies on, in front or
    // behind; straight behind, down.
    let seen = camera.view.transform_point3(bonus.at);
    let way = Vec2::new(
        seen.x * camera.projection.x_axis.x * size.x,
        -seen.y * camera.projection.y_axis.y * size.y,
    );
    let toward = way.try_normalize().unwrap_or(Vec2::Y);
    let half = (size * 0.5 - Vec2::splat(EDGE_INSET)).max(Vec2::ZERO);
    let reach = match (toward.x.abs() > 1e-6, toward.y.abs() > 1e-6) {
        (true, true) => (half.x / toward.x.abs()).min(half.y / toward.y.abs()),
        (true, false) => half.x / toward.x.abs(),
        _ => half.y / toward.y.abs().max(1e-6),
    };
    Arrow {
        kind: bonus.kind,
        distance,
        at: size * 0.5 + toward * reach,
        toward: Some(toward),
    }
}

/// The rows over every seat but `eyes` within SEAT_RANGE of `from` that holds a bonus and whose
/// head is in view, smaller farther off, the farthest first so the nearest draws over.
pub fn rows(camera: &OverlayCamera, from: Vec3, eyes: i32, carriers: &[Carrier]) -> Vec<Row> {
    let mut rows: Vec<Row> = carriers
        .iter()
        .filter(|carrier| carrier.seat != eyes && !carrier.held.is_empty())
        .filter_map(|carrier| {
            let distance = carrier.head.distance(from);
            if distance > SEAT_RANGE {
                return None;
            }
            let at = cell_overlay::project(camera, carrier.head + Vec3::Y * SEAT_LIFT)?;
            let size = camera.size;
            if at.x < -40.0 || at.x > size.x + 40.0 || at.y < 0.0 || at.y > size.y {
                return None;
            }
            Some(Row {
                seat: carrier.seat,
                at,
                shrink: 1.0 - (1.0 - FAR_SCALE) * (distance / SEAT_RANGE),
                bands: charge_look::bands(carrier.held.iter().copied()),
                distance,
            })
        })
        .collect();
    rows.sort_by(|a, b| b.distance.total_cmp(&a.distance).then(a.seat.cmp(&b.seat)));
    rows
}

/// What the Finder shows the seat `eyes` holding `finds` of it, seen through a camera from
/// `from`: an arrow to each of its `finds` nearest bonuses and the rows over the others; none
/// for none held.
pub fn marks(
    camera: &OverlayCamera,
    from: Vec3,
    eyes: i32,
    finds: usize,
    lying: &[Lying],
    carriers: &[Carrier],
) -> FinderMarks {
    if finds == 0 {
        return FinderMarks::default();
    }
    FinderMarks {
        arrows: nearest(from, lying, finds)
            .into_iter()
            .map(|bonus| arrow(camera, from, bonus))
            .collect(),
        rows: rows(camera, from, eyes, carriers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;

    /// A camera at the origin looking down -z, 90° up and down, on a 1000 × 500 screen.
    fn camera() -> OverlayCamera {
        OverlayCamera {
            view: Mat4::IDENTITY,
            projection: glam::camera::rh::proj::directx::perspective_infinite_reverse(
                std::f32::consts::FRAC_PI_2,
                2.0,
                0.05,
            ),
            near: 0.05,
            size: Vec2::new(1000.0, 500.0),
        }
    }

    fn kinds(finds: &[i32]) -> Vec<Arc<BonusKind>> {
        finds
            .iter()
            .map(|&finds| {
                Arc::new(BonusKind {
                    finds,
                    ..BonusKind::default()
                })
            })
            .collect()
    }

    #[test]
    fn every_finder_held_points_to_one_more() {
        let kinds = kinds(&[0, 1, 0]);
        assert_eq!(finds(&[], &kinds), 0);
        assert_eq!(finds(&[0, 2], &kinds), 0, "no Finder, no arrow");
        assert_eq!(finds(&[1], &kinds), 1);
        assert_eq!(finds(&[1, 0, 1, 1], &kinds), 3, "a copy each");
        assert_eq!(finds(&[7, -1, 1], &kinds), 1, "a kind it has not, none");
    }

    #[test]
    fn the_nearest_come_first_and_as_many_as_asked() {
        let lying = [
            Lying {
                kind: 0,
                at: Vec3::new(10.0, 0.0, 0.0),
            },
            Lying {
                kind: 1,
                at: Vec3::new(0.0, 0.0, 3.0),
            },
            Lying {
                kind: 2,
                at: Vec3::new(0.0, -6.0, 0.0),
            },
            Lying {
                kind: 3,
                at: Vec3::new(-3.0, 0.0, 0.0),
            },
        ];
        let kinds = |found: Vec<Lying>| found.iter().map(|l| l.kind).collect::<Vec<_>>();
        assert_eq!(
            kinds(nearest(Vec3::ZERO, &lying, 1)),
            [1],
            "a tie: the first"
        );
        assert_eq!(kinds(nearest(Vec3::ZERO, &lying, 3)), [1, 3, 2]);
        assert_eq!(kinds(nearest(Vec3::ZERO, &lying, 9)), [1, 3, 2, 0]);
        assert!(nearest(Vec3::ZERO, &lying, 0).is_empty());
        assert!(nearest(Vec3::ZERO, &[], 3).is_empty());
    }

    #[test]
    fn a_bonus_in_view_is_marked_where_it_is() {
        let ahead = Lying {
            kind: 4,
            at: Vec3::new(0.0, 0.0, -10.0),
        };
        let shown = arrow(&camera(), Vec3::ZERO, ahead);
        assert_eq!(shown.toward, None);
        assert!(
            shown.at.distance(Vec2::new(500.0, 250.0)) < 0.5,
            "{}",
            shown.at
        );
        assert!((shown.distance - 10.0).abs() < 1e-5);
    }

    #[test]
    fn a_bonus_out_of_view_is_pointed_to_from_the_edge() {
        let camera = camera();
        let right = arrow(
            &camera,
            Vec3::ZERO,
            Lying {
                kind: 0,
                at: Vec3::new(30.0, 0.0, -1.0),
            },
        );
        let toward = right.toward.expect("out of view");
        assert!(toward.x > 0.99, "to the right: {toward}");
        assert!(
            (right.at.x - (1000.0 - EDGE_INSET)).abs() < 0.5,
            "{}",
            right.at
        );

        let behind_left = arrow(
            &camera,
            Vec3::ZERO,
            Lying {
                kind: 0,
                at: Vec3::new(-2.0, 0.0, 10.0),
            },
        );
        let toward = behind_left.toward.expect("behind");
        assert!(
            toward.x < -0.99,
            "behind and to the left: turn left: {toward}"
        );

        let below = arrow(
            &camera,
            Vec3::ZERO,
            Lying {
                kind: 0,
                at: Vec3::new(0.0, -20.0, -1.0),
            },
        );
        let toward = below.toward.expect("under the view");
        assert!(toward.y > 0.99, "down the screen: {toward}");
        assert!(
            (below.at.y - (500.0 - EDGE_INSET)).abs() < 0.5,
            "{}",
            below.at
        );

        let straight_behind = arrow(
            &camera,
            Vec3::ZERO,
            Lying {
                kind: 0,
                at: Vec3::new(0.0, 0.0, 10.0),
            },
        );
        assert_eq!(straight_behind.toward, Some(Vec2::Y), "down: turn round");
    }

    #[test]
    fn others_in_view_and_in_range_show_what_they_carry_nearest_drawn_last() {
        let carrier = |seat: i32, z: f32, held: Vec<i32>| Carrier {
            seat,
            head: Vec3::new(0.0, 0.0, z),
            held,
        };
        let carriers = [
            carrier(0, -5.0, vec![1, 1]),
            carrier(1, -4.0, vec![2, 1, 2]),
            carrier(2, -20.0, vec![3]),
            carrier(3, -3.0, vec![]),
            carrier(4, 5.0, vec![1]),
            carrier(5, -40.0, vec![1]),
        ];
        let shown = rows(&camera(), Vec3::ZERO, 0, &carriers);
        let seats: Vec<i32> = shown.iter().map(|row| row.seat).collect();
        assert_eq!(
            seats,
            [2, 1],
            "not its own, none empty-handed, behind or out of range; far first"
        );
        assert_eq!(
            shown[1].bands,
            vec![Band { kind: 2, copies: 2 }, Band { kind: 1, copies: 1 }]
        );
        assert!(shown[0].shrink < shown[1].shrink, "smaller farther off");
        assert!(shown[1].at.y < 250.0, "over its head");
    }

    #[test]
    fn a_row_floats_lower_over_a_scrambler_or_a_swimmer_than_a_hanger() {
        use sim::player_state::PlayerState;
        let mut seat = PlayerState::new(1);
        assert_eq!(head_over(&seat.to_dict(), 1.6, 0.8), 1.6, "on its feet");
        seat.scrambling = true;
        assert_eq!(
            head_over(&seat.to_dict(), 1.6, 0.8),
            0.8,
            "on hands and feet"
        );
        seat.scrambling = false;
        seat.hang = 3;
        assert_eq!(
            head_over(&seat.to_dict(), 1.6, 0.8),
            1.6,
            "hanging, upright"
        );
        seat.hang = 0;
        seat.body = PlayerBody::Swimming;
        assert_eq!(head_over(&seat.to_dict(), 1.6, 0.8), 0.8, "swimming");
    }

    fn arrow_at(at: Vec2, toward: Option<Vec2>) -> Arrow {
        Arrow {
            kind: 0,
            distance: 10.0,
            at,
            toward,
        }
    }

    #[test]
    fn an_arrow_at_the_edge_slides_along_it_clear_of_the_huds_boxes() {
        let screen = Vec2::new(1000.0, 500.0);
        // The readouts' plate at the bottom left, the clock at the top middle.
        let plate = Keep {
            min: Vec2::new(32.0, 300.0),
            max: Vec2::new(300.0, 476.0),
        };
        let clock = Keep {
            min: Vec2::new(440.0, 24.0),
            max: Vec2::new(560.0, 60.0),
        };
        let under = arrow_at(Vec2::new(56.0, 444.0), Some(Vec2::new(-0.6, 0.8)));
        assert!(footprint(&under).overlaps(&plate), "the case: on the plate");
        let moved = clear_of(
            FinderMarks {
                arrows: vec![under],
                rows: Vec::new(),
            },
            &[plate, clock],
            screen,
        );
        let placed = moved.arrows[0];
        let foot = footprint(&placed);
        assert!(
            !foot.overlaps(&plate) && !foot.overlaps(&clock),
            "{placed:?}"
        );
        assert_eq!(placed.toward, under.toward, "still the way to turn");
        let on_edge = (placed.at.x - EDGE_INSET).abs() < 0.01
            || (placed.at.y - (screen.y - EDGE_INSET)).abs() < 0.01;
        assert!(on_edge, "still on the edge: {}", placed.at);
        assert!(
            placed.at.distance(under.at) < 300.0,
            "the nearest place clear: {}",
            placed.at
        );

        let top = arrow_at(Vec2::new(500.0, 56.0), Some(Vec2::NEG_Y));
        let moved = clear_of(
            FinderMarks {
                arrows: vec![top, top],
                rows: Vec::new(),
            },
            &[clock],
            screen,
        );
        assert_eq!(moved.arrows.len(), 2);
        let (a, b) = (footprint(&moved.arrows[0]), footprint(&moved.arrows[1]));
        assert!(!a.overlaps(&clock) && !b.overlaps(&clock));
        assert!(!a.overlaps(&b), "nor over each other");
    }

    #[test]
    fn an_arrow_in_view_under_a_box_stands_aside_and_points_at_it() {
        let screen = Vec2::new(1000.0, 500.0);
        let plate = Keep {
            min: Vec2::new(32.0, 300.0),
            max: Vec2::new(300.0, 476.0),
        };
        let free = arrow_at(Vec2::new(600.0, 300.0), None);
        let kept = clear_of(
            FinderMarks {
                arrows: vec![free],
                rows: Vec::new(),
            },
            &[plate],
            screen,
        );
        assert_eq!(kept.arrows, [free], "clear: as it was");

        let bonus = Vec2::new(150.0, 400.0);
        let moved = clear_of(
            FinderMarks {
                arrows: vec![arrow_at(bonus, None)],
                rows: Vec::new(),
            },
            &[plate],
            screen,
        );
        let placed = moved.arrows[0];
        assert!(!footprint(&placed).overlaps(&plate));
        let toward = placed.toward.expect("points at it from aside");
        assert!(toward.dot((bonus - placed.at).normalize()) > 0.999);
    }

    #[test]
    fn a_row_over_a_box_is_not_drawn() {
        let row = |x: f32| Row {
            seat: 1,
            at: Vec2::new(x, 200.0),
            shrink: 1.0,
            bands: vec![Band { kind: 0, copies: 2 }, Band { kind: 1, copies: 1 }],
            distance: 5.0,
        };
        let feed = Keep {
            min: Vec2::new(700.0, 100.0),
            max: Vec2::new(1000.0, 260.0),
        };
        let shown = clear_of(
            FinderMarks {
                arrows: Vec::new(),
                rows: vec![row(300.0), row(800.0)],
            },
            &[feed],
            Vec2::new(1000.0, 500.0),
        );
        assert_eq!(shown.rows, [row(300.0)]);
        let plate = row_box(&row(300.0));
        let wide =
            2.0 * (ROW_R * 2.0) + (4.0 + 10.0) * (ROW_R / BADGE_R) + 10.0 * (ROW_R / BADGE_R);
        assert!((plate.max.x - plate.min.x - (wide + 8.0)).abs() < 1e-3);
    }

    #[test]
    fn no_finder_shows_nothing() {
        let lying = [Lying {
            kind: 0,
            at: Vec3::new(0.0, 0.0, -3.0),
        }];
        let carriers = [Carrier {
            seat: 1,
            head: Vec3::new(0.0, 0.0, -3.0),
            held: vec![0],
        }];
        let none = marks(&camera(), Vec3::ZERO, 0, 0, &lying, &carriers);
        assert_eq!(none, FinderMarks::default());
        let two = marks(&camera(), Vec3::ZERO, 0, 2, &lying, &carriers);
        assert_eq!(two.arrows.len(), 1, "no more arrows than bonuses");
        assert_eq!(two.rows.len(), 1);
    }
}
