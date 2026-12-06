//! Crowd mode (ADR 0006): the Titanic played by 128 seats, each started on a deck of hers,
//! clear of every other, the same crowd every time.

use sim::crowd;

#[test]
fn a_crowd_of_128_starts_on_her_decks_apart() {
    let config = bots::config("titanic", 1701, 128);
    assert_eq!(config.seats, 128);
    let spawns = &config.ship.spawns;
    assert!(spawns.len() >= 128, "{} spawns", spawns.len());
    let own = bots::config("titanic", 1701, 16);
    assert_eq!(&spawns[..own.ship.spawns.len()], &own.ship.spawns[..]);
    for (i, a) in spawns.iter().enumerate() {
        assert!(
            config
                .ship
                .platforms
                .iter()
                .any(|deck| (deck.height - a.y).abs() < 1e-6),
            "spawn {i} at {a:?} is on no deck"
        );
        for b in &spawns[..i] {
            let apart = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt();
            assert!(a.y != b.y || apart > 1.0, "{a:?} and {b:?} stand together");
        }
    }
    let again = crowd::crowded(&own.ship, 128, &own.rules).expect("a crowd");
    assert_eq!(&again.spawns, spawns);
}

#[test]
fn a_crowd_is_64_to_128() {
    let own = bots::config("titanic", 1701, 16);
    assert!(crowd::crowd_config(&own, 63).is_none());
    assert!(crowd::crowd_config(&own, 129).is_none());
    assert!(crowd::crowd_config(&own, 64).is_some());
}
