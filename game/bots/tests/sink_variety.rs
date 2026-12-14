//! ADR 0146's census: no one way of going down takes over her sinkings.

use bots::sink_variety::{census, top_share, Way};
use shoal_jobs::JobPool;

#[test]
fn no_one_way_takes_over_her_sinkings() {
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get());
    let seeds: Vec<i64> = (1..=200).collect();
    let found = census("titanic", None, &seeds, &JobPool::new(threads));
    let top = top_share(&found);
    assert!(top <= 0.4, "one way takes {:.0}% of 200 seeds", top * 100.0);
    assert!(
        found.iter().all(|sinking| sinking.way != Way::Afloat),
        "she always sinks"
    );
}
