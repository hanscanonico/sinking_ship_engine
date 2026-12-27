//! A body drawn in runs on workers gives one builder's faces, in the same order, to the bit.

use crate::common;
use drawing::her_measures;
use drawing::sorting::{self, BodyFrame};

use drawing::body_run::{self, BodyRun};
use drawing::bodywork::{self, Bodywork};
use drawing::drawn_apart::DrawnApart;
use drawing::mesh_builder::MeshBuilder;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use glam::Vec3;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use std::collections::HashSet;
use std::sync::Arc;

fn one_builder(layout: &Arc<ShipLayout>, scope: BodyScope) -> (MeshBuilder, MeshBuilder) {
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(layout, &mut open, scope, None, None, None, None);
    let indoor = open
        .indoor
        .take()
        .map_or_else(|| MeshBuilder::new(PAINTS), |b| *b);
    (open, indoor)
}

fn digests(open: &MeshBuilder, indoor: &MeshBuilder) -> (String, String) {
    (open.digest(), indoor.digest())
}

#[test]
fn its_runs_on_workers_draw_what_one_builder_draws() {
    let layout = common::ship("titanic");
    for (stairs, boats, vents) in [(true, false, false), (false, true, true)] {
        let runs = body_run::of(&layout, 40, 300);
        assert!(runs.len() > 6, "her body shared out in runs");
        let scope = BodyScope {
            stairs,
            boats,
            vents,
            ..BodyScope::NO_KIT
        };
        let shared = Bodywork::of(&layout, scope, Some(runs), &bodywork::threads).builder();
        let (open, indoor) = one_builder(&layout, scope);
        assert!(!(open.is_empty() || indoor.is_empty()), "a body drawn");
        assert_eq!(
            digests(&shared, shared.indoor.as_ref().unwrap()),
            digests(&open, &indoor)
        );
    }
}

/// Unity had them of its fittings' families; every fifth box of hers stands for them.
fn furnished(layout: &ShipLayout) -> HashSet<usize> {
    layout
        .blockers
        .iter()
        .enumerate()
        .filter(|(index, blocker)| blocker.shape == BlockerShape::Box && index % 5 == 0)
        .map(|(index, _)| index)
        .collect()
}

/// Stands for Unity's `DrawnApart.Of`: a deck in nine and a blocker in thirteen.
fn apart(layout: &ShipLayout) -> DrawnApart {
    DrawnApart {
        platforms: (0..layout.platforms.len()).filter(|i| i % 9 == 4).collect(),
        blockers: (0..layout.blockers.len()).filter(|i| i % 13 == 6).collect(),
        ..Default::default()
    }
}

#[test]
fn every_ships_runs_draw_what_one_builder_draws() {
    for name in ["barque", "ferry", "freighter", "steamer", "trawler", "tug"] {
        let layout = common::ship(name);
        let furnished = furnished(&layout);
        let apart = apart(&layout);
        let runs = body_run::of(&layout, 24, 0);
        assert!(runs.len() > 6, "{name}'s body shared out in runs");
        let scope = BodyScope {
            apart: Some(&apart),
            stairs: false,
            boats: true,
            vents: true,
            furnished: Some(&furnished),
        };
        let shared = Bodywork::of(&layout, scope, Some(runs), &bodywork::threads).builder();
        let (open, indoor) = one_builder(&layout, scope);
        assert!(
            !(open.is_empty() && indoor.is_empty()),
            "{name}'s body drawn"
        );
        assert_eq!(
            digests(&shared, shared.indoor.as_ref().unwrap()),
            digests(&open, &indoor),
            "{name}"
        );
    }
}

/// All in Body's order.
#[test]
fn her_runs_hold_everything_once_in_order() {
    let layout = common::ship("titanic");
    let runs = body_run::of(&layout, body_run::SHARES, body_run::ALONE);
    assert!(runs.len() > body_run::SHARES / 2, "the Titanic shared out");
    let (mut decks, mut beams, mut cornices, mut stairs) = (0, 0, 0, 0);
    let (mut blockers, mut ladders, mut lofts, mut sterns) = (0, 0, 0, 0);
    let mut stage = 0;
    let mut next = |to: i32| {
        assert!(stage <= to, "in Body's order");
        stage = to;
    };

    for run in &runs {
        assert!(run.weight >= 0.0, "a weight");
        let (from, to) = (
            run.platforms_from,
            run.platforms_to.min(layout.platforms.len()),
        );
        if to > from {
            assert_eq!(from, decks, "her decks in order");
            next(0);
            decks = to;
        }
        let (from, to) = (run.beams_from, run.beams_to.min(layout.rooms.len()));
        if to > from {
            assert_eq!(from, beams, "her rooms' beams in order");
            next(1);
            beams = to;
        }
        let (from, to) = (run.cornices_from, run.cornices_to.min(layout.rooms.len()));
        if to > from {
            assert_eq!(from, cornices, "her rooms' cornices in order");
            next(2);
            cornices = to;
        }
        if run.stairs {
            next(3);
            stairs += 1;
        }
        let (from, to) = (
            run.blockers_from,
            run.blockers_to.min(layout.blockers.len()),
        );
        if to > from {
            assert_eq!(from, blockers, "her blockers in order");
            next(4);
            blockers = to;
        }
        if run.ladders {
            next(5);
            ladders += 1;
        }
        if run.lofts_to > run.lofts_from {
            assert_eq!(run.lofts_from, lofts, "her lofts in order");
            next(6);
            lofts = run.lofts_to;
        }
        if run.stern {
            next(7);
            sterns += 1;
        }
    }

    assert_eq!(decks, layout.platforms.len(), "every deck");
    assert_eq!(beams, layout.rooms.len(), "every room's beams");
    assert_eq!(cornices, layout.rooms.len(), "every room's cornices");
    assert_eq!(stairs, 1, "her stairs once");
    assert_eq!(blockers, layout.blockers.len(), "every blocker");
    assert_eq!(ladders, 1, "her ladders once");
    assert_eq!(lofts, body_run::LOFT_SHARES, "all her lofts");
    assert_eq!(sterns, 1, "her stern once");
}

