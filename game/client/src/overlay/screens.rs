//! Each of the flow's screens drawn, and what is pressed on it or heard while it is up.

use super::heard::{Heard, Listening};
use super::View;
use crate::bindings::KeyInput;
use crate::flow::{Flow, Press, ReplayPress, State, WatchedFrom};
use crate::hears;
use crate::hud;
use crate::menus::{self, MenuView, PageScroll, ReplayPlate};
use crate::results::{self, ResultsView};
use crate::ui_look::UiLook;
use shell::keys::Action;
use shell::match_results::ResultsPress;
use shell::pause_menu::PauseChoice;
use shell::Language;
use shoal_app::PadButton;
use shoal_ui::Ui;
use sim::match_transcript::MatchTranscript;

/// Where the screens that scroll stand, kept between frames.
#[derive(Default)]
pub(super) struct Scrolls {
    pub credits: f32,
    pub replays: f32,
    pub settings: PageScroll,
}

#[derive(Default)]
pub(super) struct Presses {
    /// On the screens' controls.
    pub clicked: Vec<Press>,
    /// Of keys: they make no click.
    pub keyed: Vec<Press>,
}

/// The screen a flow is at, for one frame.
pub(super) struct Screens<'a, 'u> {
    pub ui: &'a mut Ui<'u>,
    pub look: &'a UiLook,
    pub flow: &'a Flow,
    pub view: &'a View<'a>,
    pub scrolls: &'a mut Scrolls,
    pub presses: &'a mut Presses,
}

