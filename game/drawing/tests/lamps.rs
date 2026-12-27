//! Where her lamps hang and how they are lit (Unity's LampPlacesTests and ShipLampsTests).

use crate::common;

use drawing::grand_stair::Grand;
use drawing::lamp_places::{self, Hung, Overhead};
use drawing::room_kind::RoomKind;
use drawing::room_kinds;
use drawing::ship_lamps::{self, Planned, ShipLamps};
use glam::Quat;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A pose of no water, every cell lit so, her origin so high over the sea.
fn afloat(layout: &ShipLayout, power: Power, height: f64) -> ShipPose {
    let structure = layout.structure.clone().expect("her cells");
    let cells = structure.cells.len();
    let mut pose = ShipPose::new(
        0.0,
        0.0,
        0.0,
        Transform3D::new(sim::basis::Basis::IDENTITY, Vec3::new(0.0, height, 0.0)),
    );
    pose.levels = vec![-100.0; cells];
    pose.lit = vec![power as u8; cells];
    pose.cells = Some(Arc::new(CellMap::new(structure)));
    pose
}

fn lamps_of(layout: &Arc<ShipLayout>) -> ShipLamps {
    ShipLamps::new(layout.clone(), ship_lamps::plan(layout, false), false)
}

// LampPlacesTests

#[test]
fn a_lamp_hung_high_reaches_the_floor() {
    assert_eq!(
        ship_lamps::reaching(lamp_places::HEIGHT),
        lamp_places::RANGE
    );
    assert_eq!(ship_lamps::reaching(1.0), lamp_places::RANGE);
    assert!(
        ship_lamps::reaching(9.0) >= 9.0 + 3.0,
        "the floor of a boiler room"
    );
}

#[test]
fn a_crawl_spaces_lamps_hang_under_its_own_deckhead_and_light_from_there() {
    for name in ["steamer", "titanic"] {
        let layout = common::load_ship(name);
        let plan = ship_lamps::plan(&layout, false);
        let mut places = plan.lamps.iter();
        let mut crawled = 0;
        for (room, hung) in &plan.lit {
            let room = &layout.rooms[*room];
            for one in hung {
                let (place, _) = places.next().expect("a place to each lamp");
                if !room.crawl_space {
                    continue;
                }
                crawled += 1;
                // No deck of hers lies between its floor and its lamp: it is not in the room over.
                let least = room.floor_height + lamp_places::CRAWL_HEADROOM;
                for platform in &layout.platforms {
                    let under = platform.height - 0.2;
                    let between = under >= least && under < one.light.y - 0.01;
                    assert!(
                        !(between && platform.contains(one.light.x, one.light.z)),
                        "{name}: {} has a lamp at {}, over the deck at {under}",
                        room.name,
                        one.light.y
                    );
                }
                assert_eq!(*place, one.light, "{name}: {}", room.name);
            }
        }
        assert!(crawled > 0, "{name} has crawl spaces, and they are lit");
    }
    let titanic = common::load_ship("titanic");
    let bottom = (titanic.rooms.iter())
        .find(|room| room.name == "boiler room 4 double bottom")
        .expect("the double bottom the owner crawled");
    let cells = titanic.structure.clone().map(CellMap::new);
    let lamps = lamp_places::all(&titanic, bottom, cells.as_ref(), None);
    assert_eq!(lamps.len(), 6);
    for lamp in lamps {
        let over = lamp.light.y - bottom.floor_height;
        assert!(over > 1.2 && over < 1.6, "under her tank top: {over}");
    }
}

/// ADR 0272: under a deckhead lower than `HEIGHT`, a lamp lit the deck over it, or lit nothing.
#[test]
fn no_lamp_lights_from_over_its_own_bulb() {
    let mut low = 0;
    for name in common::FLEET {
        let layout = common::load_ship(name);
        let plan = ship_lamps::plan(&layout, false);
        let mut places = plan.lamps.iter();
        for (room, hung) in &plan.lit {
            let room = &layout.rooms[*room];
            for one in hung {
                let (place, _) = places.next().expect("a place to each lamp");
                let most = room.floor_height + lamp_places::HEIGHT;
                assert!(
                    place.y <= one.light.y && place.y <= most,
                    "{name}: {} is lit from {}, its bulb at {}",
                    room.name,
                    place.y,
                    one.light.y
                );
                if one.light.y < most {
                    low += 1;
                    assert_eq!(place.y, one.light.y, "{name}: {}", room.name);
                }
            }
        }
    }
    assert!(low > 250, "her low rooms' lamps: {low}");

    // The trawler's side passages are 1.88 m high: their lamps lit from her working deck's cell.
    let trawler = common::load_ship("trawler");
    let structure = trawler.structure.clone().expect("her cells");
    let map = CellMap::new(structure.clone());
    let plan = ship_lamps::plan(&trawler, false);
    let mut places = plan.lamps.iter();
    let mut passages = 0;
    for (room, hung) in &plan.lit {
        let room = &trawler.rooms[*room];
        for _ in hung {
            let (place, _) = places.next().expect("a place to each lamp");
            if !room.name.contains("side passage") && room.name != "wheelhouse" {
                continue;
            }
            passages += 1;
            let cell = map.cell_at(*place);
            assert!(cell >= 0, "{} is lit from none of her cells", room.name);
            let rooms = &structure.cells[cell as usize].rooms;
            assert!(rooms.contains(&room.name), "{}: {rooms:?}", room.name);
        }
    }
    assert_eq!(passages, 5);
}