/// Whether or not it drew her ladders, hull and stern after her rooms.
#[test]
fn a_run_leaves_its_builder_as_it_was_given() {
    let layout = common::ship("titanic");
    let frame = sorting::BodyFrame::of(&layout).expect("her frame");
    for run in body_run::of(&layout, 40, 300) {
        let mut open = MeshBuilder::new(PAINTS);
        ship_drawing::body(
            &layout,
            &mut open,
            BodyScope::NO_KIT,
            None,
            Some(&run),
            Some(&frame),
            None,
        );
        assert!(
            open.indoors.is_none()
                && open.coat.is_none()
                && open.dado.is_none()
                && open.dado_rail.is_none()
                && open.fit.is_none()
                && open.seams.is_none()
                && !open.outdoors,
            "{run:?}"
        );
    }
}

#[test]
fn a_small_ship_is_drawn_whole() {
    let runs = body_run::of(
        &common::load_ship("steamer"),
        body_run::SHARES,
        body_run::ALONE,
    );
    assert_eq!(runs, vec![BodyRun::whole()]);
}

#[test]
fn her_frames_seams_are_those_one_sorting_finds() {
    for name in ["titanic", "steamer"] {
        let layout = common::ship(name);
        let shared = BodyFrame::of(&layout).unwrap().seams;
        let indoors = sorting::indoors(&layout);
        let one = sorting::seams(
            &layout,
            indoors.as_deref().map(|f| f as &dyn Fn(Vec3) -> bool),
        );
        assert_eq!(
            shared.is_none(),
            one.is_none(),
            "{name}'s seams found or not"
        );
        let (Some(one), Some(shared)) = (one, shared) else {
            continue;
        };

        let mut boxes: Vec<(Vec3, Vec3)> = Vec::new();
        for platform in &layout.platforms {
            boxes.push((
                drawing::axes::point_of(
                    platform.area.position.x,
                    platform.height - her_measures::DECK_THICKNESS as f64,
                    platform.area.position.y,
                ),
                drawing::axes::point_of(
                    platform.area.end().x,
                    platform.height,
                    platform.area.end().y,
                ),
            ));
        }
        for blocker in layout
            .blockers
            .iter()
            .filter(|b| b.shape == BlockerShape::Box)
        {
            boxes.push((
                drawing::axes::point_of(
                    blocker.area.position.x,
                    blocker.bottom,
                    blocker.area.position.y,
                ),
                drawing::axes::point_of(blocker.area.end().x, blocker.top, blocker.area.end().y),
            ));
        }

        let mut cut = 0;
        for (a, b) in boxes {
            let low = a.min(b);
            let size = a.max(b) - low;
            let edges = [
                Vec3::new(size.x, 0.0, 0.0),
                Vec3::new(0.0, size.y, 0.0),
                Vec3::new(0.0, 0.0, size.z),
            ];
            for axis in 0..3 {
                let across = edges[(axis + 1) % 3];
                let up = edges[(axis + 2) % 3];
                for corner in [low, low + edges[axis]] {
                    let (mut columns, mut rows) = (vec![0.0, 1.0], vec![0.0, 1.0]);
                    one(corner, across, up, &mut columns, &mut rows);
                    let (mut shared_columns, mut shared_rows) = (vec![0.0, 1.0], vec![0.0, 1.0]);
                    shared(corner, across, up, &mut shared_columns, &mut shared_rows);
                    assert_eq!(
                        shared_columns, columns,
                        "{name}: a face from {corner} cut across"
                    );
                    assert_eq!(shared_rows, rows, "{name}: a face from {corner} cut up");
                    cut += columns.len() + rows.len() - 4;
                }
            }
        }
        assert!(cut > 0, "{name}'s faces cut at her seams");
    }
}
