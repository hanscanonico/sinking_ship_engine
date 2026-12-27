//! Her whole body drawn (ShipDrawing::body, Bodywork): what the client uploads.

use crate::common;

use std::time::Instant;

/// Prints how long it took: run it with `--release --nocapture`.
#[test]
fn the_titanics_whole_body_is_drawn_inside_and_out() {
    let layout = common::ship("titanic");
    let started = Instant::now();
    let body = common::body(&layout);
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
