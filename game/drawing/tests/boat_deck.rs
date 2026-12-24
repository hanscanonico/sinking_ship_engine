//! The Titanic's boat deck, roofs, bridge and forecastle, as her builders drew them (ADR 0434).

use crate::common;

use drawing::axes;
use drawing::boat_fittings;
use drawing::fittings::{EveryPart, Fittings, Placement};
use drawing::house_dressing;
use drawing::mooring_fittings;
use drawing::port_fittings;
use drawing::quadrant_davits as davits;
use drawing::rails;
use drawing::room_kind::RoomKind;
use drawing::room_lining::{self, RoomLining};
use drawing::screens;
use drawing::ship_drawing;
use drawing::ship_fittings;
use drawing::ship_looks;
use drawing::titanic_fittings as titanic;
use sim::brawl_rules::BrawlRules;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::{Arc, OnceLock};

struct Ship {
    layout: Arc<ShipLayout>,
    placed: Vec<Placement>,
}

impl Ship {
    fn dressed(name: &str) -> Ship {
        let layout = common::ship(name);
        let rules = BrawlRules::load_default(&common::data_root()).expect("the rules");
        let indoors = ship_drawing::indoors(&layout);
        let mut fittings = Fittings::new(&EveryPart, &layout, indoors).with_rules(&rules);
        ship_fittings::dress(&mut fittings);
        let placed = std::mem::take(&mut fittings.placements);
        drop(fittings);
        Ship { layout, placed }
    }

    fn all(&self, part: &str) -> Vec<&Placement> {
        self.placed.iter().filter(|p| p.part == part).collect()
    }

    /// The highest deck under a point.
    fn deck_under(&self, at: Vec3) -> f64 {
        let decks = self.layout.platforms.iter();
        decks
            .filter(|deck| deck.height < at.y && deck.contains(at.x, at.z))
            .map(|deck| deck.height)
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Whether a deck or a box ends right under a point.
    fn stands(&self, at: Vec3) -> bool {
        let over = Vec2::new(at.x, at.z);
        let near = |height: f64| (height - at.y).abs() < 0.03;
        let mut decks = self.layout.platforms.iter();
        let mut boxes = self.layout.blockers.iter();
        decks.any(|deck| near(deck.height) && deck.area.grow(0.01).has_point(over))
            || boxes.any(|b| {
                b.shape == BlockerShape::Box && near(b.top) && b.area.grow(0.01).has_point(over)
            })
    }

    fn held(&self, at: Vec3) -> bool {
        let on = Vec2::new(at.x, at.z);
        let mut boxes = self.layout.blockers.iter();
        boxes.any(|b| b.bottom <= at.y && b.top >= at.y && b.area.has_point(on))
    }
}

fn her() -> &'static Ship {
    static HER: OnceLock<Ship> = OnceLock::new();
    HER.get_or_init(|| Ship::dressed("titanic"))
}

fn foot(placement: &Placement) -> Vec3 {
    axes::to_sim(placement.place.w_axis.truncate())
}

/// The way a piece on a wall looks, or a standing one's front.
fn looks(placement: &Placement) -> Vec3 {
    axes::to_sim(placement.place.z_axis.truncate().normalize())
}