impl<'a> Screens<'a, '_> {
    pub fn draw(mut self) {
        match self.flow.state() {
            State::Menu | State::Making { rematch: false } => self.main_menu(),
            State::Online => self.online(),
            State::Room | State::Joining => self.room(),
            State::Credits => self.credits(),
            State::Replays => self.replays(),
            State::Replaying => self.replaying(),
            State::Settings { .. } => self.settings(),
            State::Paused => self.paused(),
            State::Intro => {
                if self.heard().skips() {
                    self.keyed(Press::SkipIntro);
                }
            }
            State::Photo => self.photo(),
            State::Playing => self.playing(),
            State::Results | State::Making { rematch: true } => self.results(),
        }
    }

    fn lang(&self) -> &'a Language {
        self.flow.lang()
    }

    fn heard(&self) -> &'a Heard {
        self.view.heard
    }

    fn clicked(&mut self, presses: impl IntoIterator<Item = Press>) {
        self.presses.clicked.extend(presses);
    }

    fn keyed(&mut self, press: Press) {
        self.presses.keyed.push(press);
    }

    fn main_menu(&mut self) {
        let view = MenuView {
            version: format!(
                "{} · {}",
                shell::menu_text::version(env!("CARGO_PKG_VERSION")),
                env!("LAST_ONE_DRY_COMMIT")
            ),
            typed: self.heard().typed.clone(),
            daily: self.flow.daily_words(),
        };
        let (lang, menu) = (self.lang(), self.flow.menu());
        let pressed = menus::draw_main_menu(self.ui, self.look, lang, menu, &view);
        self.clicked(pressed.into_iter().map(Press::Menu));
    }

    fn online(&mut self) {
        let (lang, flow) = (self.lang(), self.flow);
        let view = menus::OnlineView {
            rule: shell::online_menu::OnlineMenu::rule(flow.server_rules(), lang),
            typed: self.heard().typed.clone(),
        };
        let pressed = menus::draw_online(self.ui, self.look, lang, flow.online_menu(), &view);
        self.clicked(pressed.into_iter().map(Press::Online));
    }

    fn room(&mut self) {
        let (lang, menu) = (self.lang(), self.flow.room_menu());
        if let Some(model) = self.flow.room_model() {
            let pressed = menus::draw_room(self.ui, self.look, lang, model, menu);
            self.clicked(pressed.map(Press::Room));
        }
    }

    fn credits(&mut self) {
        let (lang, page) = (self.lang(), self.flow.page());
        let scroll = &mut self.scrolls.credits;
        let back = menus::draw_credits(self.ui, self.look, lang, page, scroll);
        self.clicked(back.then_some(Press::CreditsBack));
    }

    fn replays(&mut self) {
        let (lang, wheel) = (self.lang(), self.heard().wheel);
        let (menu, scroll) = (self.flow.replays(), &mut self.scrolls.replays);
        let choice = menus::draw_replays(self.ui, self.look, lang, menu, scroll, wheel);
        self.clicked(choice.map(Press::Replays));
    }

    fn replaying(&mut self) {
        let heard = self.heard();
        let mut seek = None;
        let mut play = ReplayPress::Pause;
        if let Some(plate) = self.replay_plate() {
            let lang = self.lang();
            let pressed = menus::draw_replay_plate(self.ui, self.look, lang, &plate);
            self.clicked(pressed.map(Press::Replay));
            play = plate.play_press();
            let (on, back) = (
                heard.nav.right || heard.pad.button == Some(hears::ON),
                heard.nav.left || heard.pad.button == Some(hears::BACK),
            );
            let step = i32::from(on) - i32::from(back);
            if step != 0 && plate.eyes >= 0 {
                let (tick, last) = plate.ticks;
                seek = Some(ReplayPress::Seek {
                    tick: (tick + step * menus::REPLAY_STEP).clamp(0, last),
                    seat: plate.eyes,
                });
            }
        }
        let pad = heard.pad;
        let press = if heard.escape || pad.start || pad.nav.back {
            Some(ReplayPress::Leave)
        } else if heard.space || pad.nav.activate {
            Some(play)
        } else if pad.button == Some(hears::PACE) {
            Some(ReplayPress::Pace)
        } else {
            seek
        };
        if let Some(press) = press {
            self.keyed(Press::Replay(press));
        }
    }

    fn replay_plate(&self) -> Option<ReplayPlate> {
        let (lang, flow) = (self.lang(), self.flow);
        let (replay, shown) = flow.watching().zip(self.view.shown)?;
        let hud = shown.now.hud.as_ref();
        let viewing = hud.map_or("", |hud| hud.viewing.as_str());
        let steps = if flow.keys().pad {
            let family = self.heard().pad.family;
            [hears::BACK, hears::ON]
                .map(|button| crate::pad::word_of(button, lang, family))
                .join(" ")
        } else {
            "← →".to_owned()
        };
        let mut plate = ReplayPlate::of(
            lang,
            (flow.keys(), &steps),
            replay,
            shown.now.tick,
            (shown.now.eyes, viewing),
            (flow.replay_paused(), flow.replay_pace()),
            flow.watched_from() == Some(WatchedFrom::List),
        );
        if let Some(told) = flow.photo_told() {
            plate.hints = photo_line(lang, told.map(short));
        }
        if flow.seeking() {
            if let Some((_, whole)) = plate.clock.split_once(" / ") {
                plate.clock = format!("… / {whole}");
            }
        }
        Some(plate)
    }

    fn settings(&mut self) {
        let (heard, lang, flow) = (self.heard(), self.lang(), self.flow);
        let menu = flow.settings_menu();
        // Each page's rows bind its own device, whatever is in hand.
        let keys = flow.keyboard_words();
        let buttons = flow.bindings().pad.words(lang, heard.pad.family);
        let controls = menu.controls(
            lang,
            flow.settings(),
            &|action| keys.both(action).to_string(),
            &|action| lang.t(menus::key_title(action)),
            &|action| buttons.both(action).to_string(),
        );
        let scroll = (&mut self.scrolls.settings, heard.wheel);
        let input = menus::draw_settings(self.ui, self.look, lang, menu, &controls, scroll);
        self.clicked(input.map(Press::Settings));
        let bound = match Listening::of(Some(flow)) {
            Listening::No => None,
            Listening::ForButton => heard.pad.button.map(Press::BindPad),
            Listening::ForKey => {
                let key = heard.pressed.iter().find(|key| key.bindable());
                key.map(|key| Press::Bind(*key))
            }
        };
        if let Some(press) = bound {
            self.keyed(press);
        }
    }

    fn paused(&mut self) {
        let (lang, flow) = (self.lang(), self.flow);
        let press = match flow.asking() {
            Some(choice) => {
                let yes = menus::draw_leave(self.ui, self.look, lang, choice);
                yes.map(|yes| {
                    if yes {
                        Press::Pause(choice)
                    } else {
                        Press::Stay
                    }
                })
            }
            None => {
                let chosen = menus::draw_pause(self.ui, self.look, lang, &flow.pause_model());
                chosen.map(|choice| match choice {
                    PauseChoice::Menu | PauseChoice::Quit => Press::AskLeave(choice),
                    choice => Press::Pause(choice),
                })
            }
        };
        self.clicked(press);
    }

    fn photo(&mut self) {
        let (heard, lang, flow) = (self.heard(), self.lang(), self.flow);
        let line = match flow.photo_told() {
            Some(told) => photo_line(lang, told.map(|path| path.display().to_string())),
            None if flow.keys().pad => {
                let named = |button| crate::pad::word_of(button, lang, heard.pad.family);
                let mut said = vec![flow.keys().word(Action::MoveUp).to_string()];
                said.extend(
                    [
                        PadButton::LeftTrigger,
                        PadButton::RightTrigger,
                        PadButton::LeftShoulder,
                        PadButton::DpadUp,
                        PadButton::DpadDown,
                        PadButton::South,
                        PadButton::East,
                    ]
                    .map(named),
                );
                let said: Vec<_> = said.into_iter().map(Into::into).collect();
                lang.f(super::PHOTO_BUTTONS, &said)
            }
            None => {
                let walk = crate::bindings::WALKS.map(|way| flow.keys().word(way));
                let [down, up] = flow.keys().rising.clone();
                let said = [walk.join(" ").into(), down.into(), up.into()];
                lang.f(super::PHOTO_KEYS, &said)
            }
        };
        hud::draw_photo_line(self.ui, self.look, &line);
        let left = KeyInput::Mouse(shoal_app::MouseButton::Left);
        if self.pause_heard() || heard.pad.nav.back {
            self.keyed(Press::PauseKey);
        } else if heard.space || heard.moves().activate || heard.pressed.contains(&left) {
            self.keyed(Press::Shutter);
        }
    }

    fn pause_heard(&self) -> bool {
        let heard = self.heard();
        let pause = self.flow.bindings().keys_of(Action::Pause);
        heard.escape || heard.pad.start || heard.any_of(&pause)
    }

    fn playing(&mut self) {
        let (lang, flow) = (self.lang(), self.flow);
        let screen = flow.results_screen();
        let ready = screen.ready(flow.now());
        if let (true, Some(model)) = (screen.out_up(), flow.out()) {
            // Skipping, the plate says how far the match has got (ADR 0108).
            let skipped = self.view.shown.filter(|_| flow.skipping()).map(|shown| {
                let clock = MatchTranscript::clock(shown.now.tick);
                lang.f("Skipping to the result · %s", &[clock.into()])
            });
            let plate = results::OutView {
                ready,
                baking: flow.baking(),
                skipped,
                online: flow.is_online(),
            };
            let press = results::draw_out_plate(self.ui, self.look, lang, model, &plate);
            self.clicked(press.map(Press::Results));
        }
        if let (true, Some(model)) = (screen.won_up(), flow.win()) {
            let press = results::draw_win_plate(self.ui, self.look, lang, model, ready);
            self.clicked(press.map(Press::Results));
        } else if screen.won() {
            let seats = shell::Seats::offline();
            let line = shell::Words::new(lang, flow.keys(), &seats).won_line();
            hud::draw_won_line(self.ui, self.look, &line);
        }
        if self.pause_heard() {
            self.keyed(Press::PauseKey);
        } else if self.heard().click {
            self.keyed(Press::Click);
        }
        self.results_keys();
    }

    fn results(&mut self) {
        let (lang, flow) = (self.lang(), self.flow);
        let (screen, baking) = (flow.results_screen(), flow.baking());
        if let (true, Some(model)) = (screen.shown(), flow.results()) {
            let mut model = std::borrow::Cow::Borrowed(&**model);
            if baking {
                model.to_mut().hint = lang.t(shell::match_results::WORKING);
            }
            let seed = flow.config().map(|config| config.match_seed.max(0) as u64);
            let view = ResultsView {
                seed: seed
                    .map(|seed| results::seed_line(lang, seed))
                    .unwrap_or_default(),
                ready: screen.ready(flow.now()),
                baking,
                replay_playable: flow.replay_playable() && !baking,
                online: flow.is_online(),
            };
            let press = results::draw_results(self.ui, self.look, lang, &model, &view);
            self.clicked(press.map(Press::Results));
        }
        self.results_keys();
        if self.heard().pad.start && !self.heard().again {
            self.keyed(Press::Results(ResultsPress::Again));
        }
    }

    /// The results' key that is not the UI's.
    fn results_keys(&mut self) {
        if self.heard().again {
            self.keyed(Press::Results(ResultsPress::Again));
        }
    }
}

fn photo_line(lang: &Language, told: Result<String, &str>) -> String {
    match told {
        Ok(path) => lang.f("Saved to %s", &[path.into()]),
        Err(why) => lang.f("The picture could not be saved: %s", &[why.into()]),
    }
}

/// A path's last three parts, such as `USER/Desktop/FILE`.
fn short(path: &std::path::Path) -> String {
    let parts: Vec<_> = path.components().collect();
    let last: std::path::PathBuf = parts[parts.len().saturating_sub(3)..].iter().collect();
    last.display().to_string()
}
