//! The screens walked by random presses: each keeps its promises, and leads back to the menu.

use super::tests::{flow, in_room, keep_a_replay, over, temp_folder};
use super::*;
use crate::online::Phase;
use shell::match_results::{OutModel, WinModel};
use sim::sim_rng::SimRng;
use std::collections::BTreeSet;

struct Walk {
    flow: Flow,
    rng: SimRng,
    now: f64,
    /// The match made: how it stands.
    ending: Option<Ending>,
    kept: Arc<ReplayFile>,
    grabbed: bool,
    paused: bool,
    held: bool,
    told: Vec<String>,
    seen: BTreeSet<String>,
}

/// Pressed there it may do something; anywhere else it must do nothing.
fn offers(state: State, press: &Press) -> bool {
    match state {
        State::Menu => matches!(press, Press::Menu(_)),
        State::Credits => matches!(press, Press::CreditsBack),
        State::Settings { .. } => matches!(press, Press::Settings(_)),
        State::Playing => matches!(press, Press::PauseKey | Press::Click | Press::Results(_)),
        State::Paused => matches!(press, Press::Pause(_) | Press::AskLeave(_) | Press::Stay),
        State::Photo => matches!(press, Press::PauseKey | Press::Shutter),
        State::Results => matches!(press, Press::Results(_)),
        State::Replays => matches!(press, Press::Replays(_)),
        State::Replaying => matches!(press, Press::Replay(_)),
        State::Online => matches!(press, Press::Online(_)),
        State::Room | State::Joining => matches!(press, Press::Room(_)),
        State::Making { .. } | State::Intro => true,
    }
}

impl Walk {
    fn new(flow: Flow, kept: Arc<ReplayFile>, seed: i64) -> Walk {
        Walk {
            flow,
            rng: SimRng::new(seed),
            now: 0.0,
            ending: None,
            kept,
            grabbed: false,
            paused: false,
            held: false,
            told: Vec::new(),
            seen: BTreeSet::new(),
        }
    }

    fn one_in(&mut self, many: i32) -> bool {
        self.rng.randi_range(1, many) == 1
    }

