//! The Titanic's public rooms dressed as the Godot game dresses them.

use crate::common;

use drawing::cabin_fittings::PICTURE;
use drawing::fittings::{EveryPart, Fittings};
use drawing::paint::Finish;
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
    for (word, halls) in [
        ("grand staircase", &landings),
        ("entrance", &count(&layout, &placed, "class entrance")),
    ] {
        assert!(
            of(halls, public::SHAFT) >= 10,
            "{word}: its walls' pilasters"
        );
        assert_eq!(
            of(halls, public::CAPITAL),
            of(halls, public::SHAFT),
            "{word}: a capital on each"
        );
        assert!(of(halls, public::SCONCE) >= 4, "{word}: its sconces");
    }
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

#[test]
fn a_halls_pilasters_are_oak_under_gilt_capitals() {
    let layout = common::ship("titanic");
    let kit = EveryPart;
    let mut fittings = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
    public::dress(&mut fittings);
    let (mut shafts, mut capitals) = (0, 0);
    for stood in placements(&layout) {
        let style = public::style_of(&layout.rooms[stood.room]);
        if !matches!(style, Style::Landing | Style::Entrance) {
            continue;
        }
        let coat = |part: &str| {
            fittings
                .placements
                .iter()
                .find(|drawn| drawn.part == part && drawn.place == stood.place)
                .map(|drawn| drawn.coats.painted)
        };
        if stood.part == public::SHAFT {
            shafts += 1;
            assert_eq!(coat(public::SHAFT), Some(Some(Finish::Wood)));
        } else if stood.part == public::CAPITAL {
            capitals += 1;
            assert_eq!(coat(public::CAPITAL), Some(Some(Finish::Brass)));
        }
    }
    assert!(
        shafts >= 20 && capitals >= 20,
        "{shafts} shafts, {capitals} capitals"
    );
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
