//! The lights on her open decks: Unity's DeckLightsTests.

use crate::common;

use drawing::axes;
use drawing::deck_light_places::{self, Kind, Light};
use drawing::deck_lights::{self, DeckLights};
use drawing::fittings::{EveryPart, Fittings, Placement};
use drawing::house_dressing;
use drawing::hull_shape::HullShape;
use drawing::lamp_places;
use drawing::paint::Finish;
use sim::brawl_rules::BrawlRules;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_sim::MatchSim;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::sync::Arc;

fn railing_height() -> f64 {
    BrawlRules::load_default(&common::data_root())
        .expect("brawl rules")
        .railing_height
}

fn lights_of(ship: &str) -> (sim::ship_layout::ShipLayout, Vec<Light>) {
    let layout = common::load_ship(ship);
    let lights = deck_light_places::all(&layout, railing_height());
    (layout, lights)
}

fn of(lights: &[Light], kind: Kind) -> Vec<Light> {
    lights.iter().filter(|l| l.kind == kind).copied().collect()
}

fn sim_of(ship: &str) -> MatchSim {
    let rules = Arc::new(
        MatchRules::load(&common::data_root(), MatchRules::DEFAULT_PATH).expect("match rules"),
    );
    let mut choices = MatchChoices::new();
    choices.ship = ship.to_owned();
    let config = choices
        .with_seed("1701")
        .config(&rules, None)
        .expect("a config");
    MatchSim::create(&config)
}

#[test]
fn the_doors_off_her_covered_promenade_have_lamps() {
    let (layout, lights) = lights_of("titanic");
    let doors = of(&lights, Kind::Door);
    let covered = doors
        .iter()
        .filter(|lamp| {
            let sill = lamp.behind.y - deck_light_places::BEHIND_UP;
            !deck_light_places::open_to_the_sky(
                &layout,
                lamp.mount + (lamp.out * deck_light_places::SKY_OUT),
                sill,
            )
        })
        .count();
    assert!(
        covered > 0,
        "a lamp over a door off a covered deck, of {}",
        doors.len()
    );
}

#[test]
fn a_door_lamp_hangs_over_every_door_out_onto_an_open_deck() {
    for ship in ["steamer", "trawler", "freighter", "titanic"] {
        let (layout, lights) = lights_of(ship);
        let cells = CellMap::new(layout.structure.clone().unwrap());
        let doors = of(&lights, Kind::Door);
        assert!(!doors.is_empty(), "{ship} has doors out onto her decks");
        let shell = HullShape::of(&layout);
        for lamp in &doors {
            let reach = shell.breadth(
                lamp.glass.x,
                lamp.glass.y,
                if lamp.glass.z >= 0.0 { 1 } else { -1 },
            );
            assert!(
                reach.is_nan() || lamp.glass.z.abs() <= reach,
                "{ship}'s door lamp at {} glows out of her plating",
                lamp.mount
            );
            let sill = lamp.behind.y - deck_light_places::BEHIND_UP;
            assert!(deck_light_places::deck_before(
                &layout,
                lamp.mount.with_y(sill) + (lamp.out * deck_light_places::BEHIND)
            ));
            assert_ne!(
                cells.cell_at(lamp.behind),
                CellMap::NONE,
                "wired from her cells"
            );
            let before = lamp.mount + (lamp.out * deck_light_places::BEHIND);
            assert_eq!(
                cells.cell_at(before.with_y(lamp.behind.y)),
                CellMap::NONE,
                "the open air before it"
            );
            assert_eq!(lamp.out.y, 0.0, "out of its wall, level");
            assert!(((lamp.glass - lamp.mount).length() - lamp_places::LAMP_OUT).abs() < 1e-9);
            assert!(
                lamp.mount.y - deck_light_places::LAMP_RADIUS - sill
                    > drawing::door_fittings::LOWEST,
                "over the door's head, out of a body's way"
            );
            assert!(
                deck_light_places::open_to_the_sky(
                    &layout,
                    lamp.mount + (lamp.out * deck_light_places::SKY_OUT),
                    sill
                ) || deck_light_places::covered(
                    &layout,
                    &cells,
                    before.with_y(lamp.behind.y),
                    lamp.out,
                    sill
                ),
                "no deck over the deck before it, or one open to the sky or the sea"
            );
        }
    }
}

/// The game draws the glass alone, once a bare ball on the wall.
#[test]
fn each_door_lamps_glass_is_in_a_cage() {
    for ship in ["steamer", "trawler", "freighter", "titanic"] {
        let (_, lights) = lights_of(ship);
        let layout = common::ship(ship);
        let indoors = drawing::ship_drawing::indoors(&layout);
        let mut fittings = Fittings::new(&EveryPart, &layout, indoors);
        house_dressing::dress(&mut fittings);
        let cages: Vec<&Placement> = (fittings.placements.iter())
            .filter(|p| p.part == house_dressing::LAMP && p.coats.only == Some(Finish::Iron))
            .collect();
        let doors = of(&lights, Kind::Door);
        assert_eq!(cages.len(), doors.len(), "{ship}");
        for (cage, lamp) in cages.iter().zip(&doors) {
            let at = axes::to_sim(cage.place.w_axis.truncate());
            let out = axes::to_sim(cage.place.z_axis.truncate());
            assert!((at - lamp.mount).length() < 1e-4, "{ship}: {at:?}");
            assert!((out - lamp.out).length() < 1e-4, "{ship}: {out:?}");
        }
    }
}