    fn heard(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::GrabCursor(on) => self.grabbed = *on,
                Effect::Control(Control::Pause(on)) => self.paused = *on,
                Effect::Control(Control::Hold(on)) => self.held = *on,
                Effect::Control(Control::Finish) => self.ending = Some(over()),
                Effect::StopMatch => self.ending = None,
                _ => {}
            }
        }
    }

    fn press(&mut self, press: Press) {
        self.told
            .push(format!("{:?}: {press:?}", self.flow.state()));
        let effects = self.flow.press(press);
        self.heard(&effects);
    }

    /// The match a moment on, unless it stands still.
    fn play_on(&mut self) {
        let kind = self.flow.kind();
        let seated = matches!(kind, Some(Kind::Played | Kind::Online));
        let roll = self.rng.randi_range(0, 11);
        if let Some(ending) = self.ending.as_mut().filter(|_| !self.paused) {
            match roll {
                0 if seated && !ending.won && !ending.over => {
                    ending.out_due = true;
                    ending.out = Some(Arc::new(OutModel {
                        title: "Overboard".into(),
                        hint: String::new(),
                    }));
                }
                1 if seated && !ending.out_due && !ending.over => {
                    ending.won = true;
                    ending.win = Some(Arc::new(WinModel {
                        title: "You won".into(),
                        line: String::new(),
                        hint: String::new(),
                    }));
                }
                2 => {
                    *ending = Ending {
                        replay: Some(Arc::clone(&self.kept)),
                        ..over()
                    }
                }
                _ => {}
            }
            self.told.push(format!(
                "out {}, won {}, over {}",
                ending.out_due, ending.won, ending.over
            ));
        }
        let effects = self.flow.update(self.now, self.ending.as_ref());
        self.heard(&effects);
    }

    fn made(&mut self) {
        let made = if self.one_in(8) {
            Err("no such ship".to_string())
        } else {
            self.ending = Some(Ending::default());
            Ok(())
        };
        self.told.push(format!("made {made:?}"));
        let effects = self.flow.made(made);
        self.heard(&effects);
    }

    fn session(&mut self, phase: Phase) {
        self.told.push(format!("session {phase:?}"));
        let effects = self.flow.session(&in_room(phase));
        self.heard(&effects);
    }

    fn step(&mut self) {
        self.now += f64::from(self.rng.randi_range(1, 20)) * 0.1;
        self.play_on();
        match self.flow.state() {
            State::Making { .. } | State::Joining if self.one_in(2) => self.made(),
            State::Replaying if self.flow.seeking() && self.one_in(2) => self.made(),
            State::Online if self.one_in(2) => {
                self.press(Press::Online(OnlineInput::Create));
                self.session(Phase::Room);
            }
            State::Room if self.one_in(2) => self.session(Phase::Begun(0)),
            _ if self.flow.is_online() && self.one_in(40) => self.session(Phase::Ended {
                note: Some(crate::online::Note::Lost),
                rejoin: "KXRT".into(),
            }),
            _ => {
                let press = self.any_press();
                self.press(press);
            }
        }
        self.keeps_its_promises();
    }

    fn any_press(&mut self) -> Press {
        use PauseChoice as P;
        use ResultsPress as R;
        let mut presses = vec![
            Press::Menu(MenuInput::Play),
            Press::Menu(MenuInput::Watch),
            Press::Menu(MenuInput::Settings),
            Press::Menu(MenuInput::Credits),
            Press::Menu(MenuInput::Replays),
            Press::Menu(MenuInput::Online),
            Press::Settings(SettingsInput::Back),
            Press::CreditsBack,
            Press::Replays(ReplaysChoice::Watch(0)),
            Press::Replays(ReplaysChoice::Back),
            Press::Replay(ReplayPress::Pause),
            Press::Replay(ReplayPress::Pace),
            Press::Replay(ReplayPress::Seek { tick: 9, seat: 1 }),
            Press::Replay(ReplayPress::Again { seat: 0 }),
            Press::Replay(ReplayPress::Leave),
            Press::Online(OnlineInput::Back),
            Press::Room(RoomInput::Leave),
            Press::AskLeave(P::Menu),
            Press::Stay,
            // Twice as likely: what most of the match's screens lie behind.
            Press::PauseKey,
            Press::PauseKey,
            Press::Click,
            Press::Shutter,
            Press::Pause(P::Resume),
            Press::Pause(P::Resume),
            Press::Pause(P::Skip),
            Press::Pause(P::Menu),
            Press::Pause(P::Settings),
            Press::Pause(P::Photo),
            Press::Results(R::Again),
            Press::Results(R::Menu),
            Press::Results(R::Pause),
            Press::Results(R::Skip),
            Press::Results(R::Continue),
            Press::Results(R::Results),
            Press::Results(R::WatchReplay),
        ];
        if !self.one_in(4) {
            let state = self.flow.state();
            presses.retain(|press| offers(state, press));
        }
        let at = self.rng.randi_range(0, presses.len() as i32 - 1);
        presses.swap_remove(at as usize)
    }

    fn keeps_its_promises(&mut self) {
        let (flow, state) = (&self.flow, self.flow.state());
        let screen = &flow.outcome.screen;
        self.seen.insert(format!(
            "{state:?}, online {}, out {}, won {}",
            flow.is_online(),
            screen.out_up(),
            screen.won_up()
        ));
        // What it asked for comes in the next frame.
        let over = self.ending.as_ref().is_some_and(|ending| ending.over);
        if state == State::Joining || (state == State::Playing && over) {
            return;
        }

        let told = || self.told[self.told.len().saturating_sub(12)..].join("\n  ");
        let grabbed = match state {
            State::Playing => !flow.outcome.plate_up(),
            State::Photo => true,
            _ => false,
        };
        assert_eq!(self.grabbed, grabbed, "pointer, {state:?}:\n  {}", told());
        if self.ending.is_none() {
            return;
        }

        let held = state != State::Playing || screen.won_up();
        assert_eq!(self.held, held, "the seat held, {state:?}:\n  {}", told());
        let paused = match state {
            State::Paused | State::Photo | State::Settings { .. } => !flow.is_online(),
            State::Replaying if !flow.seeking() => flow.replay_paused(),
            _ => return,
        };
        assert_eq!(self.paused, paused, "paused, {state:?}:\n  {}", told());
    }

    /// The way back a player looks for on each screen.
    fn home(&mut self) {
        for _ in 0..8 {
            self.now += 1.0;
            let effects = self.flow.update(self.now, self.ending.as_ref());
            self.heard(&effects);
            let press = match self.flow.state() {
                State::Menu => return,
                State::Making { .. } | State::Joining => {
                    self.made();
                    continue;
                }
                State::Playing if self.flow.outcome.screen.won_up() => {
                    Press::Results(ResultsPress::Results)
                }
                State::Playing if self.flow.outcome.plate_up() => {
                    Press::Results(ResultsPress::Menu)
                }
                State::Playing | State::Photo => Press::PauseKey,
                State::Paused => Press::Pause(PauseChoice::Menu),
                State::Results => Press::Results(ResultsPress::Menu),
                State::Settings { .. } => Press::Settings(SettingsInput::Back),
                State::Credits => Press::CreditsBack,
                State::Replays => Press::Replays(ReplaysChoice::Back),
                State::Replaying => Press::Replay(ReplayPress::Leave),
                State::Online => Press::Online(OnlineInput::Back),
                State::Room => Press::Room(RoomInput::Leave),
                State::Intro => Press::SkipIntro,
            };
            self.press(press);
        }
        panic!("no way back from {:?}: {:?}", self.flow.state(), self.told);
    }
}

#[test]
fn every_screen_keeps_its_promises_and_leads_back_to_the_menu() {
    let folder = temp_folder("walked");
    let mut seen = BTreeSet::new();
    for seed in 0..20 {
        let mut flow = flow(&folder);
        flow.set_server("ws://127.0.0.1:47923/ws");
        flow.set_name("Ada");
        let kept = keep_a_replay(&flow, "1");
        let mut walk = Walk::new(flow, kept, seed);
        for _ in 0..20 {
            for _ in 0..25 {
                walk.step();
            }
            walk.home();
        }
        seen.append(&mut walk.seen);
    }
    // With fewer, the walk no longer gets where the faults were.
    assert!(seen.len() >= 22, "{seen:#?}");
    let _ = std::fs::remove_dir_all(&folder);
}