/// ADR 0273: the steamer's steering gear rises into her poop space, a cell that lists no room.
#[test]
fn a_lamp_hung_up_into_a_cell_of_no_room_takes_its_own_rooms_power() {
    let layout = common::ship("steamer");
    let structure = layout.structure.clone().expect("her cells");
    let map = CellMap::new(structure.clone());
    let own = (structure.cells.iter())
        .position(|cell| cell.rooms.iter().any(|name| name == "steering gear"))
        .expect("the cell that lists her steering gear");
    for (rest, its, said) in [
        (Power::Dark, Power::Main, "lit by its own cell alone"),
        (Power::Main, Power::Dark, "dark with its own cell"),
    ] {
        let mut lamps = lamps_of(&layout);
        let mut pose = afloat(&layout, rest, 0.0);
        pose.lit[own] = its as u8;
        lamps.show(&pose, None);
        let mut hung_up = 0;
        for index in 0..lamps.count() {
            let lamp = lamps.lamp(index);
            let at = map.cell_at(lamp.place);
            let listed = at >= 0 && !structure.cells[at as usize].rooms.is_empty();
            if layout.rooms[lamp.room].name == "steering gear" {
                assert!(!listed, "her steering gear's lamps hang in her poop space");
                assert_eq!(lamps.power(index), its, "{said}");
                hung_up += 1;
            } else if listed && at as usize != own {
                assert_eq!(
                    lamps.power(index),
                    rest,
                    "a lamp in a cell of rooms is that cell's"
                );
            }
        }
        assert_eq!(hung_up, 2);
    }
}

#[test]
fn her_lamps_placed_over_the_index_are_those_scanned() {
    for name in ["steamer", "titanic", "trawler"] {
        let layout = common::load_ship(name);
        let cells = layout.structure.clone().map(CellMap::new);
        let kinds = room_kinds::of(&layout, None);
        let overhead = Overhead::new(&layout);
        let mut lamps = 0;
        for (index, room) in layout.rooms.iter().enumerate() {
            let scanned =
                lamp_places::all_of_kind(&layout, room, cells.as_ref(), kinds[index], None);
            let indexed = lamp_places::all_of_kind(
                &layout,
                room,
                cells.as_ref(),
                kinds[index],
                Some(&overhead),
            );
            assert_eq!(indexed, scanned, "{name}: {}", room.name);
            lamps += scanned.len();
            let middle = room.area.get_center();
            assert_eq!(
                lamp_places::deckhead(&layout, middle, room.floor_height, Some(&overhead))
                    .to_bits(),
                lamp_places::deckhead(&layout, middle, room.floor_height, None).to_bits(),
                "{}'s deckhead",
                room.name
            );
            let height = room.floor_height + lamp_places::ON_WALL;
            assert_eq!(
                lamp_places::wall(&layout, room, height, Some(&overhead)),
                lamp_places::wall(&layout, room, height, None),
                "{}'s wall",
                room.name
            );
        }

        assert!(lamps > 0, "{name} has lamps");
    }
}

#[test]
fn a_small_room_has_its_one_lamp() {
    let layout = common::load_ship("steamer");
    let cells = CellMap::new(layout.structure.clone().unwrap());
    for room in &layout.rooms {
        if room.crawl_space
            || room.area.size.x > lamp_places::SPACING
            || room.area.size.y > lamp_places::SPACING
        {
            continue;
        }

        let lamps = lamp_places::all(&layout, room, Some(&cells), None);
        assert_eq!(lamps.len(), 1, "{}", room.name);
        assert_eq!(
            lamps[0].light,
            lamp_places::of(&layout, room, Some(&cells), None).light,
            "{}",
            room.name
        );
    }
}

