//! How a public room is done out, by its name.

use sim::ship_room::ShipRoom;

/// LinerPublic.Style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Saloon,
    Landing,
    Entrance,
    Smoking,
    Lounge,
    Reading,
    Cafe,
    Restaurant,
    Reception,
    Third,
}

/// The first a room's name holds, any case, says its Style (LinerPublic.STYLES).
const STYLES: [(&str, Style); 13] = [
    ("third-class entrance", Style::Third),
    ("third-class smoking", Style::Third),
    ("staircase", Style::Landing),
    ("entrance", Style::Entrance),
    ("smoking", Style::Smoking),
    ("lounge", Style::Lounge),
    ("reading", Style::Reading),
    ("library", Style::Reading),
    ("café", Style::Cafe),
    ("restaurant", Style::Restaurant),
    ("reception", Style::Reception),
    ("general room", Style::Third),
    ("open space", Style::Third),
];

pub fn style_of(room: &ShipRoom) -> Style {
    style_named(&room.name)
}

pub(crate) fn style_named(name: &str) -> Style {
    let named = name.to_lowercase();
    STYLES
        .iter()
        .find(|(word, _)| named.contains(word))
        .map_or(Style::Saloon, |&(_, style)| style)
}

pub const CHANDELIER: &str = "chandelier";
pub const CHANDELIER_DROP: f64 = 0.44;
pub const CHANDELIER_REACH: f64 = 0.55;

/// Under its mount: a chandelier's light, among its bulbs, and its weight's middle.
pub const CHANDELIER_LIGHT: f32 = 0.2;