#[test]
fn her_boats_hang_by_quadrant_davits() {
    let her = her();
    let boats = boat_fittings::stowed(&her.layout);
    let davits_drawn = her.all(davits::DAVIT).len();
    assert_eq!((boats.len(), davits_drawn), (16, 32));
    assert_eq!(her.all(davits::BLOCK).len(), 32);
    assert!(
        her.all(boat_fittings::DAVIT).is_empty(),
        "none of round bar"
    );
    let mut feet = Vec::new();
    for (boat, _) in &boats {
        let keel = boat.edge - boat.side * boat.keel_in;
        for davit in davits::pair(boat) {
            let head = davit.at(davits::HEAD);
            assert!((head.z - keel).abs() < 1e-9, "its head is over her keel");
            let ring = davit.ring();
            assert!((ring.x - boat.middle).abs() < boat.half - 0.5);
            assert!(ring.y > boat.deck + 1.0 && ring.y < head.y - 1.0);
            let falls = davit.falls();
            assert_eq!(falls.len(), 7, "six parts and the hauling one");
            assert!(falls[..6].iter().all(|[from, to]| from.y > to.y + 0.5));
            let toe = davit.at([0.0, davits::TOE - 0.05, 0.3]);
            assert!(her.held(toe), "a body walks through the toe at {toe:?}");
            feet.push((davit.side, davit.foot.x));
        }
    }
    feet.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for next in feet.windows(2).filter(|next| next[0].0 == next[1].0) {
        assert!(next[1].1 - next[0].1 > 0.6, "two frames in one: {next:?}");
    }
}

#[test]
fn what_is_hers_alone_is_on_no_other_ship() {
    let hers = [
        davits::DAVIT,
        port_fittings::CASEMENT,
        port_fittings::ARCH,
        port_fittings::TALL,
        house_dressing::RAIL,
        titanic::BOARD,
        titanic::HOOD,
        titanic::FLOAT,
    ];
    for part in hers {
        assert!(!her().all(part).is_empty(), "{part}");
    }
    for name in common::FLEET.into_iter().filter(|name| *name != "titanic") {
        let looks = ship_looks::of(name);
        assert!(!looks.quadrant_davits && !looks.white_houses, "{name}");
        let ship = Ship::dressed(name);
        for part in hers {
            assert!(ship.all(part).is_empty(), "{part} on the {name}");
        }
    }
}

/// The gymnasium's six arches to starboard are where Plate III has them.
#[test]
fn her_halls_show_tall_windows_on_her_decks() {
    let her = her();
    let mut gymnasium: Vec<f64> = her
        .all(port_fittings::ARCH)
        .into_iter()
        .map(foot)
        .filter(|at| at.z > 0.0 && at.y > 9.0 && (12.0..25.4).contains(&at.x))
        .map(|at| at.x)
        .collect();
    gymnasium.sort_by(f64::total_cmp);
    assert_eq!(gymnasium, [14.5, 16.1875, 18.0, 19.875, 21.8125, 23.625]);

    let reach = port_fittings::HALL_REACH;
    let sill = port_fittings::HALL_UP - reach.under;
    assert!(sill > house_dressing::RAIL_UP + 0.05, "over the storm rail");
    let lamps = her.all(house_dressing::LAMP);
    let halls = [port_fittings::ARCH, port_fittings::TALL].map(|part| her.all(part));
    assert!(halls.iter().all(|windows| windows.len() >= 12));
    for window in halls.into_iter().flatten() {
        let (at, out) = (foot(window), looks(window));
        let up = at.y - her.deck_under(at + out * 0.3);
        assert!((up - port_fittings::HALL_UP).abs() < 1e-3, "{up} up {at:?}");
        for lamp in &lamps {
            let off = foot(lamp) - at;
            let on_its_wall = off.dot(out).abs() < 0.2 && looks(lamp).dot(out) > 0.9;
            if on_its_wall && off.y > -reach.under && off.y < reach.over {
                let aside = off.x.hypot(off.z);
                assert!(aside > reach.half + 0.05, "a lamp over the window {at:?}");
            }
        }
    }
}

/// On her raised roofs the sills once stood in the planks.
#[test]
fn no_window_of_hers_is_sunk_in_a_deck() {
    let windows = her().all(port_fittings::CASEMENT);
    assert!(windows.len() > 100, "{}", windows.len());
    for window in windows {
        let (at, tall) = (foot(window), window.place.y_axis.truncate().length());
        let sill = at.y - 0.437 * f64::from(tall);
        let deck = her().deck_under(at + looks(window) * 0.3);
        assert!(
            sill > deck + 0.05,
            "{} over the deck at {at:?}",
            sill - deck
        );
    }
}