fn holds(area: Rect2, lamp: &Hung) -> bool {
    area.has_point(Vec2::new(lamp.light.x, lamp.light.z))
}

#[test]
fn a_big_room_is_lit_all_over() {
    let layout = common::load_ship("titanic");
    let cells = CellMap::new(layout.structure.clone().unwrap());
    let stairs = Grand::of(&layout);
    let mut big = 0;
    for room in &layout.rooms {
        if room.crawl_space
            || (room.area.size.x <= lamp_places::SPACING
                && room.area.size.y <= lamp_places::SPACING)
        {
            continue;
        }

        let lamps = lamp_places::all(&layout, room, Some(&cells), None);
        big += 1;
        for lamp in &lamps {
            assert!(
                holds(room.area.grow(0.01), lamp),
                "{}: a lamp over the room",
                room.name
            );
            assert!(
                lamp.light.y > room.floor_height + 1.5,
                "{}: a lamp in a body's way",
                room.name
            );
        }

        // Every square of the grid with a deckhead over its middle, and no well, has its own lamp.
        let across = lamp_places::along(room.area.size.x);
        let down = lamp_places::along(room.area.size.y);
        let square = Vec2::new(
            room.area.size.x / across as f64,
            room.area.size.y / down as f64,
        );
        for i in 0..across {
            for j in 0..down {
                let low = room.area.position + Vec2::new(square.x * i as f64, square.y * j as f64);
                let middle = low + (square * 0.5);
                if lamp_places::deckhead(&layout, middle, room.floor_height, None).is_nan()
                    || stairs.takes(middle, room.floor_height)
                {
                    continue;
                }

                let cell = Rect2::new(low, square).grow(0.01);
                assert!(
                    lamps.iter().any(|lamp| holds(cell, lamp)),
                    "{}: a square of it with no lamp",
                    room.name
                );
            }
        }
    }

    assert!(big > 20, "her big rooms: {big}");
    let open = layout
        .rooms
        .iter()
        .filter(|room| !room.crawl_space)
        .max_by(|a, b| {
            let area = |r: &&sim::ship_room::ShipRoom| r.area.size.x * r.area.size.y;
            area(a).total_cmp(&area(b))
        })
        .unwrap();
    let lit = lamp_places::all(&layout, open, Some(&cells), None);
    assert!(
        lit.len() >= 6,
        "her biggest room, {}: {} m by {}",
        open.name,
        open.area.size.x,
        open.area.size.y
    );
    let mut x = open.area.position.x + 0.5;
    while x < open.area.end().x {
        let mut z = open.area.position.y + 0.5;
        while z < open.area.end().y {
            let nearest = lit
                .iter()
                .map(|lamp| Vec2::new(lamp.light.x - x, lamp.light.z - z).length())
                .fold(f64::MAX, f64::min);
            assert!(
                nearest <= lamp_places::RANGE as f64,
                "its floor at {x}, {z} out of every lamp's reach"
            );
            z += 1.0;
        }

        x += 1.0;
    }
}

#[test]
fn her_great_rooms_are_lit_by_electroliers() {
    let layout = common::load_ship("titanic");
    let cells = CellMap::new(layout.structure.clone().unwrap());
    let kinds = room_kinds::of(&layout, None);
    let stairs = Grand::of(&layout);
    let mut great = 0;
    for (index, room) in layout.rooms.iter().enumerate() {
        if room.crawl_space {
            continue;
        }

        let lamps = lamp_places::all_of_kind(&layout, room, Some(&cells), kinds[index], None);
        if !lamp_places::great(kinds[index]) {
            for lamp in &lamps {
                assert_eq!(
                    lamp.bulbs, 1,
                    "{}: a small room's lamp is one bulb",
                    room.name
                );
                assert_eq!(lamp.reach, 0.0, "{}", room.name);
            }

            continue;
        }

        great += 1;
        let square = Vec2::new(
            room.area.size.x / lamp_places::along(room.area.size.x) as f64,
            room.area.size.y / lamp_places::along(room.area.size.y) as f64,
        );
        for lamp in &lamps {
            if stairs.flames().any(|flame| flame.light == lamp.light) {
                assert_eq!(lamp.bulbs, 1, "{}: a stair's flame", room.name);
                continue;
            }
            let drop = lamp.light.y - room.floor_height;
            let corner =
                ((square.x * square.x * 0.25) + (square.y * square.y * 0.25) + (drop * drop))
                    .sqrt();
            assert!(
                (1..=lamp_places::MOST_BULBS).contains(&lamp.bulbs),
                "{}",
                room.name
            );
            assert!(
                lamp.reach >= f64::min(lamp_places::REACH_MOST, corner),
                "{}: its lamps reach the corners of their squares",
                room.name
            );
            assert!(lamp.reach <= lamp_places::REACH_MOST, "{}", room.name);
        }
    }

    assert!(great > 10, "her great rooms: {great}");
    let saloon = layout
        .rooms
        .iter()
        .find(|room| room.name == "first-class dining saloon")
        .unwrap();
    let bulbs: i32 =
        lamp_places::all_of_kind(&layout, saloon, Some(&cells), RoomKind::Dining, None)
            .iter()
            .map(|lamp| lamp.bulbs)
            .sum();
    let lumens = bulbs as f64 * lamp_places::LUMENS as f64 / saloon.area.get_area();
    assert!(
        lumens >= lamp_places::LIGHTING * 0.8,
        "her dining saloon is lit to the square metre as a cabin: {lumens}"
    );
}

