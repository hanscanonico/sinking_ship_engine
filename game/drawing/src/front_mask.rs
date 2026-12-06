//! Where a spreading cell's first water has run to, as InnerWater draws it (WaterFronts, the
//! Godot game's FrontMask, Unity's `FrontMask`): the rectangles its fronts run out from and how
//! far each has run, a reach -1 before it starts — the sim's own answer of where its floor is
//! wet (ShipPose.reached), blended between two ticks' poses as the levels are. A front's water
//! is every point within its reach of its rectangle: across her at a station along her, an
//! interval to each front, which spans merges.

use sim::basis::Basis;
use sim::ship_pose::ShipPose;
use sim::vec4::Vec4;
use std::sync::Arc;

/// The most fronts a cell's sheet is masked by: those of its first openings.
pub const MOST: i32 = 8;

/// A cell's fronts under a pose, alpha of the way on from the pose before it where it spreads
/// then too, into rects and reaches: false, and none, while the cell is not spreading — drawn
/// whole. A pose whose fronts are not in its own ship space (a seat's framed one) is read as
/// not spreading.
pub fn of(
    now: &ShipPose,
    then: &ShipPose,
    alpha: f64,
    cell: i32,
    rects: &mut Vec<Vec4>,
    reaches: &mut Vec<f64>,
) -> bool {
    rects.clear();
    reaches.clear();
    let Some(fronts) = &now.fronts else {
        return false;
    };
    let at = cell as usize;
    if cell < 0
        || at >= now.spreading.len()
        || now.spreading[at] == 0
        || now.front_frame != Basis::IDENTITY
    {
        return false;
    }

    let span = fronts.of_cell(cell);
    let blend = then
        .fronts
        .as_ref()
        .is_some_and(|theirs| Arc::ptr_eq(theirs, fronts))
        && at < then.spreading.len()
        && then.spreading[at] == 1;
    for front in span.x..span.x + span.y.min(MOST) {
        let index = front as usize;
        let mut reach = now.reaches[index];
        if blend && then.reaches[index] >= 0.0 && reach >= 0.0 {
            reach = then.reaches[index] + ((reach - then.reaches[index]) * alpha);
        }

        rects.push(fronts.rect_of(front));
        reaches.push(reach);
    }

    true
}

/// Where across her the fronts have run at a station along her (ship x), each held back by so
/// much (its lip's width, for the water behind its lip): the intervals of z within some front's
/// reach of its rectangle, low to high and none overlapping, as pairs (low, high) into spans;
/// how many.
pub fn spans(rects: &[Vec4], reaches: &[f64], x: f64, spans: &mut Vec<f64>, back: f64) -> usize {
    spans.clear();
    for (rect, &reach) in rects.iter().zip(reaches) {
        if reach < 0.0 {
            continue;
        }

        let reach = reach - back;
        let dx = (rect.x - x).max(x - rect.z).max(0.0);
        if reach < 0.0 || dx > reach {
            continue;
        }

        let half = ((reach * reach) - (dx * dx)).sqrt();
        insert(spans, rect.y - half, rect.w + half);
    }

    spans.len() / 2
}

/// What of one set of sorted, disjoint pairs another leaves uncovered — the spans of a front's
/// lip, its water less the water behind the lip — as pairs into left: how many.
pub fn less(spans: &[f64], taken: &[f64], left: &mut Vec<f64>) -> usize {
    left.clear();
    let mut at = 0;
    for pair in spans.chunks(2) {
        let mut low = pair[0];
        let high = pair[1];
        while at < taken.len() && taken[at + 1] <= low {
            at += 2;
        }

        let mut next = at;
        while next < taken.len() && taken[next] < high {
            if taken[next] > low {
                left.push(low);
                left.push(taken[next]);
            }

            low = low.max(taken[next + 1]);
            next += 2;
        }

        if high > low {
            left.push(low);
            left.push(high);
        }
    }

    left.len() / 2
}

/// Adds an interval to sorted, disjoint pairs, merging what it overlaps.
fn insert(spans: &mut Vec<f64>, mut low: f64, mut high: f64) {
    let mut at = 0;
    while at < spans.len() && spans[at + 1] < low {
        at += 2;
    }

    let mut end = at;
    while end < spans.len() && spans[end] <= high {
        low = low.min(spans[end]);
        high = high.max(spans[end + 1]);
        end += 2;
    }

    spans.splice(at..end, [low, high]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fronts_merge_where_they_overlap_and_a_lip_is_what_its_water_leaves() {
        let rects = [Vec4::new(0.0, 0.0, 1.0, 1.0), Vec4::new(0.0, 2.0, 1.0, 3.0)];
        let mut found = Vec::new();
        assert_eq!(spans(&rects, &[0.6, 0.6], 0.5, &mut found, 0.0), 1);
        assert_eq!(found, vec![-0.6, 3.6]);
        assert_eq!(spans(&rects, &[0.2, -1.0], 0.5, &mut found, 0.0), 1);
        assert_eq!(found, vec![-0.2, 1.2]);
        let mut left = Vec::new();
        assert_eq!(less(&[0.0, 4.0], &[1.0, 2.0], &mut left), 2);
        assert_eq!(left, vec![0.0, 1.0, 2.0, 4.0]);
    }
}
