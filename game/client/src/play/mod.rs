//! The game in its window (`shoal_app::Game`): the flow's screens over her and the match.

mod asked;
mod driven;
mod eye;
mod filming;
mod frame;
mod reporting;
mod under_way;

use crate::bindings::Marks;
use crate::clock::Clock;
use crate::dev::Dev;
use crate::dressing::{outside_camera, Her};
use crate::her_frame::{Asked, HerFrame, Moment};
use crate::match_view::MatchView;
use crate::seen::Between;
use crate::{aloft, applied, audio, bursting, flow, match_start, opening, overlay, wet_eye};
use shoal_app::{Ctx, Game};
use shoal_jobs::JobPool;
use shoal_render::{Camera, DrawItem, Lighting, OceanSettings, PostFx, Renderer};
use sim::ai::bot_profile::BotProfile;
use sim::match_config::MatchConfig;
use std::sync::Arc;

pub struct Start {
    /// `--play`: straight into a match, past the menu.
    pub play_now: bool,
    /// A replay, the match argued or the menu's ship, made before the window; done in `init`.
    pub first: Vec<flow::Effect>,
    /// `--frames`, `--grab`, a playtest: windowed, frames neither synced nor capped.
    pub scripted: bool,
    /// Beside a game played by hand (ADR 0290): no sound card opened.
    pub silent: bool,
    /// A playtest's own (`playtest-out/settings`), so a script never changes the player's.
    pub settings_folder: std::path::PathBuf,
    /// `--studio FILE`: the intro's shots are filmed as it asks (ADR 0368).
    pub studio: Option<String>,
    /// `--speed`, for every match made.
    pub speed: f64,
    /// The wall's, or `--record`'s frames' (ADR 0121): every match steps by it.
    pub clock: Arc<dyn Clock>,
}

#[derive(Default)]
pub struct Counted {
    pub hud_timer: f64,
    /// Frames shown in the current second.
    pub frames: u32,
    /// Frames shown in the last second.
    pub fps: f32,
    pub shown: u64,
    /// The run's time a film's match was made at: its loading takes no two runs as many frames.
    pub loading: f64,
}

impl Counted {
    /// Seconds the sea, the people and the gulls are drawn at (ADR 0319).
    fn drawn(&self, run: f64) -> f32 {
        (run - self.loading) as f32
    }
}

pub struct Play {
    pub config: Arc<MatchConfig>,
    pub pool: Arc<JobPool>,
    pub camera: Camera,
    pub light: Lighting,
    pub her: Her,
    pub view: MatchView,
    /// Last frame's items, kept for their memory: some 40,000 a frame (ADR 0040).
    pub drawn: Vec<DrawItem>,
    /// And its sprites: a film's great splash is some 300,000 a frame (ADR 0550).
    pub grains: Vec<drawing::sprites::Sprite>,
    /// Lit panes, deck lights, night glow: a shot's only with `--time`, so the looks' stand.
    pub lit_shown: bool,
    /// The share of their light her mains give this frame (`drawing::dusk::mains`).
    pub mains: f32,
    /// Some of her lamps alone, as a film's shot says.
    pub failing: Vec<crate::her_lights::Failing>,
    /// `--time=`, over the settings'.
    pub time_argued: Option<drawing::dusk::TimeOfDay>,
    pub overlay: Option<overlay::Overlay>,
    /// The window thread's half of the match's sound.
    pub audio: Option<audio::Audio>,
    /// As the flow last asked (`Effect::BakeAhead`).
    pub ahead: Option<match_start::BakeAhead>,
    /// The sun's height this frame, degrees.
    pub sun: f32,
    /// Nudged with `[` and `]`.
    pub sky: applied::Sun,
    pub counted: Counted,
    pub flow: Option<flow::Flow>,
    pub start: Start,
    /// ADR 0058.
    pub dev: Dev,
    /// Taken again as the focus comes back.
    pub grab_asked: bool,
    /// Over a replay, while the mouse's button that looks round is held.
    pub looking: bool,
    pub photo: crate::photo::Photo,
    pub report: crate::bug_report::BugReport,
    /// Polled each frame whatever screen is up (ADR 0120).
    pub session: Option<crate::online::OnlineSession>,
    /// The online match's room's, over the settings' and `--time` until it ends.
    pub room_time: Option<drawing::dusk::TimeOfDay>,
    /// Read once, for a playtest's bot in an online seat.
    pub bot_profiles: std::collections::HashMap<String, Option<Arc<BotProfile>>>,
    pub wet_eye: wet_eye::WetEye,
    pub feeling: bursting::Feeling,
    /// Where the opening's eye started and how far it still is from the seat's (ADR 0194).
    pub opening: Option<(Camera, f32)>,
    /// Until its black is off the menu (ADR 0344).
    pub intro: Option<crate::intro::Intro>,
}