#[test]
fn an_electrolier_is_sized_to_its_square() {
    let height = lamp_places::HEIGHT;
    assert_eq!(
        lamp_places::bulbs(Vec2::new(3.0, 3.0), height),
        1,
        "a cabin's square"
    );
    assert!(
        lamp_places::bulbs(Vec2::new(7.0, 7.0), height) > 4,
        "a saloon's square"
    );
    assert_eq!(
        lamp_places::bulbs(Vec2::new(7.0, 7.0), 9.0),
        lamp_places::MOST_BULBS,
        "hung high, as many as it may"
    );
    assert_eq!(
        lamp_places::reaching(Vec2::new(1.0, 1.0), height),
        lamp_places::RANGE as f64,
        "never under a lamp's own reach"
    );
    assert!(lamp_places::reaching(Vec2::new(8.0, 8.0), height) > (32.0f64 + 4.5).sqrt());
    assert_eq!(
        lamp_places::reaching(Vec2::new(30.0, 30.0), 12.0),
        lamp_places::REACH_MOST
    );
}

// ShipLampsTests

const FULL: Power = Power::Main;
const DIM: Power = Power::Emergency;
const OUT: Power = Power::Dark;

#[test]
fn a_lamp_flickers_a_moment_as_its_power_drops() {
    let (mut old, mut fresh) = (0, 0);
    let mut since = 0.0;
    while since < ship_lamps::FAILING {
        let shown = ship_lamps::glow(DIM, FULL, since, 100.0 + since);
        assert!(shown == DIM || shown == FULL, "between the two");
        old += (shown == FULL) as i32;
        fresh += (shown == DIM) as i32;
        since += 1.0 / 30.0;
    }

    assert!(old > 0, "holding the old a while");
    assert!(fresh > 0, "and the new");
    assert_eq!(ship_lamps::glow(OUT, FULL, ship_lamps::FAILING, 200.0), OUT);
    assert_eq!(
        ship_lamps::glow(OUT, DIM, -1.0, 200.0),
        OUT,
        "a drop yet to come is none"
    );
}

#[test]
fn a_lamp_coming_up_comes_up_at_once() {
    let mut since = 0.0;
    while since < ship_lamps::FAILING {
        assert_eq!(ship_lamps::glow(FULL, DIM, since, 50.0 + since), FULL);
        assert_eq!(ship_lamps::glow(DIM, OUT, since, 50.0 + since), DIM);
        since += 0.05;
    }
}

#[test]
fn the_same_moment_flickers_the_same_way() {
    let mut since = 0.0;
    while since < ship_lamps::FAILING {
        assert_eq!(
            ship_lamps::glow(DIM, FULL, since, 7.0 + since),
            ship_lamps::glow(DIM, FULL, since, 7.0 + since)
        );
        since += 0.1;
    }
}

#[test]
fn a_lamp_is_written_only_when_it_changes() {
    let layout = common::ship("steamer");
    let mut lamps = lamps_of(&layout);
    let pose = afloat(&layout, Power::Main, 0.0);
    lamps.show(&pose, Some(1.0));
    assert!(lamps.written > 0, "the first showing sets every lamp");
    lamps.show(&pose, Some(1.0 + 1.0 / 30.0));
    assert_eq!(lamps.written, 0, "nothing changed, nothing written");
}