#[test]
fn a_helm_carries_its_sidelights() {
    for ship in ["steamer", "titanic"] {
        let (layout, lights) = lights_of(ship);
        let cells = CellMap::new(layout.structure.clone().unwrap());
        let port = of(&lights, Kind::Port);
        let starboard = of(&lights, Kind::Starboard);
        assert!(!port.is_empty(), "{ship}: a red one to port");
        assert_eq!(
            starboard.len(),
            port.len(),
            "and a green one to starboard for each"
        );
        assert!(port.iter().all(|l| l.out.z == -1.0));
        assert!(starboard.iter().all(|l| l.out.z == 1.0));
        for light in port.iter().chain(&starboard) {
            assert_eq!(
                cells.cell_at(light.mount + (light.out * deck_light_places::BEHIND)),
                CellMap::NONE,
                "the sky behind it"
            );
            assert!(deck_light_places::clear_of_glass(
                layout.structure.as_ref().unwrap(),
                light.mount,
                light.out.z
            ));
            assert!(
                (light.glass - light.mount).dot(light.out) <= deck_light_places::LANTERN_DEPTH,
                "flat on its wall"
            );
        }
    }

    let red = deck_lights::colour_of(Kind::Port).unwrap();
    let green = deck_lights::colour_of(Kind::Starboard).unwrap();
    assert!(red.x > red.y, "port is red");
    assert!(green.y > green.x, "starboard green");
}

#[test]
fn her_stern_light_is_on_her_taffrail() {
    for ship in ["steamer", "trawler", "titanic"] {
        let (layout, lights) = lights_of(ship);
        let stern = of(&lights, Kind::Stern);
        assert_eq!(stern.len(), 1, "{ship}: one stern light");
        let end = layout
            .platforms
            .iter()
            .map(|p| p.area.position.x)
            .fold(f64::INFINITY, f64::min);
        assert!((stern[0].mount.x - end).abs() < 1e-9, "at her aft end");
        assert_eq!(stern[0].mount.z, 0.0, "on her middle line");
        assert_eq!(stern[0].out.x, -1.0, "facing aft");
        assert!(stern[0].glass.x < end, "its glass on its after face");
    }
}

#[test]
fn a_light_burns_as_its_cell_is_lit_till_its_water_reaches_it() {
    let sim = sim_of("steamer");
    let schedule = &sim.schedule;
    let lights = deck_light_places::all(&sim.config.ship, sim.config.rules.railing_height);
    let first = schedule.pose_at(1);
    for light in &lights {
        assert_eq!(
            deck_lights::power_of(light, &first) as i32,
            first.lit_at(light.behind),
            "as its cell is lit, afloat"
        );
    }

    let mut drowned = false;
    let mut tick = schedule.hit_tick();
    while tick <= schedule.end_tick() {
        let pose = schedule.pose_at(tick);
        for light in &lights {
            let cell = pose.cell_at(light.behind);
            if cell != CellMap::NONE && pose.levels[cell as usize] >= pose.world_height(light.glass)
            {
                drowned = true;
                assert_eq!(
                    deck_lights::power_of(light, &pose),
                    Power::Dark,
                    "out once its water reaches it"
                );
            }
        }

        tick += Ticks::RATE;
    }

    assert!(drowned, "her water reaches her deck lights as she goes");
}

#[test]
fn a_light_under_the_sea_is_out() {
    let sim = sim_of("barque");
    let schedule = &sim.schedule;
    let lights = deck_light_places::all(&sim.config.ship, sim.config.rules.railing_height);
    let mut under = 0;
    let mut tick = schedule.hit_tick();
    while tick <= schedule.end_tick() {
        let pose = schedule.pose_at(tick);
        for light in &lights {
            if pose.world_height(light.glass) < 0.0 {
                under += 1;
                assert_eq!(
                    deck_lights::power_of(light, &pose),
                    Power::Dark,
                    "under the sea at tick {tick}"
                );
            }
        }

        tick += Ticks::RATE;
    }

    assert!(under > 0, "her deck lights go under as she sinks");
}

#[test]
fn each_place_hangs_a_lit_light_and_its_glass() {
    let sim = sim_of("steamer");
    let placed = deck_light_places::all(&sim.config.ship, sim.config.rules.railing_height);
    let mut lights = DeckLights::new(placed);
    lights.show(&sim.schedule.pose_at(1), None);
    let deg = |a: Vec3, b: Vec3| a.angle_to(b).to_degrees();
    let ahead = Vec3::new(1.0, 0.0, 0.0);
    for (index, placed) in lights.placed().iter().enumerate() {
        assert!(lights.on(index), "{:?} lit afloat", placed.kind);
        let Some(arc) = deck_lights::arc(placed.kind) else {
            assert!(
                deck_lights::lantern(placed).is_empty(),
                "a door's lamp is its fitting"
            );
            continue;
        };

        // A lantern shows only across its arc; its glass is the last of its boxes.
        let boxes = deck_lights::lantern(placed);
        assert_eq!(boxes.last().unwrap().name, "Glass");
        let beam = deck_lights::facing(placed);
        let half = arc as f64 * 0.5;
        if placed.kind == Kind::Stern {
            assert!(
                deg(beam, -ahead) < 1.0,
                "the stern light shows right astern"
            );
            continue;
        }

        let side = Vec3::new(
            0.0,
            0.0,
            if placed.kind == Kind::Starboard {
                1.0
            } else {
                -1.0
            },
        );
        let abaft = (side * 22.5f64.to_radians().cos()) - (ahead * 22.5f64.to_radians().sin());
        assert!(deg(beam, ahead) <= half + 0.01, "seen from right ahead");
        assert!(
            deg(beam, abaft) <= half + 0.01,
            "seen from two points abaft its beam"
        );
        assert!(deg(beam, -ahead) > half + 10.0, "hidden from astern");
        assert!(
            deg(beam, -side) > half + 10.0,
            "lights nothing across her, inboard of it"
        );
    }
}
