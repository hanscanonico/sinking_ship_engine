use crate::common;

use drawing::sill_fittings::{sills, HIGHEST, LOWEST};

#[test]
fn the_titanics_bulkhead_g_shows_as_a_sill_across_her_working_alleyway() {
    let found = sills(&common::ship("titanic"));
    let alleyway = found
        .iter()
        .find(|sill| {
            sill.axis == 0
                && (sill.at - 19.18).abs() < 0.01
                && sill.from < -4.4
                && sill.from + sill.long > -4.4
        })
        .expect("a sill where the alleyway crosses bulkhead G");
    assert!((alleyway.top - alleyway.floor - 0.146).abs() < 0.005);
}

#[test]
fn a_sill_is_a_step_and_never_a_wall() {
    for name in common::FLEET {
        for sill in sills(&common::ship(name)) {
            let high = sill.top - sill.floor;
            println!(
                "{name}: axis {} at {:.2}, {:.2} +{:.2}, {high:.3} high",
                sill.axis, sill.at, sill.from, sill.long
            );
            assert!(
                (LOWEST..=HIGHEST).contains(&high),
                "{name}'s sill {high} m high"
            );
        }
    }
}