#[test]
fn lamps_that_forget_are_shown_as_new_ones_are() {
    let layout = common::ship("steamer");
    let (lit, failing) = (
        afloat(&layout, Power::Main, 0.0),
        afloat(&layout, Power::Emergency, 0.0),
    );
    let at = 300.0;
    let powers = |lamps: &mut ShipLamps| {
        lamps.show(&failing, Some(at));
        (0..lamps.count())
            .map(|index| lamps.power(index))
            .collect::<Vec<_>>()
    };
    let new = powers(&mut lamps_of(&layout));
    let mut lamps = lamps_of(&layout);
    lamps.show(&lit, Some(7.0));
    assert_ne!(powers(&mut lamps), new, "her power's drop flickers");
    lamps.show(&lit, Some(7.0));
    lamps.forget();
    assert_eq!(powers(&mut lamps), new);
}

/// The eye of capture 702, in the Titanic's first-class smoking room, she lit throughout.
fn titanic_lit() -> (Arc<ShipLayout>, ShipLamps, ShipPose, Vec3) {
    let layout = common::ship("titanic");
    let lamps = lamps_of(&layout);
    let pose = afloat(&layout, Power::Main, 0.0);
    (layout, lamps, pose, Vec3::new(-65.3, 7.1, -3.5))
}

fn shadowed(lamps: &ShipLamps) -> usize {
    (0..lamps.count())
        .filter(|&i| lamps.casts_shadow(i))
        .count()
}

#[test]
fn a_lit_ship_keeps_her_lights_near_the_eye_within_the_screens_lists() {
    let (layout, mut lamps, pose, eye) = titanic_lit();
    lamps.show(&pose, Some(1.0));
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    let mut on = 0;
    let mut own = false;
    for index in 0..lamps.count() {
        if lamps.lamp_on(index) {
            on += 1;
            own |= layout.rooms[lamps.lamp(index).room]
                .name
                .contains("first-class smoking room");
        }
    }

    assert!(
        (10..=ship_lamps::MOST_LAMPS).contains(&on),
        "her nearest lamps: {on}"
    );
    assert!(own, "the room the eye stands in is lit");
}

#[test]
fn her_lamps_are_made_off_and_only_those_near_the_eye_come_on() {
    let (_, mut lamps, pose, eye) = titanic_lit();
    assert!(lamps.count() > 1000, "a Titanic's lamps: {}", lamps.count());
    assert!(
        (0..lamps.count()).all(|i| !lamps.lamp_on(i) && !lamps.down_on(i)),
        "made off"
    );
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    lamps.show(&pose, Some(1.0));
    let on = (0..lamps.count()).filter(|&i| lamps.lamp_on(i)).count();
    assert!(
        (1..=ship_lamps::MOST_LAMPS).contains(&on),
        "only the lamps nearest the eye on: {on}"
    );
}

#[test]
fn her_shadowed_lamps_are_drawn_again_as_she_turns_a_few_a_frame() {
    let (_, mut lamps, pose, eye) = titanic_lit();
    lamps.show(&pose, Some(1.0));
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    let shadowed = shadowed(&lamps);
    assert!(
        shadowed > ship_lamps::TURNED_A_FRAME,
        "more lamps shadowed than drawn again a frame"
    );
    let before = lamps.turned_redraws;
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    assert_eq!(
        lamps.turned_redraws, before,
        "standing as they were drawn, none drawn again"
    );

    let turned = Quat::from_rotation_z((ship_lamps::SHADOW_TURN * 2.0).to_radians());
    let mut frames = 0;
    while lamps.turned_redraws - before < shadowed && frames < 100 {
        let was = lamps.turned_redraws;
        lamps.shade(eye, Vec3::ZERO, turned);
        assert!((1..=ship_lamps::TURNED_A_FRAME).contains(&(lamps.turned_redraws - was)));
        frames += 1;
    }

    assert_eq!(
        lamps.turned_redraws - before,
        shadowed,
        "every shadowed lamp drawn again once"
    );
    assert_eq!(frames, shadowed.div_ceil(ship_lamps::TURNED_A_FRAME));
    let done = lamps.turned_redraws;
    lamps.shade(eye, Vec3::ZERO, turned);
    assert_eq!(
        lamps.turned_redraws, done,
        "none again until she turns further"
    );
}