/// The seat drawn as its arms alone: the eyes', but whole while the opening's eye is far off.
fn hidden(view: &MatchView, opening: Option<&(Camera, f32)>) -> Option<usize> {
    let far = opening.is_some_and(|(_, apart)| *apart > opening::OWN_FIGURE);
    view.eyes().filter(|_| !far)
}

impl Play {
    /// `time` and the sun's height in degrees, as argued.
    pub fn new(
        config: Arc<MatchConfig>,
        pool: Arc<JobPool>,
        her: Her,
        start: Start,
        (time, sun): (Option<drawing::dusk::TimeOfDay>, Option<f32>),
    ) -> Play {
        let high = sun.unwrap_or(applied::PLAIN_SUN);
        let time = time.unwrap_or(drawing::dusk::TimeOfDay::Afternoon);
        Play {
            camera: outside_camera(&config.ship),
            config,
            pool,
            light: applied::plain_day(high),
            her,
            view: MatchView::new(),
            drawn: Vec::new(),
            grains: Vec::new(),
            lit_shown: true,
            mains: 1.0,
            failing: Vec::new(),
            time_argued: None,
            overlay: None,
            audio: None,
            ahead: None,
            sun: high,
            sky: applied::Sun::new(time, sun),
            counted: Counted::default(),
            flow: None,
            start,
            dev: Dev::default(),
            grab_asked: false,
            looking: false,
            photo: Default::default(),
            report: Default::default(),
            session: None,
            room_time: None,
            bot_profiles: Default::default(),
            wet_eye: Default::default(),
            feeling: Default::default(),
            opening: None,
            intro: None,
        }
    }

    pub fn ship_matrix(&self) -> glam::Mat4 {
        self.view.ship_matrix(&self.config.ship)
    }

    fn look(&self) -> applied::Look {
        self.flow
            .as_ref()
            .map_or_else(applied::Look::default, |f| applied::Look::of(f.settings()))
    }

    /// Her frame, the figures after her; her fittings placed on `pool`'s threads (ADR 0044).
    pub fn her_frame(&mut self, moment: Moment, pool: Option<&JobPool>) -> HerFrame {
        let mut items = std::mem::take(&mut self.drawn);
        items.clear();
        let her = &mut self.her;
        let at = self.view.placed(&self.config.ship, her.sinking.as_ref());
        let asked = Asked {
            camera: &self.camera,
            sun: self.sun,
            mains: self.mains,
            failing: &self.failing,
            night: self.sky.time == drawing::dusk::TimeOfDay::Night,
            lit: self.lit_shown,
            moment,
            pool,
        };
        let mut frame = her.worn.frame(&at, &asked, items);
        if let (Some(game), Some(figures)) = (&self.view.game, &her.figures) {
            let hidden = hidden(&self.view, self.opening.as_ref());
            if her.people.is_none() {
                frame
                    .items
                    .extend(figures.items(&game.then, &game.now, self.view.alpha, hidden));
            }
        }
        frame
    }

    pub fn fly(
        &mut self,
        r: &mut Renderer,
        seconds: f32,
        dt: f32,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<drawing::sprites::Sprite>,
    ) {
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        let when = aloft::When {
            seconds,
            dt,
            night: self.sky.time == drawing::dusk::TimeOfDay::Night,
            past: self.wind_of_her_way(),
        };
        self.her.worn.fly(r, &at, &when, items, grains);
        if let Some(audio) = &mut self.audio {
            audio.gulls(self.her.worn.gulls_cried());
        }
    }

    pub fn pose_people(&mut self, r: &mut Renderer, seconds: f32) {
        let hidden = hidden(&self.view, self.opening.as_ref());
        if let (Some(game), Some(people)) = (&self.view.game, &mut self.her.people) {
            people.draw_seen(
                r,
                Between {
                    then: &game.then,
                    now: &game.now,
                    alpha: self.view.alpha,
                },
                hidden,
                seconds,
                Some(&self.camera),
                self.her.sinking.as_ref(),
            );
        }
    }

    /// `nudge` in degrees.
    pub fn light_sky(&mut self, nudge: f32) {
        let (tick, end) = self
            .view
            .game
            .as_ref()
            .map_or((0, -1), |g| (g.now.tick, g.now.end_tick));
        if nudge != 0.0 {
            self.sky.nudge_by(nudge, tick, end);
        }
        (self.light, self.sun) = self.sky.lighting(tick, end);
        if let Some(flow) = &self.flow {
            applied::cut(&mut self.light, flow.settings());
        }
        self.mains = drawing::dusk::mains(self.sky.time, tick, end);
        self.failing.clear();
    }

