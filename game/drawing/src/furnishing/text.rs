//! What was furnished written back into her data's own text, the rest of it left as it stands.

use crate::data_text::{number, List};
use crate::room_furniture::{self, FURNITURE_HEIGHT};
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::fmt::Write as _;

/// Her data's text with `made` in place of the furnished boxes it held.
pub(super) fn furnished_text(text: &str, kept: usize, made: &[ShipBlocker]) -> String {
    let mut blockers = List::of(text, 2, "blockers");
    assert!(
        kept <= blockers.entries.len(),
        "fewer boxes in her text than kept"
    );
    blockers.entries.truncate(kept);
    blockers.entries.extend(made.iter().map(entry_of));
    blockers.written()
}

/// Her data's text with each moved bonus spot's point where it lies now, its height kept.
pub(super) fn spotted_text(text: &str, moved: &[(usize, Vec2)]) -> String {
    const POINT: &str = "\"point\": [";
    if moved.is_empty() {
        return text.to_owned();
    }
    let mut spots = List::of(text, 2, "bonus_spots");
    for &(index, at) in moved {
        let entry = &spots.entries[index];
        let from = entry.find(POINT).expect("a spot's point") + POINT.len();
        let to = from + entry[from..].find(']').expect("a point's end");
        let height = entry[from..to]
            .split(", ")
            .nth(1)
            .expect("a point's height");
        spots.entries[index] = format!(
            "{}{}, {height}, {}{}",
            &entry[..from],
            number(at.x),
            number(at.y),
            &entry[to..]
        );
    }
    spots.written()
}

pub(super) fn entry_of(blocker: &ShipBlocker) -> String {
    let area = blocker.area;
    let mut entry = String::new();
    let _ = write!(
        entry,
        "    {{\n      \"class\": \"ShipBlocker\",\n      \"shape\": 0,\n      \"area\": [{}, {}, {}, {}],\n      \
         \"centre\": [0, 0],\n      \"radius\": 0.0,\n      \"bottom\": {},\n      \"top\": {},\n      \
         \"fitted\": false,\n      \"name\": \"{}\"",
        number(area.position.x),
        number(area.position.y),
        number(area.size.x),
        number(area.size.y),
        number(blocker.bottom),
        number(blocker.top),
        blocker.name,
    );
    if blocker.loose {
        entry.push_str(LOOSE);
    }
    entry
}

/// How her data marks a loose blocker, after its name.
pub(super) const LOOSE: &str = ",\n      \"loose\": true";

/// Her data's text with every free-standing piece not yet marked loose marked, and how many.
pub fn loosened_text(text: &str, layout: &ShipLayout) -> (String, usize) {
    let marked: Vec<usize> = room_furniture::of(layout)
        .iter()
        .filter(|piece| piece.kind.loose() && !piece.blocker.loose)
        .map(|piece| piece.index)
        .collect();
    if marked.is_empty() {
        return (text.to_owned(), 0);
    }
    let mut blockers = List::of(text, 2, "blockers");
    assert_eq!(
        blockers.entries.len(),
        layout.blockers.len(),
        "her blockers' text"
    );
    for &index in &marked {
        blockers.entries[index].push_str(LOOSE);
    }
    (blockers.written(), marked.len())
}

/// What her data reads back for a number this module writes.
pub(super) fn as_written(value: f64) -> f64 {
    number(value).parse().expect("a number")
}

/// A top as written; a hair lower where the rounding alone would make furniture machinery.
pub(super) fn top_written(bottom: f64, high: f64) -> f64 {
    let top = as_written(bottom + high);
    if high <= FURNITURE_HEIGHT && top - bottom > FURNITURE_HEIGHT {
        as_written(top - 0.0001)
    } else {
        top
    }
}