#[test]
fn her_lamps_take_their_shadows_a_few_a_frame_unless_the_eye_jumps() {
    let (_, mut lamps, pose, eye) = titanic_lit();
    let still = Quat::IDENTITY;
    lamps.show(&pose, Some(1.0));
    lamps.shadowed_now = 0;
    lamps.shade(eye, Vec3::ZERO, still);
    assert_eq!(shadowed(&lamps), 0);
    lamps.shadowed_now = ship_lamps::SHADOWED;
    let mut frames = 0;
    let mut was = 0;
    while frames < 100 {
        lamps.shade(eye, Vec3::ZERO, still);
        let now = shadowed(&lamps);
        assert!(
            now - was <= ship_lamps::PLACED_A_FRAME,
            "a few a frame, frame {frames}"
        );
        frames += 1;
        if now == was {
            break;
        }

        was = now;
    }

    assert!(
        was > ship_lamps::PLACED_A_FRAME,
        "more than a frame's worth near the eye"
    );
    assert!(frames > 2, "placed over several frames");

    // Jumped: every one of the nearest placed at once.
    let by = |z: f64| eye + Vec3::new(0.0, 0.0, z);
    let far = 0.5 + ship_lamps::JUMP_METRES + 0.5;
    lamps.shadowed_now = 0;
    lamps.shade(by(0.5), Vec3::ZERO, still);
    lamps.shadowed_now = ship_lamps::SHADOWED;
    lamps.shade(by(far), Vec3::ZERO, still);
    lamps.shade(by(far), Vec3::ZERO, still);
    let jumped = shadowed(&lamps);
    lamps.shadowed_now = 0;
    lamps.shade(by(-10.0), Vec3::ZERO, still);
    lamps.shadowed_now = ship_lamps::SHADOWED;
    lamps.shade(by(far), Vec3::ZERO, still);
    assert_eq!(
        shadowed(&lamps),
        jumped,
        "a jump places every one of the nearest in its first frame"
    );
}

#[test]
fn her_lamps_hang_where_they_were_planned_on_a_worker() {
    let layout = common::ship("steamer");
    let worked = {
        let layout = layout.clone();
        std::thread::spawn(move || ship_lamps::plan(&layout, false))
            .join()
            .unwrap()
    };
    let inline: Planned = ship_lamps::plan(&layout, false);
    assert_eq!(worked, inline);
    let planned = ShipLamps::new(layout.clone(), worked, false);
    let replanned = ShipLamps::new(layout.clone(), ship_lamps::plan(&layout, true), false);
    assert!(planned.count() > 10, "her lamps");
    for other in [&planned, &replanned] {
        assert_eq!(other.count(), planned.count());
        for (a, b) in other.lamps().iter().zip(planned.lamps()) {
            assert_eq!((a.place, a.range, a.room), (b.place, b.range, b.room));
        }
    }
}

#[test]
fn a_lamp_is_ahead_of_the_eye_or_behind_it() {
    let eye = Vec3::new(10.0, 2.0, 5.0);
    let way = Vec3::new(1.0, 0.0, 0.0);
    assert!((ship_lamps::ahead(Vec3::new(25.0, 2.0, 0.0), eye, way) - 15.0).abs() < 1e-9);
    assert!((ship_lamps::ahead(Vec3::new(2.0, 2.0, 9.0), eye, way) + 8.0).abs() < 1e-9);
}

#[test]
fn a_lamp_out_of_reach_of_the_eye_is_off() {
    let layout = common::ship("steamer");
    let mut lamps = lamps_of(&layout);
    let pose = afloat(&layout, Power::Main, 0.0);
    lamps.show(&pose, Some(1.0));
    assert!(
        (0..lamps.count()).any(|i| lamps.lamp_on(i)),
        "her lamps burn on her generator"
    );

    lamps.shade(Vec3::new(1e4, 0.0, 0.0), Vec3::ZERO, Quat::IDENTITY);
    assert!(
        (0..lamps.count()).all(|i| !lamps.lamp_on(i)),
        "none within reach of an eye far off"
    );

    let at = lamps.lamp(0).place;
    lamps.shade(at, Vec3::ZERO, Quat::IDENTITY);
    assert!(
        lamps.lamp_on(0),
        "the lamp the eye stands under is on again"
    );
    for index in 0..lamps.count() {
        if lamps.lamp_on(index) {
            assert!((lamps.lamp(index).place - at).length() < ship_lamps::REACH as f64 + 3.0);
        }
    }

    lamps.show(&pose, Some(1.0 + 1.0 / 30.0));
    assert!(lamps.lamp_on(0));
}

#[test]
fn an_electroliers_bulbs_are_shared_between_its_globes_and_its_shades() {
    assert_eq!(ship_lamps::upward(1), 1, "a cabin's lamp, all globe");
    for bulbs in 2..=lamp_places::MOST_BULBS {
        let up = ship_lamps::upward(bulbs);
        assert!(up >= 1);
        assert!(up <= (bulbs + 1) / 2, "{bulbs} bulbs: most shaded down");
        assert!(up >= bulbs / 4, "{bulbs} bulbs: its deckhead not left dark");
    }
}

