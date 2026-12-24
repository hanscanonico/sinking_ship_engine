//! Her halls' own seats, lamps and windows, each as it was photographed.

use crate::common;

use drawing::axes;
use drawing::casements::{Casement, Look};
use drawing::furniture_kind::FurnitureKind;
use drawing::grand_stair::Grand;
use drawing::hall_suites as halls;
use drawing::loose_view::{self, LOOKS};
use drawing::port_fittings;
use drawing::public_fittings::{self as public, Placed};
use drawing::room_furniture::{self, Piece};
use drawing::room_walls::{RoomWalls, HEADROOM};
use drawing::ship_drawing;
use drawing::survey::Survey;
use drawing::wall_dresser::Pane;
use sim::ship_layout::ShipLayout;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

struct Halls {
    placed: Vec<Placed>,
    lights: Vec<Pane>,
    casements: Vec<Casement>,
}

fn halls_of(layout: &Arc<ShipLayout>) -> Halls {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let lamps = public::hung(layout);
    let survey = Survey::new(layout);
    Halls {
        placed: public::placements(&survey, sorting, Some(&lamps), None, None),
        lights: survey.panes(sorting).to_vec(),
        casements: survey.casements(sorting).to_vec(),
    }
}

/// What her pieces of a kind are drawn with in the rooms whose names hold `word`.
fn drawn(layout: &ShipLayout, word: &str, kind: FurnitureKind) -> BTreeSet<&'static str> {
    room_furniture::of(layout)
        .iter()
        .filter(|piece| piece.kind == kind && piece.room.name.contains(word))
        .map(|piece| halls::part(piece).map_or("the fleet's", |(part, _)| part))
        .collect()
}

#[test]
fn each_hall_has_seats_of_its_own() {
    let layout = common::ship("titanic");
    for (word, parts) in [
        ("first-class lounge", &[halls::TUB_CHAIR][..]),
        (
            "first-class smoking room",
            &[halls::CLUB_CHAIR, halls::WING_CHAIR],
        ),
        ("reading and writing room", &[halls::SALON_CHAIR]),
        ("reception room", &[halls::CANE_CHAIR]),
        ("second-class smoking room", &[halls::CLUB_CHAIR]),
        ("second-class library", &[halls::SALON_CHAIR]),
        ("Café Parisien", &["the fleet's"]),
        ("third-class", &["the fleet's"]),
    ] {
        let found = drawn(&layout, word, FurnitureKind::Armchair);
        assert_eq!(found, parts.iter().copied().collect(), "{word}");
    }
    let tables = drawn(&layout, "reception room", FurnitureKind::Table);
    assert_eq!(tables, [halls::ROUND_TABLE].into(), "the reception's");
}

#[test]
fn each_hall_is_lit_by_lamps_of_its_own_over_every_head() {
    let layout = common::ship("titanic");
    let mut lit: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for each in &halls_of(&layout).placed {
        let Some(lamp) = halls::lamp(each.part) else {
            continue;
        };
        let room = &layout.rooms[each.room];
        lit.entry(&room.name).or_default().insert(lamp.part);
        let mount = axes::to_sim(each.place.w_axis.truncate()).y;
        let under = mount - lamp.drop - room.floor_height;
        assert!(
            under >= HEADROOM - 1e-3,
            "{}'s {} comes down to {under:.2} m over its floor",
            room.name,
            lamp.part
        );
    }
    for (name, part) in [
        ("first-class lounge", halls::ELECTROLIER.part),
        ("first-class dining saloon", halls::ELECTROLIER.part),
        ("first-class smoking room", halls::CLUSTER.part),
        ("reading and writing room", halls::BOWL.part),
        ("reception room", halls::BOWL.part),
        ("à la carte restaurant", halls::BOWL.part),
        ("Café Parisien", halls::HOLDER.part),
        ("second-class smoking room", halls::HOLDER.part),
    ] {
        assert_eq!(lit.get(name), Some(&[part].into()), "{name}");
    }
}

