//! The flow's screens, HUD and feed over the frame; it draws models and gives back [`Press`]es.

#[cfg(test)]
mod code_typed;
#[cfg(test)]
mod files_broken;
mod heard;
mod screens;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod walked_by_keys;

use crate::seen::Shown;
pub use heard::Heard;

use crate::flow::{Flow, Press, State};
use crate::menus::{self, Screen};
use crate::ui_look::{self, UiLook};
use crate::{hud, results};
use heard::Listening;
use screens::{Presses, Screens, Scrolls};
use shell::match_hud::Veil;
use shell::match_results::ResultsPress;
use shoal_render::{DebugView, OverlayTarget};
use shoal_ui::{DrawList, Id, Ui, UiContext, UiRenderer};
use sound::captions::{Caption, Side};
use sound::ui::UiEvent;

pub struct View<'a> {
    /// `None` draws the match's HUD and feed alone (a shot).
    pub flow: Option<&'a Flow>,
    pub shown: Option<&'a Shown>,
    pub heard: &'a Heard,
    pub fps: Option<f32>,
    /// The Finder of the seat looked through (ADR 0112), if it holds one.
    pub finder: Option<&'a crate::finder::FinderSeen>,
    /// Shown in the frame's place: named, the match's HUD left off (ADR 0136).
    pub debug_view: DebugView,
    /// Shown where the settings ask for them (ADR 0187).
    pub captions: &'a [Caption],
    /// Over everything (ADR 0205).
    pub report: Option<&'a crate::bug_report::Panel>,
    /// The intro's black and words, over the menu too while it lifts off it (ADR 0344).
    pub film: Option<&'a crate::intro::plate::Plate>,
}

impl View<'_> {
    fn state(&self) -> Option<State> {
        self.flow.map(Flow::state)
    }

    /// The match shown, where its HUD goes over it.
    fn hud_of(&self) -> Option<&Shown> {
        let in_match = self.flow.is_none_or(Flow::in_match);
        let hidden = self.state() == Some(State::Photo) || self.debug_view != DebugView::Off;
        self.shown.filter(|_| in_match && !hidden)
    }
}

/// Which screen is up, so a newly opened one gives the focus to its first button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Up {
    Menu,
    Credits,
    Settings,
    Pause,
    Leave,
    Results,
    Out,
    Won,
    Replays,
    Online,
    Room,
}

impl Up {
    fn of(flow: &Flow) -> Option<Up> {
        match flow.state() {
            State::Menu | State::Making { rematch: false } => Some(Up::Menu),
            State::Credits => Some(Up::Credits),
            State::Settings { .. } => Some(Up::Settings),
            State::Paused if flow.asking().is_some() => Some(Up::Leave),
            State::Paused => Some(Up::Pause),
            State::Photo | State::Intro => None,
            State::Results | State::Making { rematch: true } => {
                flow.results_screen().shown().then_some(Up::Results)
            }
            State::Playing if flow.results_screen().won_up() => Some(Up::Won),
            State::Playing => flow.results_screen().out_up().then_some(Up::Out),
            State::Replays => Some(Up::Replays),
            State::Replaying => None,
            State::Online => Some(Up::Online),
            State::Room | State::Joining => Some(Up::Room),
        }
    }

    fn first_focus(self, flow: &Flow) -> Id {
        match self {
            Up::Menu => menus::first_focus(Screen::MainMenu),
            Up::Credits => menus::first_focus(Screen::Credits),
            Up::Settings => menus::first_focus(Screen::Settings),
            Up::Pause => menus::first_focus(Screen::Pause),
            Up::Leave => menus::leave_focus(),
            Up::Results => results::button_id(ResultsPress::Again),
            Up::Out => results::out_button_id(ResultsPress::Pause),
            Up::Won => results::win_button_id(ResultsPress::Continue),
            Up::Online => menus::first_focus(Screen::Online),
            Up::Room => menus::first_focus(Screen::Room),
            Up::Replays => menus::replays_focus(flow.replays().rows.len()),
        }
    }
}

pub struct Overlay {
    ctx: UiContext,
    look: UiLook,
    gpu: Option<UiRenderer>,
    /// The swimmer's frost and dark as pictures, made with the GPU's UI.
    veils: Option<crate::veil::VeilImages>,
    up: Option<Up>,
    scrolls: Scrolls,
    /// In the UI's logical pixels, at the last frame.
    screen: (f32, f32),
    /// The control under the pointer and the one focused, at the last frame.
    pointed: (Option<Id>, Option<Id>),
    /// The tip up was done already at the last frame.
    praised: bool,
    /// The menus' sounds the last frame asked for (UiSounds).
    pub sounds: Vec<UiEvent>,
}

