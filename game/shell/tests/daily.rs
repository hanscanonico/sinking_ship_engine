use shell::daily::{day_of, Daily};

#[test]
fn a_day_has_one_sinking_and_days_differ() {
    let fleet = 7;
    let today = Daily::of(20_440, fleet);
    assert_eq!(today, Daily::of(20_440, fleet));
    assert!(today.ship < fleet && today.seed >= 1);
    let year: Vec<Daily> = (20_440..20_805).map(|day| Daily::of(day, fleet)).collect();
    let seeds: std::collections::BTreeSet<u32> = year.iter().map(|d| d.seed).collect();
    assert_eq!(seeds.len(), year.len(), "no seed twice in a year");
    for ship in 0..fleet {
        let days = year.iter().filter(|d| d.ship == ship).count();
        assert!(
            (30..80).contains(&days),
            "ship {ship}: {days} days of the year"
        );
    }
    assert_eq!(Daily::of(3, 0).ship, 0, "no fleet, no panic");
}

#[test]
fn the_day_turns_at_the_players_own_midnight() {
    let noon = 1_765_022_400;
    assert_eq!(day_of(noon, 0), 20_428);
    assert_eq!(day_of(noon + 12 * 3600 - 1, 0), 20_428);
    assert_eq!(day_of(noon + 12 * 3600, 0), 20_429);
    // Two hours east it is tomorrow two hours sooner; before 1970 is day 0.
    assert_eq!(day_of(noon + 10 * 3600, 2 * 3600), 20_429);
    assert_eq!(day_of(-5, 0), 0);
}