#[test]
fn every_light_of_her_halls_is_behind_a_window_of_its_own_look() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    let mut looks: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for each in &halls.casements {
        let look = format!("{:?}", each.look);
        let room = &layout.rooms[each.room];
        looks.entry(&room.name).or_default().insert(look);
    }
    let mut brass = Vec::new();
    for (name, look) in [
        ("first-class lounge", Look::Curtained),
        ("reading and writing room", Look::Curtained),
        ("à la carte restaurant", Look::Curtained),
        ("first-class smoking room", Look::Stained),
        ("second-class smoking room", Look::Square),
        ("second-class entrance, boat deck", Look::Square),
        ("first-class entrance, B deck", Look::Square),
        ("Café Parisien", Look::Square),
        ("gymnasium", Look::Arched),
        ("verandah café and palm court", Look::Arched),
        ("grand staircase, boat deck", Look::Arched),
        ("reception room", Look::Leaded),
        ("first-class dining saloon", Look::Leaded),
        ("first-class entrance, D deck", Look::Leaded),
    ] {
        let only = BTreeSet::from([format!("{look:?}")]);
        if looks.get(name) != Some(&only) {
            brass.push(format!("{name}: {:?}", looks.get(name)));
        }
        let behind = |light: &&Pane| {
            let same = |each: &Casement| {
                (each.room, each.side, each.along) == (light.room, light.side, light.along)
            };
            layout.rooms[light.room].name == name && !halls.casements.iter().any(same)
        };
        brass.extend(halls.lights.iter().filter(behind).map(|light| {
            let at = light.centre;
            format!("{name} {:.2} {:.2} {:.2}", at.x, at.y, at.z)
        }));
    }
    assert!(brass.is_empty(), "in brass still:\n{}", brass.join("\n"));
    assert_eq!(
        looks.get("third-class smoking room"),
        None,
        "third class's frames"
    );
}

#[test]
fn a_stained_window_and_the_next_are_two_pictures() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    let mut stained: Vec<&Casement> = halls
        .casements
        .iter()
        .filter(|each| each.look == Look::Stained)
        .collect();
    assert!(stained.len() > 20, "{} stained windows", stained.len());
    stained.sort_by(|a, b| a.side.cmp(&b.side).then(a.along.total_cmp(&b.along)));
    for pair in stained.windows(2) {
        let [one, next] = pair else { continue };
        let picture = one.look.part(one.nth);
        assert!(
            one.side != next.side || picture != next.look.part(next.nth),
            "two of {picture} side by side at {:.2}",
            next.along
        );
    }
}

/// A partition behind its glass would cut it in two.
#[test]
fn each_room_of_a_house_has_whole_windows() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    let mut whole = 0;
    for light in halls.lights.iter().filter(|light| !light.porthole) {
        let area = layout.rooms[light.room].area;
        let (from, to) = match light.side % 2 {
            0 => (area.position.x, area.end().x),
            _ => (area.position.y, area.end().y),
        };
        let half = port_fittings::WIDE as f64 * 0.5;
        assert!(
            light.along - half >= from && light.along + half <= to,
            "{}'s window at {:.2} reaches out of {from:.2} to {to:.2}",
            layout.rooms[light.room].name,
            light.along
        );
        whole += 1;
    }
    assert!(whole > 300, "{whole} windows");
}

/// The pieces of a kind in the hall of that name.
fn stood<'a>(pieces: &'a [Piece<'a>], hall: &str, kind: FurnitureKind) -> Vec<&'a Piece<'a>> {
    pieces
        .iter()
        .filter(|piece| piece.kind == kind && piece.room.name == hall)
        .collect()
}