impl Overlay {
    /// Each word and where to press it, as fractions of the window: for a playtest's `press`.
    #[cfg(feature = "dev")]
    pub fn labels(&self) -> Vec<(String, (f64, f64), bool)> {
        let (w, h) = self.screen;
        if w <= 0.0 || h <= 0.0 {
            return Vec::new();
        }
        self.ctx
            .labels()
            .into_iter()
            .map(|l| {
                let c = l.rect.center();
                (
                    l.text,
                    (f64::from(c.x / w), f64::from(c.y / h)),
                    l.pressable,
                )
            })
            .collect()
    }

    pub fn new() -> Self {
        let (ctx, look) = UiLook::context()
            .unwrap_or_else(|e| crate::crash::fatal(&format!("the UI's fonts: {e:?}")));
        Self {
            ctx,
            look,
            gpu: None,
            veils: None,
            up: None,
            scrolls: Scrolls::default(),
            screen: (0.0, 0.0),
            pointed: (None, None),
            praised: false,
            sounds: Vec::new(),
        }
    }

    /// The HUD and feed alone, no screen (a shot).
    #[cfg(feature = "dev")]
    pub fn draw(
        &mut self,
        target: &mut OverlayTarget,
        shown: Option<&Shown>,
        finder: Option<&crate::finder::FinderSeen>,
        debug_view: DebugView,
    ) {
        let heard = Heard::default();
        let view = View {
            flow: None,
            shown,
            heard: &heard,
            fps: None,
            finder,
            debug_view,
            captions: &[],
            report: None,
            film: None,
        };
        self.screens(target, &view);
    }

    /// Returns what was pressed, for `Flow::press`.
    pub fn screens(&mut self, target: &mut OverlayTarget, view: &View) -> Vec<Press> {
        let gpu = self
            .gpu
            .get_or_insert_with(|| UiRenderer::new(target.device, target.format));
        if self.veils.is_none() {
            self.veils = Some(crate::veil::VeilImages::make(|w, h, rgba| {
                gpu.add_image_rgba8(target.device, target.queue, w, h, rgba, true)
            }));
            self.look.art = crate::ui_art::UiArt::load_or_none(|w, h, rgba| {
                gpu.add_image_mipped(target.device, target.queue, w, h, rgba)
            });
        }
        let (list, presses) = self.build([target.size.0, target.size.1], view);
        let Some(gpu) = self.gpu.as_mut() else {
            return presses;
        };
        gpu.render(
            target.device,
            target.queue,
            target.encoder,
            target.view,
            &mut self.ctx,
            &list,
        );
        presses
    }

    /// Built on the CPU, for a frame `size` physical pixels big.
    pub fn build(&mut self, size: [u32; 2], view: &View) -> (DrawList, Vec<Press>) {
        let percent = view.flow.map_or(100, |flow| flow.settings().interface_size);
        let scale = ui_look::sized(size, percent);
        self.open(view.flow);
        let listening = Listening::of(view.flow);
        let input = view.heard.input(view.state(), listening, scale);

        let look = &self.look;
        let mut ui = self.ctx.begin(size, scale, input);
        self.screen = (ui.screen().w, ui.screen().h);
        if view.debug_view != DebugView::Off {
            hud::draw_debug_view(&mut ui, look, view.debug_view);
        }
        let mut praised = false;
        if let Some(shown) = view.hud_of() {
            let done = draw_match(&mut ui, look, self.veils.as_ref(), view, shown);
            praised = done && !self.praised;
            self.praised = done;
        }
        if let (Some(fps), Some(flow), DebugView::Off) = (view.fps, view.flow, view.debug_view) {
            if flow.settings().show_fps && flow.state() != State::Photo {
                hud::draw_fps(&mut ui, look, fps);
            }
        }
        let mut presses = Presses::default();
        if let Some(flow) = view.flow {
            let screens = Screens {
                ui: &mut ui,
                look,
                flow,
                view,
                scrolls: &mut self.scrolls,
                presses: &mut presses,
            };
            screens.draw();
            if let Some(plate) = view.film {
                crate::intro::plate::draw(&mut ui, look, flow.lang(), plate);
            }
        }
        if let Some(panel) = view.report {
            crate::bug_report::draw(&mut ui, look, panel);
        }
        let list = ui.finish();

        let moves = view.heard.input(view.state(), Listening::No, scale).nav;
        self.sounds.clear();
        if self.reached(moves.up || moves.down || moves.left || moves.right) {
            self.sounds.push(UiEvent::Selected);
        }
        if presses.clicked.iter().any(clicks) || praised {
            self.sounds.push(UiEvent::Pressed);
        }
        presses.clicked.append(&mut presses.keyed);
        (list, presses.clicked)
    }

