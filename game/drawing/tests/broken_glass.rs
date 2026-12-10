//! The glass the sinking breaks (C4): Unity's BrokenGlassTests.

use crate::common;

use drawing::broken_glass::{self, BrokenGlass};
use drawing::fittings::{EveryPart, Fittings, Indoors};
use drawing::port_fittings;
use drawing::pour_plan::{self, PourPlan};
use drawing::shell_lining;
use sim::basis::Basis;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart, ShipOpening};
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::sync::Arc;

fn named(layout: &ShipLayout, name: &str) -> ShipOpening {
    let structure = layout.structure.as_ref().unwrap();
    structure
        .openings
        .iter()
        .find(|opening| opening.name == name)
        .cloned()
        .unwrap_or_else(|| panic!("the steamer has no {name}"))
}

#[test]
fn only_shut_glass_that_can_fail_breaks() {
    let port = ShipOpening {
        kind: OpeningKind::Porthole,
        starts: OpeningStart::Shut,
        leak_head: 4.0,
        collapse_head: 8.0,
        ..Default::default()
    };
    assert!(broken_glass::breaks(&port));
    assert!(port_fittings::breaks(&port), "the fittings ask the same");
    let mut open = port.copy();
    open.starts = OpeningStart::Open;
    assert!(
        !broken_glass::breaks(&open),
        "a port open from the first has no glass to break"
    );
    let mut strong = port.copy();
    strong.leak_head = 0.0;
    strong.collapse_head = 0.0;
    assert!(
        !broken_glass::breaks(&strong),
        "one that cannot fail never breaks"
    );
    let mut door = port.copy();
    door.kind = OpeningKind::WatertightDoor;
    assert!(!broken_glass::breaks(&door), "a door is no pane");
}

#[test]
fn a_pane_is_shown_broken_only_once_it_gives_way() {
    let mut glass = BrokenGlass::new(["port".to_string(), "window".to_string()]);
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.opened.insert("port".into(), 1);
    pose.opened.insert("panel".into(), 2);
    glass.show(&pose);
    assert!(!glass.is_broken("port"), "a pane only leaking is whole");
    assert_eq!(glass.broken(), 0);

    let mut later = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    later.opened.insert("port".into(), 2);
    later.opened.insert("panel".into(), 2);
    assert_eq!(
        glass.show(&later),
        ["port".to_string()],
        "only the port changed"
    );
    assert!(glass.is_broken("port"));
    assert!(!glass.is_broken("window"));
    assert!(!glass.is_broken("panel"), "no broken look, nothing shown");

    glass.show(&pose);
    assert!(
        !glass.is_broken("port"),
        "a pose before it gave way, a replay sought back, mends it"
    );

    glass.set_staged(true);
    assert!(
        glass.is_broken("port") && glass.is_broken("window"),
        "staged, every pane is broken"
    );
    glass.show(&pose);
    assert!(
        glass.is_broken("window"),
        "a pose shown leaves a staged pane broken"
    );
    glass.set_staged(false);
    glass.show(&later);
    assert!(glass.is_broken("port"));
    assert!(!glass.is_broken("window"));
    assert_eq!(glass.count(), 2);
}

fn indoors(layout: &ShipLayout) -> Option<Indoors<'static>> {
    let cells = CellMap::new(layout.structure.clone()?);
    Some(Arc::new(move |point: glam::Vec3| {
        cells.cell_at(drawing::axes::to_sim(point)) != CellMap::NONE
    }))
}

#[test]
fn each_of_the_steamers_breakable_panes_has_its_broken_look() {
    let layout = Arc::new(common::load_ship("steamer"));
    let kit = EveryPart;
    let mut fittings = Fittings::new(&kit, &layout, indoors(&layout));
    port_fittings::dress(&mut fittings);
    let mut breakable = 0;
    for opening in &layout.structure.as_ref().unwrap().openings {
        if !broken_glass::breaks(opening) {
            continue;
        }

        breakable += 1;
        let apart = fittings.aparts().get(&opening.name);
        assert!(
            apart.is_some_and(|apart| !apart.placements.is_empty()),
            "{} has no broken look",
            opening.name
        );
    }

    assert_eq!(breakable, 52, "the steamer's 36 ports and 16 windows");
    let glass = BrokenGlass::new(
        fittings
            .aparts()
            .keys()
            .filter(|name| !name.starts_with("lit panes of cell"))
            .cloned(),
    );
    assert_eq!(
        glass.count(),
        breakable,
        "every broken look is an opening's, the lit panes apart"
    );
}

#[test]
fn an_engine_room_ports_jet_hangs_off_the_rooms_lining() {
    let layout = common::load_ship("steamer");
    let port = named(&layout, "port_engine_room_s2");
    assert!(
        (shell_lining::depth(&layout, &port, -1.0) - 1.3).abs() < 1e-6,
        "lined at 3.7 m out"
    );
    let cabin = named(&layout, "port_aft_cabins_s3");
    assert!(
        shell_lining::depth(&layout, &cabin, -1.0) < pour_plan::OFF_SHELL,
        "a cabin is lined against her plating"
    );

    let structure = layout.structure.clone().unwrap();
    let passages = vec![port];
    let bare = PourPlan::new(Arc::clone(&structure), &passages, &[], None);
    let mut lined = PourPlan::new(Arc::clone(&structure), &passages, &[], Some(&layout));
    assert_eq!(bare.off_shell_of(0), pour_plan::OFF_SHELL);
    assert!((lined.off_shell_of(0) - (1.3 + pour_plan::OFF_WALL)).abs() < 1e-6);

    // Under the sea with the room's water low: the jet stands inside the room, clear of its lining.
    let pose = Arc::new(ShipPose::new(
        0.0,
        0.0,
        0.0,
        Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, 1.0, 0.0)),
    ));
    let room = structure.cell_named("engine_room") as usize;
    let mut levels: Vec<f64> = structure
        .cells
        .iter()
        .map(|cell| cell.low.y + 1.0)
        .collect();
    levels[room] = -2.0;
    let mut bursts = Vec::new();
    lined.find(&pose, &pose, &levels, Vec3::UP, 1.0, &mut bursts);
    let sheet = lined
        .plan(0, &levels, &pose, Vec3::UP, 1.0, &mut bursts)
        .expect("the sea pours in");
    assert!(sheet.middle.z < 3.7, "hung inside the lining's face");
    assert!(sheet.middle.z > 3.4);
}