#[test]
fn each_hall_has_its_hearth_its_piano_and_its_palms() {
    let layout = common::ship("titanic");
    let pieces = room_furniture::of(&layout);
    for (hall, kind, count) in [
        ("first-class lounge", FurnitureKind::Fireplace, 1),
        ("reading and writing room", FurnitureKind::Fireplace, 1),
        ("first-class smoking room", FurnitureKind::Fireplace, 1),
        ("parlour suite sitting room", FurnitureKind::Fireplace, 2),
        ("reception room", FurnitureKind::GrandPiano, 1),
        ("grand staircase, boat deck", FurnitureKind::UprightPiano, 1),
        ("first-class dining saloon", FurnitureKind::UprightPiano, 1),
        (
            "second-class entrance, C deck",
            FurnitureKind::UprightPiano,
            1,
        ),
        ("second-class dining saloon", FurnitureKind::UprightPiano, 1),
        ("third-class general room", FurnitureKind::UprightPiano, 1),
        ("first-class lounge", FurnitureKind::Palm, 2),
        ("reading and writing room", FurnitureKind::Palm, 2),
        ("verandah café and palm court", FurnitureKind::Palm, 8),
        ("Café Parisien", FurnitureKind::Palm, 2),
        ("reception room, B deck", FurnitureKind::Palm, 3),
        ("reception room", FurnitureKind::Palm, 6),
    ] {
        let found = stood(&pieces, hall, kind).len();
        assert_eq!(found, count, "{hall}: {}", kind.name());
    }
    let hearths = stood(
        &pieces,
        "first-class smoking room",
        FurnitureKind::Fireplace,
    );
    let drawn = halls::part(hearths[0]).map(|(part, _)| part);
    assert_eq!(drawn, Some(halls::SMOKING_FIREPLACE), "under its seascape");
}

#[test]
fn a_tapestry_faces_whoever_comes_down_to_dinner() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    let mut hung = halls.placed.iter().filter(|p| p.part == public::TAPESTRY);
    let one = hung.next().expect("her tapestry");
    assert_eq!(hung.count(), 0, "the only one of its kind");
    assert_eq!(layout.rooms[one.room].name, "reception room");
    let storeys = Grand::of(&layout).storeys;
    let floor = layout.rooms[one.room].floor_height;
    let foot = storeys.iter().find(|s| (s.deck - floor).abs() < 0.01);
    let foot = foot.expect("the flight down to the reception room");
    let (at, faces) = (one.place.w_axis, one.place.z_axis);
    let before = foot.foot - f64::from(at.x);
    assert!((3.0..8.0).contains(&before), "{before:.2} m off its foot");
    assert!((f64::from(at.z) - foot.middle).abs() < 0.1);
    assert!(faces.x > 0.99, "it faces her bow: {faces}");
}

#[test]
fn the_lounges_books_stand_between_its_palms() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    let lounge = |room: usize| layout.rooms[room].name == "first-class lounge";
    let bays = halls.placed.iter();
    let bays = bays.filter(|p| p.part == public::BOOKCASE && lounge(p.room));
    let bays: Vec<f64> = bays.map(|p| f64::from(p.place.w_axis.z)).collect();
    assert_eq!(bays.len(), 2, "{bays:?}");
    let pieces = room_furniture::of(&layout);
    let mut palms: Vec<f64> = stood(&pieces, "first-class lounge", FurnitureKind::Palm)
        .iter()
        .map(|palm| palm.blocker.area.get_center().y)
        .collect();
    palms.sort_by(f64::total_cmp);
    assert!(bays.iter().all(|&z| z > palms[0] && z < palms[1]));
}

#[test]
fn a_mirror_hangs_clear_of_the_pilasters() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    let of = |part: &'static str| halls.placed.iter().filter(move |p| p.part == part);
    for mirror in of(public::MIRROR) {
        for shaft in of(public::SHAFT).filter(|shaft| shaft.room == mirror.room) {
            let off = (shaft.place.w_axis - mirror.place.w_axis).truncate();
            let out = off.dot(mirror.place.z_axis.truncate()).abs();
            let along = off.dot(mirror.place.x_axis.truncate()).abs();
            let clear = (public::MIRROR_HALF + public::PILASTER_HALF) as f32;
            assert!(
                out > 0.3 || along >= clear,
                "{}: a pilaster {along:.2} m off a mirror's middle",
                layout.rooms[mirror.room].name
            );
        }
    }
}

