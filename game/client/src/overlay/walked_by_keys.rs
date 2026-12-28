//! The screens walked by the keys alone, pressed at random: something always has the focus.

use super::tests::build;
use super::*;
use crate::flow::tests::{flow, in_room, keep_a_replay, over, temp_folder};
use crate::flow::Effect;
use crate::online::Phase;
use crate::seen::Ending;
use shell::match_results::{OutModel, WinModel};
use shoal_ui::Nav;
use sim::sim_rng::SimRng;
use std::collections::BTreeSet;
use std::sync::Arc;

struct Walk {
    flow: Flow,
    overlay: Overlay,
    rng: SimRng,
    now: f64,
    ending: Option<Ending>,
    told: Vec<String>,
    seen: BTreeSet<String>,
}

impl Walk {
    fn one_in(&mut self, many: i32) -> bool {
        self.rng.randi_range(1, many) == 1
    }

    /// A key, by its moves; Escape is Back and the key itself.
    fn key(&mut self) -> Heard {
        let roll = self.rng.randi_range(0, 11);
        let nav = Nav {
            down: roll < 4,
            up: (4..6).contains(&roll),
            left: roll == 6,
            right: roll == 7,
            activate: (8..11).contains(&roll),
            back: roll == 11,
        };
        Heard {
            nav,
            escape: nav.back,
            ..Heard::default()
        }
    }

    fn hear(&mut self, heard: &Heard) {
        let (_, presses) = build(&mut self.overlay, &self.flow, heard);
        for press in presses {
            self.told
                .push(format!("{:?}: {press:?}", self.flow.state()));
            for effect in self.flow.press(press) {
                if matches!(effect, Effect::StopMatch) {
                    self.ending = None;
                }
            }
        }
    }

    /// What comes of itself: a match made or on, a room joined, a session lost.
    fn goes_on(&mut self) {
        self.now += 1.0;
        let roll = self.rng.randi_range(0, 30);
        if let (State::Playing, Some(ending)) = (self.flow.state(), &mut self.ending) {
            match roll {
                0..=3 if !ending.won => {
                    ending.out_due = true;
                    ending.out = Some(Arc::new(OutModel {
                        title: "Overboard".into(),
                        hint: String::new(),
                    }));
                }
                4..=6 if !ending.out_due => {
                    ending.won = true;
                    ending.win = Some(Arc::new(WinModel {
                        title: "You won".into(),
                        line: String::new(),
                        hint: String::new(),
                    }));
                }
                7..=9 => *ending = over(),
                _ => {}
            }
        }
        self.flow.update(self.now, self.ending.as_ref());
        let phase = match self.flow.state() {
            State::Making { .. } | State::Joining => {
                self.ending = Some(Ending::default());
                self.flow.made(Ok(()));
                return;
            }
            State::Online if self.flow.online_menu().busy && self.one_in(3) => Phase::Room,
            State::Room if self.one_in(12) => Phase::Begun(0),
            _ if self.flow.is_online() && self.one_in(40) => Phase::Ended {
                note: Some(crate::online::Note::Lost),
                rejoin: "KXRT".into(),
            },
            _ => return,
        };
        self.told.push(format!("session {phase:?}"));
        self.flow.session(&in_room(phase));
    }

    fn step(&mut self) {
        self.goes_on();
        let key = self.key();
        self.hear(&key);
        // The screen the key led to, then one more frame: a screen's labels are the last one's.
        self.hear(&Heard::default());
        self.hear(&Heard::default());
        let Some(up) = Up::of(&self.flow) else {
            return;
        };
        self.seen.insert(format!("{up:?}"));
        let ctx = &self.overlay.ctx;
        if ctx.labels().iter().any(|label| label.pressable) {
            let told = self.told[self.told.len().saturating_sub(8)..].join("\n  ");
            assert!(ctx.focused().is_some(), "{up:?}, after {key:?}:\n  {told}");
        }
    }
}

#[test]
fn a_control_has_the_focus_on_every_screen_whatever_the_keys_did() {
    let folder = temp_folder("walked-by-keys");
    let mut seen = BTreeSet::new();
    for seed in 0..20 {
        let mut flow = flow(&folder);
        flow.set_server("ws://127.0.0.1:47923/ws");
        flow.set_name("Ada");
        keep_a_replay(&flow, "1");
        let mut walk = Walk {
            flow,
            overlay: Overlay::new(),
            rng: SimRng::new(seed),
            now: 0.0,
            ending: None,
            told: Vec::new(),
            seen: BTreeSet::new(),
        };
        for _ in 0..500 {
            walk.step();
        }
        seen.append(&mut walk.seen);
    }
    assert_eq!(seen.len(), 11, "{seen:?}");
    let _ = std::fs::remove_dir_all(&folder);
}