/// ADR 0073.
#[test]
fn her_lamps_fade_in_and_out_as_the_eye_walks_by() {
    let (_, mut lamps, pose, start) = titanic_lit();
    lamps.show(&pose, Some(1.0));
    let step = 0.1;
    // More looking ahead, where lamps passing behind the eye count further and further.
    for (facing, most) in [(Vec3::ZERO, 0.06), (Vec3::new(1.0, 0.0, 0.0), 0.15)] {
        let mut was: Option<Vec<f32>> = None;
        let (mut faded, mut worst) = (0, 0f32);
        for k in 0..300 {
            let eye = start + Vec3::new(k as f64 * step, 0.0, 0.0);
            lamps.shade(eye, facing, Quat::IDENTITY);
            let now: Vec<f32> = (0..lamps.count())
                .map(|i| {
                    if lamps.lamp_on(i) {
                        lamps.share(i)
                    } else {
                        0.0
                    }
                })
                .collect();
            if let Some(was) = &was {
                for (a, b) in was.iter().zip(&now) {
                    worst = worst.max((a - b).abs());
                }
            }
            faded += now.iter().filter(|&&s| s > 0.0 && s < 1.0).count();
            assert!(
                now.iter().filter(|&&s| s > 0.0).count() <= ship_lamps::MOST_LAMPS,
                "no more than MOST_LAMPS lit"
            );
            was = Some(now);
        }
        assert!(
            worst <= most,
            "facing {facing:?}: a lamp's share jumped {worst} in one step (at most {most})"
        );
        assert!(faded > 0, "some lamps seen part faded");
    }
}

#[test]
fn a_lamp_counts_further_the_further_behind_the_eye_it_lies() {
    assert_eq!(ship_lamps::behind(10.0), 1.0, "ahead");
    assert_eq!(ship_lamps::behind(-3.9), 1.0, "within the leeway");
    assert_eq!(
        ship_lamps::behind(-100.0),
        ship_lamps::BEHIND,
        "well behind"
    );
    let mut was = ship_lamps::behind(0.0);
    for k in 1..2000 {
        let now = ship_lamps::behind(-(k as f64) * 0.01);
        assert!(now >= was && now - was < 0.01, "no jump at {k}");
        was = now;
    }
    assert_eq!(ship_lamps::faded(10.0, 10.0), 0.0, "none at the cut");
    assert_eq!(ship_lamps::faded(10.0 - ship_lamps::FADE, 10.0), 1.0);
}

/// Facing a mirror on the restaurant's side, its far wall stood dark in the glass.
#[test]
fn with_a_mirror_hung_the_lamps_behind_the_eye_are_lit() {
    let (layout, mut lamps, pose, _) = titanic_lit();
    lamps.show(&pose, Some(1.0));
    let hall: Vec<usize> = (0..lamps.count())
        .filter(|&i| layout.rooms[lamps.lamp(i).room].name == "à la carte restaurant")
        .collect();
    let mut rooms: Vec<usize> = hall.iter().map(|&i| lamps.lamp(i).room).collect();
    rooms.dedup();
    let z = |i: &usize| lamps.lamp(*i).place.z;
    let (near, far) = (
        *hall
            .iter()
            .min_by(|a, b| z(a).total_cmp(&z(b)))
            .expect("lit"),
        *hall
            .iter()
            .max_by(|a, b| z(a).total_cmp(&z(b)))
            .expect("lit"),
    );
    let across = z(&far) - z(&near);
    assert!(across > 15.0, "a wide hall: {across} m");
    let eye = lamps.lamp(near).place - Vec3::new(0.0, 0.8, 0.0);
    let to_wall = Vec3::new(0.0, 0.0, -1.0);
    let lit = |lamps: &ShipLamps| hall.iter().filter(|&&i| lamps.share(i) >= 1.0).count();

    lamps.shade(eye, to_wall, Quat::IDENTITY);
    let facing_the_wall = lit(&lamps);
    assert!(lamps.share(far) < 1.0, "behind the eye it counts further");

    lamps.mirrored(&rooms);
    lamps.see(Vec::new(), 0.1);
    lamps.shade(eye, to_wall, Quat::IDENTITY);
    let easing = lamps.share(far);
    lamps.see(Vec::new(), f32::INFINITY);
    lamps.shade(eye, to_wall, Quat::IDENTITY);
    assert_eq!(lit(&lamps), hall.len(), "{facing_the_wall} before");
    assert!(lit(&lamps) > facing_the_wall);
    assert!(easing <= lamps.share(far), "eased in, not at once");

    // The lamps of other rooms behind the eye count as they did; with the mirror gone, all do.
    lamps.mirrored(&[]);
    lamps.see(Vec::new(), f32::INFINITY);
    lamps.shade(eye, to_wall, Quat::IDENTITY);
    assert_eq!(lit(&lamps), facing_the_wall);
}

