//! ADR 0146's census, as ADR 0166 reads it: no one way of going down takes over her sinkings.

use bots::sink_variety::{census, top_share, Way};
use shoal_jobs::JobPool;

#[test]
fn no_one_way_takes_over_her_sinkings() {
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get());
    let pool = JobPool::new(threads);
    let seeds: Vec<i64> = (1..=200).collect();
    // The ferry turns over nearly half the time, and is left so (ADR 0166).
    for (ship, most) in [
        ("titanic", 0.4),
        ("tug", 0.4),
        ("freighter", 0.4),
        ("barque", 0.4),
        ("trawler", 0.4),
        ("steamer", 0.4),
        ("ferry", 0.5),
    ] {
        let found = census(ship, None, &seeds, &pool);
        let top = top_share(&found);
        assert!(
            top <= most,
            "{ship}: one way takes {:.0}% of 200 seeds",
            top * 100.0
        );
        assert!(
            found.iter().all(|sinking| sinking.way != Way::Afloat),
            "{ship} always sinks"
        );
    }
}