    pub fn light_lamps(&mut self) {
        if let Some(game) = &self.view.game {
            let seconds = game.now.tick as f64 * sim::ticks::Ticks::SECONDS_PER_TICK;
            self.her.worn.tick(&game.now.pose, seconds);
        }
    }

    /// The time of day's exposure (ADR 0042) and film.
    pub fn expose(&self, r: &mut Renderer) {
        let brightness = self.flow.as_ref().map_or(0.0, |f| f.settings().brightness);
        r.exposure = applied::exposure(self.sky.time, brightness);
        r.grade = applied::grade(drawing::dusk::film(self.sky.time));
        r.post_fx = PostFx::default();
    }

    /// Whoever swims in the open rides the swell: its figure, its eye and the ring it holds.
    pub(crate) fn bear(&mut self, r: &Renderer, clock: f32, dt: f32) {
        let (Some(game), Some(people)) = (&self.view.game, &mut self.her.people) else {
            return;
        };
        let between = Between {
            then: &game.then,
            now: &game.now,
            alpha: self.view.alpha,
        };
        people.bear(between, r.ocean.as_ref(), clock, dt);
        if let Some(borne) = self.view.eyes().and_then(|seat| people.borne().get(seat)) {
            self.camera.position.y += borne;
        }
        if let Some(view) = &mut self.her.sinking {
            view.show.scene.borne.clear();
            view.show.scene.borne.extend_from_slice(people.borne());
        }
    }

    /// Whether the mouse is the game's: asked for, and no report being typed.
    pub(crate) fn grabs(&self) -> bool {
        (self.grab_asked || self.looking) && !self.report.is_open()
    }

    /// Unfocused, the seat lets go at once: no frame may come to read the keys (ADR 0074).
    fn focus_changed(&mut self, ctx: &mut Ctx, focused: bool) {
        self.looking = false;
        if focused {
            if self.grabs() {
                ctx.grab_cursor(true);
            }
        } else if let Some(game) = &self.view.game {
            if !self.driven() {
                game.wish().let_go();
            }
        }
    }
}

impl Game for Play {
    fn init(&mut self, ctx: &mut Ctx) {
        ctx.renderer.ocean = Some(OceanSettings::default());
        let start = std::mem::take(&mut self.start.first);
        // A run recorded frame by frame has a clock that is not the speakers'.
        self.audio = if self.start.clock.framed() {
            self.dev.tape()
        } else {
            Some(audio::Audio::new(self.start.silent))
        };
        // The settings first: her panes are lit for the time of day's sun as she is dressed.
        let window = !self.start.scripted;
        // A scripted run draws the look as tuned, on any GPU and beside any other run.
        if let Some(flow) = self.flow.as_mut().filter(|_| window) {
            flow.suit_gpu(ctx.renderer);
            flow.on_keyboard(Marks::of_keyboard());
        }
        self.perform(ctx, vec![flow::Effect::ApplySettings { window }]);
        self.perform(ctx, start);
        if !self.her.is_pending() {
            self.dress(ctx.renderer, Arc::clone(&self.config));
        }
    }

    /// The match steps on its own thread (ADR 0007).
    fn tick(&mut self, _ctx: &mut Ctx, _dt: f64) {}

    fn focus(&mut self, ctx: &mut Ctx, focused: bool) {
        self.focus_changed(ctx, focused);
        // Another keyboard may have been picked meanwhile; a script's hints are a US one's.
        if let Some(flow) = self
            .flow
            .as_mut()
            .filter(|_| focused && !self.start.scripted)
        {
            flow.on_keyboard(Marks::of_keyboard());
        }
        if let (Some(audio), Some(flow)) = (&mut self.audio, &self.flow) {
            audio.window_in_front(focused, flow.settings());
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, dt: f64, _alpha: f64) {
        self.show_frame(ctx, dt);
    }

    fn closing(&mut self) {
        if let Some(flow) = &mut self.flow {
            flow.closing();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_being_typed_keeps_the_mouse_from_the_game() {
        let start = Start {
            play_now: false,
            first: Vec::new(),
            scripted: true,
            silent: true,
            settings_folder: std::path::PathBuf::new(),
            studio: None,
            speed: 1.0,
            clock: Arc::new(crate::clock::Wall),
        };
        let config = bots::config("trawler", 1701, 8);
        let pool = Arc::new(JobPool::new(1));
        let mut play = Play::new(config, pool, Her::default(), start, (None, None));
        assert!(!play.grabs(), "the menu's");
        play.grab_asked = true;
        assert!(play.grabs(), "a match's");
        play.report.open = Some(crate::bug_report::Open {
            text: String::new(),
            folder: std::path::PathBuf::new(),
            context: String::new(),
            shot_due: false,
            paused_it: false,
        });
        assert!(!play.grabs(), "asked for still, but a report is typed");
        play.report.open = None;
        assert!(play.grabs(), "the match's again");
    }
}
