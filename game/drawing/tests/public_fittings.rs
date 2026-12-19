//! The Titanic's public rooms dressed as the Godot game dresses them.

use crate::common;

use drawing::cabin_fittings::PICTURE;
use drawing::public_fittings::{self as public, Placed, Style};
use drawing::ship_drawing;
use drawing::survey::Survey;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use std::collections::BTreeMap;
use std::sync::Arc;

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    // As `dress` gives them (C3's LampPlaces.All).
    let lamps = public::hung(layout);
    public::placements(&Survey::new(layout), sorting, Some(&lamps), None, None)
}

/// Parts counted in the rooms whose names hold `word`.
fn count(layout: &ShipLayout, placed: &[Placed], word: &str) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for each in placed {
        if layout.rooms[each.room].name.to_lowercase().contains(word) {
            *counts.entry(each.part).or_insert(0) += 1;
        }
    }
    counts
}

fn of(counts: &BTreeMap<&'static str, usize>, part: &str) -> usize {
    counts.get(part).copied().unwrap_or(0)
}

#[test]
fn the_titanics_rooms_are_dressed_in_their_manners() {
    let layout = common::ship("titanic");
    let placed = placements(&layout);
    let saloon = count(&layout, &placed, "first-class dining saloon");
    assert!(
        of(&saloon, public::SHAFT) > 10,
        "the first-class saloon's pilasters"
    );
    assert_eq!(
        of(&saloon, public::CAPITAL),
        of(&saloon, public::SHAFT),
        "a capital on each of its pilasters"
    );
    assert!(of(&saloon, public::SCONCE) > 4, "its sconces");
    assert!(of(&saloon, public::CHANDELIER) > 0, "its chandeliers");
    let second = count(&layout, &placed, "second-class dining saloon");
    assert!(
        of(&second, public::SHAFT) > 0,
        "the second-class saloon's pilasters"
    );
    assert_eq!(
        of(&second, public::CAPITAL),
        0,
        "a plain saloon's pilasters have no capitals"
    );
    let lounge = count(&layout, &placed, "first-class lounge");
    assert!(of(&lounge, public::MIRROR) > 0, "the lounge's mirrors");
    assert!(
        of(&lounge, public::CHANDELIER) > 0,
        "the lounge's chandeliers"
    );
    let smoking = count(&layout, &placed, "first-class smoking room");
    assert!(
        of(&smoking, public::SHAFT) > 0,
        "the smoking room's pilasters"
    );
    assert!(of(&smoking, PICTURE) > 0, "the smoking room's pictures");
    let reading = count(&layout, &placed, "reading and writing room");
    assert!(
        of(&reading, public::BOOKCASE) > 0,
        "the reading room's bookcases"
    );
    let landings = count(&layout, &placed, "grand staircase");
    assert!(
        of(&landings, public::CLOCK_PANEL) > 0,
        "a landing's carved clock panel"
    );
    assert!(
        of(&landings, public::CHANDELIER) > 0,
        "a landing's chandeliers"
    );
    assert_eq!(
        of(
            &count(&layout, &placed, "grand staircase, boat deck"),
            public::DOME
        ),
        1,
        "the boat deck landing's dome"
    );
    assert!(
        of(
            &count(&layout, &placed, "third-class general room"),
            public::NOTICES
        ) > 0,
        "third class's notice board"
    );
}

/// ADR 0263: her Verandah café and Café Parisien were bare cream walls over boards.
#[test]
fn the_titanics_cafes_wear_trellis_on_their_clear_walls() {
    let layout = common::ship("titanic");
    let placed = placements(&layout);
    let panels: Vec<&Placed> = placed
        .iter()
        .filter(|each| each.part == public::TRELLIS)
        .collect();
    let mut cafes = BTreeMap::new();
    for panel in &panels {
        let room = &layout.rooms[panel.room];
        assert_eq!(public::style_of(room), Style::Cafe, "{}", room.name);
        *cafes.entry(panel.room).or_insert(0) += 1;
        let at = drawing::axes::to_sim(panel.place.w_axis.truncate());
        assert!(
            room.area
                .grow(0.35)
                .has_point(sim::vec2::Vec2::new(at.x, at.z)),
            "a panel of the {} stands on its wall",
            room.name
        );
        assert!(
            (at.y - room.floor_height).abs() < 1e-3,
            "its foot on the floor"
        );
        let wide = panel.place.x_axis.truncate().length() as f64;
        assert!(
            (0.5..=1.5).contains(&wide),
            "drawn out to its stretch of wall: {wide}"
        );
    }
    let all = layout
        .rooms
        .iter()
        .filter(|room| public::style_of(room) == Style::Cafe)
        .count();
    assert_eq!(cafes.len(), all, "every café of hers");
    assert!(
        cafes.values().all(|&count| count >= 8),
        "panels to a café: {cafes:?}"
    );
}

/// A cloth is for her first and second class: third class sat at bare boards but to dine.
#[test]
fn a_third_class_table_is_laid_only_to_dine() {
    use drawing::furniture_fittings::laid;
    let named = |name: &str| ShipRoom {
        name: name.to_string(),
        ..Default::default()
    };
    assert!(laid(&named("first-class smoking room")));
    assert!(laid(&named("second-class smoking room")));
    assert!(laid(&named("third-class dining saloon")));
    assert!(!laid(&named("third-class smoking room")));
    assert!(!laid(&named("third-class general room")));
}

#[test]
fn a_rooms_name_says_its_style() {
    let room = |name: &str| ShipRoom {
        name: name.to_owned(),
        ..ShipRoom::default()
    };
    assert_eq!(
        public::style_of(&room("third-class smoking room")),
        Style::Third
    );
    assert_eq!(
        public::style_of(&room("grand staircase, A deck")),
        Style::Landing
    );
    assert_eq!(
        public::style_of(&room("first-class entrance, B deck")),
        Style::Entrance
    );
    assert_eq!(
        public::style_of(&room("verandah café and palm court")),
        Style::Cafe
    );
    assert_eq!(
        public::style_of(&room("second-class library")),
        Style::Reading
    );
}
