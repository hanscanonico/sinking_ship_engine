//! The game's host of the must-sink rule's bakes (`bots::bake`, ADR 0088) chooses the sinking
//! the rule chooses in turn, to the byte, however many it bakes at once.

use sim::sinking::must_sink::MustSink;

/// A match's sinking as chosen in turn (`None`) or with so many bakes at once: its counts and
/// origin told, and its timeline's every byte.
fn chosen(ship: &str, seed: u64, width: Option<usize>) -> (String, Vec<u8>) {
    let config = bots::config(ship, seed, 4);
    if let Some(width) = width {
        assert!(
            bots::bake::sinking_beside(&config, width),
            "{ship}: chosen, {width} at once"
        );
        let rule = config.choosing().expect("a rule");
        assert!(rule.borrow().is_done(), "nothing left to bake in turn");
    }
    let choice = config.sinking().expect("a sinking");
    let told = format!(
        "draws {} thrown {} bakes {} rung {} sure {} origin {:?}",
        choice.draws,
        choice.thrown,
        choice.bakes,
        choice.rung,
        choice.sure,
        MustSink::origin_of(&choice)
    );
    let timeline = choice.timeline.as_ref().expect("its timeline");
    (told, timeline.to_bytes())
}

#[test]
fn bakes_side_by_side_choose_the_sinking_chosen_in_turn() {
    // The ferry's first hits leave her afloat at this seed: several bakes; the steamer's one.
    for (ship, seed, several) in [("ferry", 1, true), ("steamer", 1701, false)] {
        let in_turn = chosen(ship, seed, None);
        assert_eq!(
            !in_turn.0.contains(" bakes 1 "),
            several,
            "{ship}: {}",
            in_turn.0
        );
        for width in [1, 2, 4] {
            let beside = chosen(ship, seed, Some(width));
            assert_eq!(beside.0, in_turn.0, "{ship}: {width} at once");
            assert!(
                beside.1 == in_turn.1,
                "{ship}: her timeline, {width} at once"
            );
        }
    }
}
