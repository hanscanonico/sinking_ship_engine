//! Her whole body drawn (ShipDrawing::body, Bodywork): what the client uploads.

mod common;

use drawing::bodywork::{self, Bodywork};
use drawing::ship_drawing;
use std::time::Instant;

/// The Titanic's whole body, shared out in runs on the machine's threads, finishes with faces
/// both out of doors and in: printed with how long it took (run it with `--release
/// --nocapture`).
#[test]
fn the_titanics_whole_body_is_drawn_inside_and_out() {
    let layout = common::ship("titanic");
    let started = Instant::now();
    let body = ship_drawing::body_builder(&layout, &bodywork::threads);
    let took = started.elapsed();
    let (open_points, open_triangles) = body.counts();
    let indoor = body.indoor.as_ref().expect("an indoor builder");
    let (indoor_points, indoor_triangles) = indoor.counts();
    println!(
        "titanic body: open {open_points} corners {open_triangles} triangles, indoor \
         {indoor_points} corners {indoor_triangles} triangles, in {:.0} ms",
        took.as_secs_f64() * 1000.0
    );
    assert!(open_triangles > 0, "nothing out of doors");
    assert!(indoor_triangles > 0, "nothing indoors");
}

/// A body drawn in runs is the body drawn whole, face for face, in the same order (Bodywork,
/// #312): the steamer shared out as a large ship is.
#[test]
fn a_body_drawn_in_runs_is_the_body_drawn_whole() {
    let layout = common::ship("steamer");
    let whole = Bodywork::of(
        &layout,
        None,
        true,
        false,
        false,
        None,
        None,
        &bodywork::serial,
    )
    .builder();
    let runs = drawing::body_run::of(&layout, 64, 0);
    assert!(runs.len() > 4, "the steamer shared in {} runs", runs.len());
    let shared = Bodywork::of(
        &layout,
        None,
        true,
        false,
        false,
        None,
        Some(runs),
        &bodywork::threads,
    )
    .builder();
    assert_eq!(whole.digest(), shared.digest());
    assert_eq!(
        whole.indoor.as_ref().unwrap().digest(),
        shared.indoor.as_ref().unwrap().digest()
    );
}