    /// A screen newly up has its first control focused, and is not scrolled.
    fn open(&mut self, flow: Option<&Flow>) {
        let up = flow.and_then(Up::of);
        if up == self.up {
            return;
        }
        self.up = up;
        let focus = up.zip(flow).map(|(up, flow)| up.first_focus(flow));
        self.ctx.set_focus(focus);
        // A screen opening on its first control is not a control reached.
        self.pointed.1 = focus;
        self.scrolls = Scrolls::default();
    }

    /// Whether the pointer came onto a control, or a move brought the focus to one.
    fn reached(&mut self, moved: bool) -> bool {
        let was = self.pointed;
        self.pointed = (self.ctx.hovered(), self.ctx.focused());
        let new = |now: Option<Id>, was: Option<Id>| now.is_some() && now != was;
        new(self.pointed.0, was.0) || (moved && new(self.pointed.1, was.1))
    }
}

/// The match's HUD, feed and words; whether the tip up is done.
fn draw_match(
    ui: &mut Ui,
    look: &UiLook,
    veils: Option<&crate::veil::VeilImages>,
    view: &View,
    shown: &Shown,
) -> bool {
    // Under the HUD: a shove's wedge never hides a word.
    if let Some(flow) = view.flow {
        hud::draw_wedges(ui, look, &shown.wedges(flow.settings().fov_deg));
    }
    let lesson = view.flow.and_then(Flow::lesson);
    let mut boxes = Vec::new();
    if let Some(model) = &shown.now.hud {
        let mut model = std::borrow::Cow::Borrowed(&**model);
        if lesson.is_some() {
            // The tip says its own key: the line of them all gives way.
            model.to_mut().controls = String::new();
        }
        if let Some(flow) = view.flow.filter(|flow| flow.plate_up()) {
            // Another's cold, behind words about the player's own match.
            model.to_mut().veil = Veil::default();
            if flow.keys().pad {
                // A pad's buttons are the plate's, so whose eyes it is in and no more.
                let whose = model.spectating.lines().next().unwrap_or_default();
                model.to_mut().spectating = whose.to_owned();
            }
        }
        boxes = hud::draw_hud(ui, look, &model, veils);
    }
    hud::draw_feed(ui, look, &shown.now.feed);
    boxes.push(hud::feed_area(ui, look));
    boxes.extend(hud::draw_prompt(ui, look, &shown.now.prompt));
    if let Some((text, done)) = &lesson {
        boxes.push(hud::draw_lesson(ui, look, text, *done));
    }
    if let Some(flow) = view.flow.filter(|flow| flow.settings().captions) {
        let told = captioned(flow.lang(), view.captions);
        boxes.extend(hud::draw_captions(ui, look, &told));
    }
    // The Finder's marks, clear of every box the HUD drew (ADR 0112).
    if let Some(finder) = view.finder {
        let size = glam::Vec2::new(ui.screen().w, ui.screen().h);
        let keep: Vec<_> = boxes
            .iter()
            .map(|r| drawing::finder_marks::Keep {
                min: r.min(),
                max: r.max(),
            })
            .collect();
        let marks = drawing::finder_marks::clear_of(finder.marks(size), &keep, size);
        hud::draw_finder(ui, look, &marks, &finder.bonuses.kinds);
    }
    lesson.is_some_and(|(_, done)| done)
}

/// As UiSounds: no click for a slider dragged, a word typed, nor a key's row hearing its key.
fn clicks(press: &Press) -> bool {
    use shell::online_menu::{CodeEdit, OnlineInput};
    if let Press::Online(OnlineInput::Code(edit)) = press {
        return matches!(edit, CodeEdit::TakeUp(_));
    }
    !matches!(
        press,
        Press::Menu(shell::main_menu::MenuInput::Seed(_))
            | Press::Online(OnlineInput::Server(_) | OnlineInput::Name(_))
            | Press::Settings(
                shell::settings_menu::SettingsInput::Slider(..)
                    | shell::settings_menu::SettingsInput::Heard { .. }
            )
    )
}

/// Each caption in the player's language, a sound over or under them saying so in words.
fn captioned(lang: &shell::Language, captions: &[Caption]) -> Vec<(String, Side, f32)> {
    captions
        .iter()
        .map(|caption| {
            let words = lang.t(caption.words);
            let told = match caption.side {
                Side::Above => lang.f("%s · above", &[words.into()]),
                Side::Below => lang.f("%s · below", &[words.into()]),
                Side::Here | Side::Around(_) => words,
            };
            (told, caption.side, caption.shows)
        })
        .collect()
}

/// Said while the photo mode waits.
const PHOTO_KEYS: &str =
    "Photo mode · W A S D, Q, E fly · Shift faster · Wheel zooms · Space takes it · Esc back";
const PHOTO_BUTTONS: &str =
    "Photo mode · %s, %s, %s fly · %s faster · %s, %s zoom · %s takes it · %s back";
