//! A room's code put in on the Online screen as a player does: by the keys, a pad, the mouse.

use super::heard::PadHeard;
use super::tests::{build, flow};
use super::*;
use crate::menus::Typed;
use shell::main_menu::MenuInput;
use shell::online_menu::OnlineInput;
use shoal_ui::Nav;

struct Online {
    flow: Flow,
    overlay: Overlay,
    folder: std::path::PathBuf,
}

impl Online {
    fn open(test: &str) -> Online {
        let (mut flow, folder) = flow(test);
        flow.set_name("Ada");
        flow.press(Press::Menu(MenuInput::Online));
        assert_eq!(flow.state(), State::Online);
        let mut online = Online {
            flow,
            overlay: Overlay::new(),
            folder,
        };
        online.hear(&Heard::default());
        online
    }

    /// A frame and the quiet one after it; what was pressed but the code's own edits.
    fn hear(&mut self, heard: &Heard) -> Vec<Press> {
        let mut pressed = Vec::new();
        for heard in [heard, &Heard::default()] {
            let (_, presses) = build(&mut self.overlay, &self.flow, heard);
            for press in presses {
                if matches!(press, Press::Online(OnlineInput::Code(_))) {
                    self.flow.press(press);
                } else {
                    pressed.push(press);
                }
            }
        }
        pressed
    }

    fn typed(&mut self, text: &str) {
        for letter in text.chars() {
            self.hear(&Heard {
                typed: Typed {
                    text: letter.to_string(),
                    backspace: false,
                },
                ..Heard::default()
            });
        }
    }

    fn pad(&mut self, nav: Nav) -> Vec<Press> {
        self.hear(&Heard {
            pad: PadHeard {
                nav,
                ..PadHeard::default()
            },
            ..Heard::default()
        })
    }

    fn code(&self) -> String {
        self.flow.online_menu().code()
    }

    fn on(&self, id: &str) -> bool {
        self.overlay.ctx.focused() == Some(Id::new(id))
    }

    fn down_to(&mut self, id: &str) {
        for _ in 0..12 {
            if self.on(id) {
                return;
            }
            self.pad(DOWN);
        }
        panic!("{id} is never reached");
    }
}

impl Drop for Online {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const STILL: Nav = Nav {
    up: false,
    down: false,
    left: false,
    right: false,
    activate: false,
    back: false,
};
const DOWN: Nav = Nav {
    down: true,
    ..STILL
};
const UP: Nav = Nav { up: true, ..STILL };
const RIGHT: Nav = Nav {
    right: true,
    ..STILL
};
const PRESS: Nav = Nav {
    activate: true,
    ..STILL
};

#[test]
fn a_code_is_typed_a_letter_a_frame() {
    let mut online = Online::open("code-typed");
    online.down_to("online.slot0");
    online.typed("KXRT");
    assert_eq!(online.code(), "KXRT");
    assert_eq!(
        online.hear(&Heard {
            nav: PRESS,
            ..Heard::default()
        }),
        [Press::Online(OnlineInput::Join)],
        "typed whole, Enter joins"
    );
}

#[test]
fn a_code_walked_past_is_left_as_it_was() {
    let mut online = Online::open("code-passed");
    online.down_to("online.join");
    assert_eq!(online.code(), "");
    online.pad(UP);
    online.pad(UP);
    assert_eq!(online.code(), "");
}

#[test]
fn a_pad_alone_sets_a_code_and_goes_on_to_join() {
    let mut online = Online::open("code-pad");
    online.down_to("online.slot0");
    online.pad(PRESS);
    for turns in 1..=4 {
        for _ in 0..turns {
            online.pad(UP);
        }
        online.pad(if turns < 4 { RIGHT } else { PRESS });
    }
    assert_eq!(online.code(), "ABCD");
    online.down_to("online.join");
    assert_eq!(online.code(), "ABCD");
    assert_eq!(online.pad(PRESS), [Press::Online(OnlineInput::Join)]);
}
