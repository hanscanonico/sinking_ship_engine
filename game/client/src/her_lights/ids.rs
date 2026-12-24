//! Every light's id kept apart by range, the sinking view's fires and pocket among them.

use std::ops::Range;

pub const LAMPS: Range<u64> = 0..1 << 36;
pub const DECK: Range<u64> = 1 << 36..1 << 41;
pub const FIRES: Range<u64> = 1 << 41..1 << 42;
pub const POCKET: Range<u64> = 1 << 42..(1 << 42) + 1;
pub const CARS: Range<u64> = 1 << 43..1 << 44;
pub const EYE_FILL: Range<u64> = 1 << 44..(1 << 44) + 1;
pub const FILM: Range<u64> = 1 << 45..1 << 46;

fn within(range: Range<u64>, n: u64) -> u64 {
    let id = range.start + n;
    debug_assert!(range.contains(&id), "light id {id} past {range:?}");
    id
}

/// Its point light, or its spot down.
pub fn lamp(index: usize, down: bool) -> u64 {
    within(LAMPS, index as u64 * 2 + down as u64)
}

pub fn deck(index: usize) -> u64 {
    within(DECK, index as u64)
}

/// Out of its mouth, or the wash back onto its front.
pub fn fire(fire: usize, wash: bool) -> u64 {
    within(FIRES, fire as u64 * 2 + wash as u64)
}

/// Out of its open door, past all of `fire`'s.
pub fn fire_beam(fire: usize) -> u64 {
    within(FIRES, (1 << 40) + fire as u64)
}

pub fn pocket() -> u64 {
    within(POCKET, 0)
}

/// A lift's car's lamp.
pub fn car(lift: usize) -> u64 {
    within(CARS, lift as u64)
}

pub fn eye_fill() -> u64 {
    within(EYE_FILL, 0)
}

/// The intro's own.
pub fn film(index: usize) -> u64 {
    within(FILM, index as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ranges_are_apart_and_every_ship_fits_hers() {
        let all = [LAMPS, DECK, FIRES, POCKET, CARS, EYE_FILL, FILM];
        for (i, a) in all.iter().enumerate() {
            assert!(!a.is_empty());
            for b in &all[i + 1..] {
                assert!(a.end <= b.start || b.end <= a.start, "{a:?} and {b:?}");
            }
        }
        for name in crate::her_lights::tests::FLEET {
            let config = bots::config(name, 1, 4);
            let lamps = super::super::lamps::Lamps::new(&config.ship).count() as u64;
            let railing = config.rules.railing_height;
            let deck = drawing::deck_light_places::all(&config.ship, railing).len() as u64;
            assert!(
                lamps * 2 <= LAMPS.end - LAMPS.start,
                "{name}: {lamps} lamps"
            );
            assert!(deck <= DECK.end - DECK.start, "{name}: {deck} deck lights");
        }
        assert_eq!(lamp(3, true), 7);
        assert_eq!(fire(2, true), FIRES.start + 5);
    }
}