#[test]
fn her_roofs_rails_and_ladders_stand_on_her_houses() {
    let layout = &her().layout;
    let (mut runs, mut ladders) = (0, 0);
    for rail in layout.blockers.iter().filter(|b| rails::on_a_roof(b)) {
        let middle = rail.area.get_center();
        let foot = Vec3::new(middle.x, rail.bottom, middle.y);
        assert!(her().stands(foot), "{} on nothing at {foot:?}", rail.name);
        if rail.name == rails::ROOF_RAIL {
            assert_eq!(rail.top - rail.bottom, 1.0);
            runs += 1;
        } else {
            let mut roofs = layout.blockers.iter().filter(|b| b.name.is_empty());
            let beside = rail.area.grow(0.1);
            let up = |b: &sim::ship_blocker::ShipBlocker| {
                b.top == rail.top && b.area.intersects(beside, false)
            };
            assert!(roofs.any(up), "a ladder to no roof at {foot:?}");
            ladders += 1;
        }
    }
    assert_eq!((runs, ladders), (40, 3));
}

#[test]
fn what_stands_on_her_roofs_and_her_forecastle_stands_on_them() {
    let her = her();
    for (part, count) in [
        (titanic::CRANE, 1),
        (titanic::SPARE, 1),
        (titanic::COMPASS, 1),
        (titanic::HOOD, 8),
        (titanic::FLOAT, 2),
        (titanic::BINNACLE, 1),
        (titanic::BOARD, 9),
    ] {
        let all = her.all(part);
        assert_eq!(all.len(), count, "{part}");
        for piece in all {
            let at = foot(piece);
            assert!(her.stands(at), "{part} on nothing at {at:?}");
        }
    }
    let bitts = her.all(mooring_fittings::BITTS);
    let wells = her.layout.blockers.iter();
    for well in wells.filter(|b| b.name == "spare anchor well") {
        assert!(well.top - well.bottom < 0.35, "a body steps over its edge");
        let clear = well.area.grow(0.3);
        let on = |bitt: &&&Placement| clear.has_point(Vec2::new(foot(bitt).x, foot(bitt).z));
        assert!(
            bitts.iter().find(on).is_none(),
            "bitts in the anchor's well"
        );
    }
}

#[test]
fn her_fan_hoods_look_away_from_their_funnels() {
    let her = her();
    let structure = her.layout.structure.as_ref().expect("her structure");
    let fittings = structure.fittings.iter();
    let funnels: Vec<f64> = fittings
        .filter(|fitting| fitting.kind == FittingKind::Funnel)
        .map(|funnel| funnel.x)
        .collect();
    assert_eq!(funnels.len(), 4);
    for hood in her.all(titanic::HOOD) {
        let (at, mouth) = (foot(hood).x, looks(hood).x);
        let off = funnels.iter().map(|funnel| at - funnel);
        let nearest = off.min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
        assert!(mouth.abs() > 0.99 && mouth * nearest > 0.0, "at {at}");
        assert!(nearest.abs() < 8.0, "{nearest} m from its funnel");
    }
}

/// Its roof's planks lie level with the walls' tops, which showed in them as a white line.
#[test]
fn her_wheelhouse_is_white_and_its_walls_end_under_its_roof() {
    let layout = &her().layout;
    let walls = layout.blockers.iter();
    let under = walls
        .filter(|wall| screens::roofs_over(layout, wall))
        .count();
    assert!(under >= 4, "{under}");
    let of = |name: &str| {
        let layout = common::ship(name);
        let cells = CellMap::new(layout.structure.clone().expect("a structure"));
        let linings = RoomLining::new(Arc::clone(&layout), None);
        let mut kinds = linings.kinds().iter();
        let helm = kinds.position(|kind| *kind == RoomKind::Helm);
        linings.of_room(helm.expect("a wheelhouse"), &cells)
    };
    assert_eq!(of("titanic"), room_lining::LINERS_HELM);
    assert_ne!(of("steamer"), room_lining::LINERS_HELM);
}