#[test]
fn a_piano_and_its_stool_face_each_other() {
    let layout = common::ship("titanic");
    let pieces = room_furniture::of(&layout);
    let pianos: Vec<&Piece> = pieces.iter().filter(|piece| piece.kind.played()).collect();
    assert_eq!(pianos.len(), 6);
    for piano in pianos {
        let at = piano.blocker.area.get_center();
        let off = |stool: &&Piece| stool.blocker.area.get_center().distance_to(at);
        let stool = pieces
            .iter()
            .filter(|piece| {
                piece.kind == FurnitureKind::Chair && piece.room_index == piano.room_index
            })
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .expect("a stool");
        let out = stool.blocker.area.get_center() - at;
        let name = &piano.room.name;
        assert!(off(&stool) < 1.6, "{name}: {:.2} m off", off(&stool));
        assert!(out.dot(piano.facing) > 0.9 * out.length(), "{name}'s keys");
        assert!(
            stool.facing.dot(piano.facing) < -0.9,
            "{name}: the player's back is to it"
        );
    }
}

#[test]
fn the_restaurants_tables_are_laid_with_covers_of_their_own_for_who_sits_there() {
    let layout = common::ship("titanic");
    let mut laid: BTreeMap<&str, usize> = BTreeMap::new();
    for (table, look) in layout.props.iter().zip(loose_view::looks_of(&layout)) {
        if table.kind != loose_view::TABLE {
            continue;
        }
        let covers = LOOKS[look.expect("drawn")].laid.expect("covers");
        let room = &layout.rooms[layout.room_at(table.pos, 0.35) as usize].name;
        let own = covers != "table_laid";
        assert_eq!(own, room.contains("restaurant"), "{room}: {covers}");
        *laid.entry(covers).or_default() += 1;
        let (sin, cos) = table.facing_deg.to_radians().sin_cos();
        let chairs: Vec<f64> = (layout.props.iter())
            .filter(|prop| prop.kind == loose_view::CHAIR)
            .map(|prop| prop.pos - table.pos)
            .filter(|off| off.length() < 1.0)
            .map(|off| (off.x * cos + off.z * sin).abs())
            .collect();
        if covers == "covers_two" {
            assert_eq!(chairs.len(), 2, "{room}");
            let ends = chairs.iter().all(|&along| along > 0.8);
            assert!(ends, "{room}: a chair beside its cover, {chairs:?}");
        } else {
            assert_eq!(chairs.len(), 4, "{room}");
        }
    }
    let expected = [("covers_four", 21), ("covers_two", 4), ("table_laid", 97)];
    assert_eq!(laid, expected.into());
}

#[test]
fn a_halls_windows_are_clear_of_each_other_and_of_its_walls_ends() {
    let layout = common::ship("titanic");
    let Halls { casements, .. } = halls_of(&layout);
    let mut walls = RoomWalls::new(Arc::clone(&layout));
    for (at, each) in casements.iter().enumerate() {
        let name = &layout.rooms[each.room].name;
        let half = each.look.reach().half * each.wide;
        let (from, to) = (each.along - half, each.along + half);
        assert!((0.5..=1.0).contains(&each.wide), "{name}: {}", each.wide);
        assert!(
            walls
                .of(each.room)
                .iter()
                .any(|run| run.side == each.side && run.from <= from && run.to >= to),
            "{name}: a window at {:.2} past its wall's end",
            each.along
        );
        for other in &casements[at + 1..] {
            let apart = (other.along - each.along).abs();
            let both = half + other.look.reach().half * other.wide;
            assert!(
                (other.room, other.side) != (each.room, each.side) || apart >= both,
                "{name}: two windows {apart:.2} m apart, one over the other"
            );
        }
    }
}

#[test]
fn nothing_on_a_halls_wall_hangs_over_its_windows() {
    let layout = common::ship("titanic");
    let halls = halls_of(&layout);
    for each in &halls.placed {
        let half = match each.part {
            public::SHAFT => public::PILASTER_HALF,
            public::MIRROR => public::MIRROR_HALF,
            public::SCONCE => public::SCONCE_HALF,
            _ => continue,
        };
        let at = axes::to_sim(each.place.w_axis.truncate());
        for window in halls.casements.iter().filter(|one| one.room == each.room) {
            let normal = window.normal();
            let off = at - window.centre;
            let out = off.x * normal.x + off.z * normal.y;
            let along = (off.x * normal.y - off.z * normal.x).abs();
            assert!(
                out.abs() > 0.3 || along >= half + window.look.reach().half * window.wide,
                "{}: a {} over the window at {:.2}",
                layout.rooms[each.room].name,
                each.part,
                window.along
            );
        }
    }
}
