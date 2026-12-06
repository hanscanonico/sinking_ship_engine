//! What a room says while its players wait (RoomText, the Godot game's RoomScreen's words;
//! Unity's `RoomTextTests`): the host told to start, the others to wait, a quick game counting
//! down whole seconds from when its roster came, a match on or just over, everyone watching,
//! and a watcher told they take no seat. And a sign's line lettered from its font (Lettering).

use drawing::lettering;
use drawing::room_text::{self, english, Player, RoomRoster};
use drawing::sign_font::{Rect, SignFont};
use glam::Vec3;
use sim::ticks::Ticks;

fn roster(you_host: bool, you_watch: bool, everyone_watches: bool) -> RoomRoster {
    RoomRoster {
        code: "KXRT".to_owned(),
        players: vec![
            Player::new("Ada", true, false, everyone_watches),
            Player::new("Bea", false, false, you_watch || everyone_watches),
        ],
        you: if you_host { 0 } else { 1 },
        ..RoomRoster::default()
    }
}

#[test]
fn the_host_is_told_to_start_and_the_others_to_wait() {
    let status = |roster: &RoomRoster| room_text::status(roster, false, false, -1, &english);
    assert!(status(&roster(true, false, false)).starts_with("You host"));
    assert_eq!(
        status(&roster(false, false, false)),
        "Waiting for the host to start."
    );
    assert!(status(&roster(false, true, false)).ends_with("You watch: you take no seat."));
    assert_eq!(
        status(&roster(true, false, true)),
        "Everyone here watches: someone has to play."
    );
}

#[test]
fn a_match_on_just_over_or_begun_is_said_so() {
    let mut playing = roster(true, false, false);
    playing.playing = true;
    assert!(room_text::status(&playing, false, false, -1, &english).starts_with("A match is on"));
    assert!(
        room_text::status(&playing, true, false, -1, &english).starts_with("That match is over")
    );
    assert!(room_text::status(&playing, false, true, -1, &english).starts_with("The match begins"));
}

#[test]
fn a_quick_game_counts_down_from_when_its_roster_came() {
    let mut quick = roster(false, false, false);
    quick.quick = true;
    quick.starts_in = Ticks::RATE as i64 * 15;
    let ends = room_text::quick_ends_ms(Some(&quick), 2000);
    assert_eq!(ends, 17000);
    assert_eq!(room_text::seconds_until(ends, 2000), 15);
    assert_eq!(
        room_text::seconds_until(ends, 16001),
        1,
        "a part of a second is a whole one"
    );
    assert_eq!(room_text::seconds_until(ends, 18000), 0);
    assert!(room_text::status(&quick, false, false, 15, &english).contains("15 s"));
    assert_eq!(
        room_text::status(&quick, false, false, 0, &english),
        "Quick game: starting…"
    );
    assert_eq!(
        room_text::quick_ends_ms(Some(&roster(true, false, false)), 2000),
        -1,
        "a room its host starts counts nothing"
    );
    assert_eq!(room_text::aboard(2, 8, &english), "Aboard · 2 of 8");
}

/// A line is centred on its point, its capitals' middle at its height, each glyph a quad whose
/// picture is read with v down, and a letter not baked a space.
#[test]
fn a_line_is_lettered_about_its_centre_with_its_picture_flipped() {
    let mut font = SignFont::default();
    font.fill(
        "AB",
        vec![Rect::new(0.0, 0.5, 0.5, 0.5), Rect::new(0.5, 0.5, 0.5, 0.5)],
        vec![Rect::new(0.0, 0.0, 0.5, 0.7), Rect::new(0.0, 0.0, 0.5, 0.7)],
        vec![0.5, 0.5],
        0.7,
    );
    assert_eq!(font.width("A B"), 1.25, "a space is a quarter em");
    let mut quads = Vec::new();
    lettering::line(
        &font,
        "A B",
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::X,
        Vec3::NEG_Z,
        1.0,
        |quad| quads.push(quad),
    );
    assert_eq!(quads.len(), 2);
    let low = quads[0].corners[0];
    let high = quads[1].corners[2];
    assert!((low.x + high.x).abs() < 1e-6, "centred across");
    assert!(
        ((low.y + high.y) * 0.5 - 2.0).abs() < 1e-6,
        "its capitals' middle at its height"
    );
    // Its foot at the picture's v 0.5 up (Unity's) is 0.5 down (wgpu's); its head at the top.
    assert_eq!(quads[0].uvs[0].y, 0.5);
    assert_eq!(quads[0].uvs[2].y, 0.0);
}