/// The owner's E deck by night: a hall 10 m down the passage stood black, its globes glowing.
#[test]
fn a_hall_down_the_passage_is_lit_before_the_cabins_round_the_eye() {
    let (layout, mut lamps, pose, _) = titanic_lit();
    lamps.show(&pose, Some(1.0));
    let eye = Vec3::new(67.27, -4.34, -3.94);
    let on_her_deck = |lamps: &ShipLamps| {
        (0..lamps.count())
            .filter(|&i| lamps.share(i) > 0.0)
            .filter(|&i| (lamps.lamp(i).room_box.floor - (eye.y - 1.6)).abs() < 1.0)
            .count()
    };
    let hall = (0..lamps.count())
        .find(|&i| lamps.lamp(i).place.distance_to(Vec3::new(76.8, -3.8, -5.3)) < 0.3)
        .expect("the lamp in the hall forward");
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    let straight = on_her_deck(&lamps);
    assert_eq!(
        lamps.share(hall),
        0.0,
        "by the straight line it is past the cut"
    );

    let day = drawing::room_daylight::RoomDaylight::new(&layout, Vec::new());
    let seen = day.seen(
        &pose,
        glam::Vec3::new(eye.x as f32, eye.y as f32, eye.z as f32),
    );
    assert_eq!(seen.len(), layout.rooms.len());
    lamps.see(seen, f32::INFINITY);
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    assert!(lamps.share(hall) > 0.5, "lit {}", lamps.share(hall));
    let by_the_way = on_her_deck(&lamps);
    assert!(
        by_the_way > straight + 20,
        "{by_the_way} on her deck, {straight} before"
    );
    let lit = (0..lamps.count()).filter(|&i| lamps.share(i) > 0.0).count();
    assert!(lit <= ship_lamps::MOST_LAMPS);

    // With nothing said of what is seen, every room counts as seen.
    lamps.see(Vec::new(), f32::INFINITY);
    lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
    assert_eq!(on_her_deck(&lamps), straight);
}

/// On her stairs down to F deck one step of the owner's left 281 rooms unseen at once (ADR 0412).
#[test]
fn a_step_on_a_stair_leaves_the_rooms_seen_as_they_were() {
    let (layout, _, pose, _) = titanic_lit();
    let day = drawing::room_daylight::RoomDaylight::new(&layout, Vec::new());
    let seen = |x: f32, y: f32| day.seen(&pose, glam::Vec3::new(x, y, -6.412));
    let (above, below) = (seen(73.824, -6.013), seen(73.66, -6.143));
    assert!(above.iter().filter(|&&share| share > 0.0).count() > 50);
    for (room, (a, b)) in above.iter().zip(&below).enumerate() {
        assert!(
            (a - b).abs() < 0.1,
            "{}: {a} to {b}",
            layout.rooms[room].name
        );
    }
}

#[test]
fn a_lamp_fades_and_never_blinks_as_the_rooms_seen_change() {
    let (layout, mut lamps, pose, _) = titanic_lit();
    lamps.show(&pose, Some(1.0));
    let eye = Vec3::new(73.66, -6.143, -6.412);
    let on = |floor: f64| {
        let rooms = layout.rooms.iter();
        let seen = rooms.map(|room| f32::from((room.floor_height - floor).abs() < 0.1));
        seen.collect::<Vec<f32>>()
    };
    let (above, below) = (on(-5.9375), on(-8.5625));
    let mut shares = |seen: &[f32], seconds: f32| -> Vec<f32> {
        lamps.see(seen.to_vec(), seconds);
        lamps.shade(eye, Vec3::ZERO, Quat::IDENTITY);
        (0..lamps.count()).map(|i| lamps.share(i)).collect()
    };
    let most = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max)
    };
    let from = shares(&above, f32::INFINITY);
    let to = shares(&below, f32::INFINITY);
    assert!(
        most(&from, &to) > 0.9,
        "at once, a lamp goes on or off whole"
    );

    let mut before = shares(&above, f32::INFINITY);
    let frames = ((ship_lamps::SEEN_RISE + ship_lamps::SEEN_FALL) * 60.0) as usize;
    let mut worst = 0.0;
    for _ in 0..frames {
        let now = shares(&below, 1.0 / 60.0);
        worst = f32::max(worst, most(&before, &now));
        before = now;
    }
    assert!(worst < 0.1, "the most a lamp moved in a frame: {worst}");
    assert_eq!(before, to, "and it ends where it would have at once");
}
