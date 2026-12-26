//! The game in its window (`shoal_app::Game`): the flow's screens over her and the match.

use crate::bindings::KeyBindings;
use crate::clock::Clock;
use crate::dev::{Dev, Driven};
use crate::dressing::{outside_camera, Dressed, Her};
use crate::her_frame::{self, Asked, HerFrame, Moment};
use crate::match_loop::{Between, Seen, Ticking};
use crate::match_start::{self, Hookup, MatchStart, Order};
use crate::match_view::{self, MatchView};
use crate::{aloft, applied, audio, bursting, flow, menu_view, opening};
use crate::{overlay, sinking, spray, wet_eye};
use glam::Vec3;
use shell::GameSettings;
use shoal_app::{Ctx, Game, Input, KeyCode};
use shoal_jobs::JobPool;
use shoal_render::{Camera, DrawItem, Lighting, OceanSettings, PostFx, Renderer};
use sim::ai::bot_profile::BotProfile;
use sim::match_config::MatchConfig;
use sim::ticks::Ticks;
use std::sync::Arc;

/// Metres either side of the eye its water's lean is taken over.
const LEANS_OVER: f32 = 0.1;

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
    pub fn ship_matrix(&self) -> glam::Mat4 {
        self.view.ship_matrix(&self.config.ship)
    }

    fn look(&self) -> applied::Look {
        self.flow
            .as_ref()
            .map_or_else(applied::Look::default, |f| applied::Look::of(f.settings()))
    }

    pub fn view_kick(&self) -> f32 {
        self.flow.as_ref().map_or(1.0, |f| f.settings().view_kick)
    }

    pub fn follow(&mut self, dt: f64) {
        let Some(camera) = self.view.follow(dt, self.view_kick()) else {
            self.opening = None;
            return;
        };
        let Some(share) = self.opening_share() else {
            self.opening = None;
            self.camera = camera;
            return;
        };
        let back = self.opening_back(&camera);
        let (from, _) = *self
            .opening
            .get_or_insert_with(|| (opening::start(&camera, back), 0.0));
        self.camera = opening::between(&from, &camera, share);
        let apart = self.camera.position.distance(camera.position);
        self.opening = Some((from, apart));
    }

    /// How far in the opening's eye is (ADR 0194): a played seat's own eyes, the view kick not off.
    fn opening_share(&self) -> Option<f32> {
        let game = self.view.game.as_ref()?;
        let own = game.local_seat >= 0 && game.now.eyes == game.local_seat;
        if !own || self.view.ghost_walks() || self.view_kick() <= 0.0 {
            return None;
        }
        let ticks =
            f64::from(game.then.tick) + self.view.alpha * f64::from(game.now.tick - game.then.tick);
        opening::share(
            ticks * Ticks::SECONDS_PER_TICK,
            f64::from(self.config.countdown_ticks) * Ticks::SECONDS_PER_TICK,
        )
    }

    /// Metres back the opening starts: a share of how far off her whole length is seen from.
    fn opening_back(&self, seat: &Camera) -> f32 {
        let whole = outside_camera(&self.config.ship).position;
        (whole.distance(seat.position) * 0.3).clamp(10.0, 40.0)
    }

    /// The lens the settings ask, unless a script put another on; `aspect` the window's.
    pub fn fit_lens(&mut self, aspect: f32) {
        let across = self
            .flow
            .as_ref()
            .map_or_else(|| GameSettings::default().fov_deg, |f| f.settings().fov_deg);
        self.camera.fov_y = self
            .dev
            .lens
            .or(self.photo.lens())
            .unwrap_or_else(|| applied::fov_y(across + self.view.widened(), aspect));
    }

    /// Her rooms' pressure in the eyes' own bones and on their lens (ADR 0322).
    fn press(&mut self) {
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        let felt = self.feeling.felt(&at, self.camera.position);
        if self.view.eyes().is_none() {
            return;
        }
        let forward = self.camera.forward();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let sent = felt.way.dot(right).atan2(felt.way.dot(forward));
        self.view.press(&felt, f64::from(sent));
        self.wet_eye.splash(felt.drenched);
    }

    fn kick(&mut self, dt: f32) {
        self.press();
        let strength = self.view_kick();
        let offset = self.view.kick(strength, dt, &self.config.rules);
        self.camera.roll = offset.z;
        if offset == Vec3::ZERO {
            return;
        }
        let forward = self.camera.forward();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let eye = drawing::eye::Eye {
            position: self.camera.position,
            forward,
            up: right.cross(forward),
            fov_y: self.camera.fov_y,
        };
        (self.camera.yaw, self.camera.pitch) = eye.kicked(offset).yaw_pitch();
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
            past: self.film_wind(),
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

    /// The water over the eye, and what it leaves on the lens; `cut` to another eye's view.
    fn wet_eye(&mut self, r: &mut Renderer, seconds: f32, cut: bool) {
        let over = self.water_over_eye(r).unwrap_or(wet_eye::Over::None);
        self.wet_eye.step(over.metres(), seconds, cut);
        if let Some(people) = &self.her.people {
            self.wet_eye.splash(people.splashed());
        }
        r.lens_wet = self.wet_eye.lens();
        let foul = self.eye_in_foul().unwrap_or(false);
        let mut water = wet_eye::immersion(over, self.camera.position.y, foul);
        if let Some(water) = &mut water {
            let (murk, silt) = self.film_water();
            water.absorb *= murk;
            water.silt = silt;
        }
        r.set_immersion(water);
    }

    /// The piece of her the eye is on: its seat's, or a film's.
    fn piece_seen(&self, now: &Seen) -> i32 {
        let seated = self.view.eyes().map(|seat| now.seats[seat].piece);
        seated.unwrap_or_else(|| self.film_piece())
    }

    fn eye_in_foul(&self) -> Option<bool> {
        let game = self.view.game.as_ref()?;
        let piece = self.piece_seen(&game.now);
        let (at, turn) = crate::view::place(&game.then, &game.now, piece, self.view.alpha);
        let to_ship = crate::view::matrix(at, turn).inverse();
        let held = drawing::axes::to_sim(to_ship.transform_point3(self.camera.position));
        let kind = game.now.pose.of_piece(piece).kind_at(held)?;
        Some(drawing::inner_water::fouled(kind))
    }

    /// Metres: as drawn on the decks near it, else as the sim holds it, else the sea's.
    fn water_over_eye(&self, r: &Renderer) -> Option<wet_eye::Over> {
        let game = self.view.game.as_ref()?;
        let piece = self.piece_seen(&game.now);
        let (at, turn) = crate::view::place(&game.then, &game.now, piece, self.view.alpha);
        let eye = self.camera.position;
        let to_ship = crate::view::matrix(at, turn).inverse();
        let drawn = self.her.sinking.as_ref();
        let over_at = |aside: Vec3| {
            drawn.and_then(|view| view.water_over(piece, to_ship.transform_point3(eye + aside)))
        };
        if let Some(over) = over_at(Vec3::ZERO) {
            let lean = |way: Vec3| match (over_at(way * LEANS_OVER), over_at(-way * LEANS_OVER)) {
                (Some(ahead), Some(behind)) if ahead.is_finite() && behind.is_finite() => {
                    ((ahead - behind) / (2.0 * LEANS_OVER)).clamp(-1.0, 1.0)
                }
                _ => 0.0,
            };
            let lean = glam::Vec2::new(lean(Vec3::X), lean(Vec3::Z));
            return Some(wet_eye::Over::Room(over, lean));
        }
        let pose = game.now.pose.of_piece(piece);
        let held = drawing::axes::to_sim(to_ship.transform_point3(eye));
        if pose.cell_at(held) != sim::sinking::cell_map::CellMap::NONE {
            let over = (pose.water_height(held) - held.y) as f32;
            return Some(wet_eye::Over::Room(over, glam::Vec2::ZERO));
        }
        let sea = r.ocean.as_ref()?;
        let face = sinking::swell_of(sea).height(glam::Vec2::new(eye.x, eye.z), r.time);
        Some(wet_eye::Over::Sea(face - eye.y, sea.sea_level))
    }

    /// `nudge` in degrees.
    pub fn light_sky(&mut self, nudge: f32) {
        let (tick, end) = self
            .view
            .game
            .as_ref()
            .map_or((0, -1), |g| (g.now.tick, g.now.end_tick));
        let length = drawing::dusk::length_of(&self.config.ship);
        if nudge != 0.0 {
            self.sky.nudge_by(nudge, tick, end, length);
        }
        (self.light, self.sun) = self.sky.lighting(tick, end, length);
        if let Some(flow) = &self.flow {
            applied::cut(&mut self.light, flow.settings());
        }
        self.mains = drawing::dusk::mains(self.sky.time, tick, end);
        self.failing.clear();
    }

    /// The bonuses as her sinking drew them (ADR 0112).
    pub fn finder_seen(&self) -> Option<crate::finder::FinderSeen> {
        let game = self.view.game.as_ref()?;
        let drawn = self
            .her
            .sinking
            .as_ref()
            .map_or(&[][..], |view| &view.show.scene.frame.bonuses[..]);
        crate::finder::seen(game, self.view.alpha, self.view.eyes(), drawn, &self.camera)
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

    pub fn dress(&mut self, r: &mut Renderer, config: Arc<MatchConfig>) {
        match self.her.dress(r, &config, &self.pool) {
            Dressed::Kept => self.config = config,
            Dressed::Changed => self.wear(config),
            Dressed::Pending => {}
        }
    }

    fn wear(&mut self, config: Arc<MatchConfig>) {
        self.camera = outside_camera(&config.ship);
        self.config = config;
    }

    fn sew(&mut self, r: &mut Renderer) {
        if let Some(config) = self.her.sew(r) {
            self.wear(config);
        }
    }

    /// Dressed, heard, and the match made for it (`match_start`).
    fn start(&mut self, ctx: &mut Ctx, order: Order) {
        self.view.latch = Default::default();
        // A sinking baked ahead goes on only where it is this match's.
        if let Some(ahead) = self.ahead.take() {
            ahead.leave_to(order.config());
        }
        let config = Arc::clone(order.config());
        self.dress(ctx.renderer, Arc::clone(&config));
        if let Some(audio) = &mut self.audio {
            audio.begin_match(&config, order.local_seat());
        }
        let by_bot = self.autopilot();
        self.view.starting = Some(MatchStart::begin(order, &self.pool, by_bot));
    }

    fn take_made(&mut self, ctx: &mut Ctx) {
        // A match made waits for her drawing: it is drawn from its first tick.
        if self.her.is_pending() {
            return;
        }
        let Some(starting) = &mut self.view.starting else {
            return;
        };
        if let Some(sinking) = &mut self.her.sinking {
            sinking.show.scene.framed = self.start.clock.framed();
        }
        let (her, audio, flow) = (&self.her, &self.audio, &self.flow);
        let hookup = || Hookup {
            sinking: her.sinking.as_ref().map(sinking::SinkingView::ticker),
            hearing: audio.as_ref().and_then(audio::Audio::hearing),
            words: flow.as_ref().map(|f| (f.lang().clone(), f.keys().clone())),
            speed: self.start.speed,
            steps: Arc::clone(&self.view.steps),
        };
        let Some(made) = starting.poll(hookup) else {
            return;
        };
        self.view.starting = None;
        self.her.free_spare(ctx.renderer);
        // A replay made again at another moment keeps its eye as it flew.
        let seeking = flow.as_ref().is_some_and(|f| f.seeking());
        let result = made.map(|made| {
            if !seeking {
                self.view.free = made.eye_free();
            }
            let _ = self.view.made_on.compare_exchange(
                0,
                self.counted.shown.max(1),
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
            );
            self.view.ticking = Some(made.start(Arc::clone(&self.start.clock)));
            self.view.lit = -1;
            if self.start.clock.framed() {
                self.counted.loading = ctx.time;
            }
        });
        let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.made(result));
        self.perform(ctx, effects);
    }

    fn take_shown(&mut self, ctx: &mut Ctx) {
        if let Some(failed) = self.view.ticking.as_ref().and_then(Ticking::failed) {
            // The match thread died: back to the menu, which says so.
            self.view.ticking = None;
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.failed(&failed));
            self.perform(ctx, effects);
        }
        if let Some(ticking) = &mut self.view.ticking {
            // The settings' language or keys may have changed: the match's HUD follows.
            if let Some(flow) = &self.flow {
                ticking.speak(flow.lang(), flow.keys());
            }
            let shown = ticking.shown();
            self.view.alpha = shown.alpha;
            let tick = shown.now.tick;
            if let Some(flow) = &mut self.flow {
                flow.teach(&shown);
            }
            self.view.game = Some(shown);
            if tick != self.view.lit {
                self.view.lit = tick;
                self.light_lamps();
            }
        }
    }

    fn steer(&mut self, ctx: &mut Ctx, input: &Input, dt: f64, was_free: bool, placed: bool) {
        let nudge = self.dev_keys(ctx, input);
        let game = self.view.game.is_some();
        let framing = self
            .flow
            .as_ref()
            .is_some_and(|flow| flow.state() == crate::flow::State::Photo);
        if let Some(free) = self
            .photo
            .turned(framing, self.view.free, self.camera.fov_y)
        {
            self.view.free = free;
        }
        if framing {
            self.photo.zoom(input.scroll);
        }
        if (input.pressed(KeyCode::Tab) && self.view.may_fly_free() && !framing) || !game {
            // Out of the ghost too: Tab frees the eye from it (`MatchView::spectate`'s C).
            self.view.free = !self.view.free || !game;
            if let Some(ghost) = &mut self.view.ghost {
                ghost.walk.keep(false);
            }
        }
        let look = self.look();
        let games = KeyBindings::new();
        let keys = self.flow.as_ref().map_or(&games, |f| f.bindings());
        if self.keys_drive() {
            let press_to_hold = self
                .flow
                .as_ref()
                .is_some_and(|f| f.settings().press_to_hold);
            self.view.wish(input, look, (keys, press_to_hold), dt);
        }
        self.view.spectate(input, keys, self.camera.forward());
        self.view.walk_ghost(input, look, keys, dt);
        if let Some(game) = &self.view.game {
            let mut wish = game.wish();
            wish.free = self.view.free;
            wish.ghost = self.view.ghost_walks();
        }
        if self.view.free && !was_free && game && !placed {
            // Out of a seat's eyes: stepped back from its head, now drawn, over its shoulder.
            let back = self.camera.forward() * 2.5 - Vec3::Y * 0.3;
            self.camera.position -= back;
        }
        if placed || !self.view.free {
            self.view.flown = false;
        }
        if self.view.free {
            self.view.flown |= match_view::fly(&mut self.camera, look, input, dt);
        }
        if self.view.flown && game {
            self.keep_over_sea(ctx.renderer, self.counted.drawn(ctx.time), dt as f32);
        }
        self.light_sky(nudge * 10.0 * dt as f32);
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

    /// Over the open sea's waves, but free within her hull's dry boxes (ADR 0100).
    fn keep_over_sea(&mut self, r: &Renderer, time: f32, dt: f32) {
        let Some(ocean) = &r.ocean else {
            return;
        };
        let eye = self.camera.position;
        let sea = ocean.height_at(glam::Vec2::new(eye.x, eye.z), time);
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        let dry = self.her.worn.dry_boxes(&at);
        self.camera.position = match_view::over_sea(eye, sea, &dry, dt);
    }

    /// Unfocused, the seat lets go at once: no frame may come to read the keys (ADR 0074).
    fn focus_changed(&mut self, ctx: &mut Ctx, focused: bool) {
        if focused {
            if self.grab_asked {
                ctx.grab_cursor(true);
            }
        } else if let Some(game) = &self.view.game {
            if !self.driven() {
                let mut wish = game.wish();
                wish.stick = sim::Vec2::new(0.0, 0.0);
                wish.buttons = 0;
            }
        }
    }

    fn poll_session(&mut self, ctx: &mut Ctx) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.poll((ctx.time * 1e3) as i64);
        let shown = session.shown();
        let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.session(&shown));
        self.perform(ctx, effects);
    }

    /// This game's data does not read: the Online screen says the server was not reached.
    fn cannot_dial(&mut self, ctx: &mut Ctx, why: &str) {
        log::warn!("online: no session: {why}");
        let shown = crate::online::SessionShown::ended(crate::online::Note::NoConnection);
        let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.session(&shown));
        self.perform(ctx, effects);
    }

    /// The local seat from the keys (or a playtest's bot), every other as the server sends it.
    fn play_online(&mut self, ctx: &mut Ctx) {
        let autopilot = self.autopilot();
        let (Some(session), Some(flow)) = (&mut self.session, &self.flow) else {
            return;
        };
        let Some(begun) = session.take_begun() else {
            return;
        };
        let config = Arc::clone(&begun.config);
        let seat = begun.seat;
        let wish = Arc::new(std::sync::Mutex::new(crate::match_loop::Wish::default()));
        let source: Option<Box<dyn sim::input_source::InputSource>> = if seat < 0 {
            None
        } else if autopilot {
            // Each tier's profile read once, the first time a bot plays it.
            let root = flow.data_root().to_string_lossy().into_owned();
            let profile = self
                .bot_profiles
                .entry(config.bot_tier.clone())
                .or_insert_with(|| {
                    BotProfile::for_tier(&root, &config.bot_tier)
                        .ok()
                        .flatten()
                        .map(Arc::new)
                });
            profile.clone().map(|profile| {
                Box::new(sim::ai::bot_input_source::BotInputSource::new(
                    seat,
                    profile,
                    Arc::clone(&config),
                    None,
                )) as Box<dyn sim::input_source::InputSource>
            })
        } else {
            Some(Box::new(crate::match_loop::LocalInputSource::new(
                seat,
                Arc::clone(&wish),
            )))
        };
        let online = match_start::Online {
            played: session.play(source),
            names: shell::room_text::seat_names(flow.lang(), config.seats, seat, &begun.players),
            correction_time: flow.net_rules().map_or(0.1, |n| n.correction_time),
            wish,
        };
        // In its host's time of day, as every member draws it; the player's own after the match.
        self.room_time = drawing::dusk::parse(Some(&begun.time));
        if let Some(time) = self.room_time {
            self.sky.time = time;
        }
        self.start(ctx, Order::Online(Box::new(online)));
        self.light_sky(0.0);
    }

    pub(crate) fn perform(&mut self, ctx: &mut Ctx, effects: Vec<flow::Effect>) {
        use flow::Effect;
        for effect in effects {
            match effect {
                Effect::StartMatch(order) => self.start(ctx, order),
                Effect::BakeAhead(config) => {
                    // The one before gives up as it is dropped.
                    self.ahead = None;
                    self.ahead = match_start::BakeAhead::begin(config);
                }
                Effect::StopMatch => {
                    self.view.stop();
                    if let Some(intro) = &mut self.intro {
                        intro.over();
                        // The film's sea was its own.
                        ctx.renderer.ocean = Some(OceanSettings::default());
                    }
                    if let Some(audio) = &mut self.audio {
                        audio.end_match();
                        audio.end_film();
                    }
                    self.her.fresh_sinking(ctx.renderer, &self.config);
                    // The player's own time of day again, after a room's (only then).
                    let saved = self.flow.as_ref().map(|f| f.settings().time_of_day());
                    if let (Some(_), Some(saved)) = (self.room_time.take(), saved) {
                        self.sky.time = self.time_argued.unwrap_or(saved);
                        self.light_sky(0.0);
                    }
                }
                Effect::Control(control) => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.control(control);
                    }
                }
                Effect::GrabCursor(grab) => {
                    self.grab_asked = grab;
                    ctx.grab_cursor(grab);
                }
                Effect::ApplySettings { window } => {
                    let Some(settings) = self.flow.as_ref().map(|f| f.settings().clone()) else {
                        continue;
                    };
                    // An online match keeps its room's time of day whatever is applied.
                    let own = self.time_argued.unwrap_or(settings.time_of_day());
                    self.sky.time = self.room_time.unwrap_or(own);
                    self.light_sky(0.0);
                    if let Some(audio) = &mut self.audio {
                        audio.set_volumes(&settings);
                    }
                    let scripted = self.start.scripted;
                    let (vsync, max_fps) = applied::pacing(&settings);
                    ctx.set_vsync(vsync && !scripted);
                    ctx.set_max_fps(max_fps.filter(|_| !scripted));
                    ctx.renderer.antialias = applied::antialias(&settings);
                    ctx.renderer.indirect = applied::indirect(&settings);
                    ctx.renderer.volumetrics = applied::volumetrics(&settings);
                    ctx.renderer
                        .set_render_scale(applied::render_scale(&settings));
                    if window {
                        use shell::game_settings::Window;
                        ctx.window.set_fullscreen(match settings.window {
                            Window::Windowed => None,
                            Window::Borderless => Some(shoal_app::Fullscreen::Borderless(None)),
                            Window::Exclusive => Some(shoal_app::fullscreen::exclusive(ctx.window)),
                        });
                    }
                }
                Effect::ShowShip(config) => {
                    // Behind the menu only: a match made or being made keeps its own.
                    if self.view.game.is_none() && self.view.starting.is_none() {
                        self.dress(ctx.renderer, config);
                    }
                }
                Effect::Connect(link) => {
                    let Some(flow) = &self.flow else {
                        continue;
                    };
                    // The flow asks no Connect without net rules (the Online screen says so).
                    let Some(net_rules) = flow.net_rules().cloned() else {
                        continue;
                    };
                    let rules = Arc::clone(flow.rules());
                    let silence = flow.server_rules().silence_timeout;
                    log::info!(
                        "online: dialling {} as {}",
                        link.server_url,
                        link.player_name
                    );
                    match crate::online::OnlineSession::dial(link, rules, net_rules, silence) {
                        Ok(session) => self.session = Some(session),
                        Err(why) => self.cannot_dial(ctx, &why),
                    }
                }
                Effect::Session(ask) => {
                    if let Some(session) = &mut self.session {
                        session.ask(ask);
                    }
                }
                Effect::HangUp => self.session = None,
                Effect::Photo(path) => self.photo.asked = Some(path),
                Effect::PlayOnline => {
                    self.view.stop();
                    self.play_online(ctx);
                }
                Effect::PlayIntro(film) => self.play_intro(ctx, *film),
                Effect::Quit => ctx.exit(),
            }
        }
    }

    /// With `PROFILE=1`.
    fn profile(&self, r: &Renderer, parts: &[std::time::Duration; 6]) {
        let [drawn_at, heard_at, sunk_at, scened, posed, all] = *parts;
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
        // ADR 0050: waiting on the target is the GPU (or swap chain) behind; the rest the CPU's.
        let render = all - posed;
        let t = r.timings();
        let rest = render.saturating_sub(t.acquired_in + t.encoded_in + t.submitted_in);
        let gpu = r.gpu_summary().map_or(String::new(), |g| {
            format!(
                "; gpu busy {:.2} ms, frame to frame {:.2} ms",
                g.busy_ms, g.period_ms
            )
        });
        log::info!(
            "scene {:.2} ms (her frame {:.2}, audio {:.2}, sinking {:.2}, applied {:.2}), people {:.2} ms, render {:.2} ms (target {:.2} ms, recording {:.2} ms, its batching {:.2} ms, submitted {:.2} ms: submit {:.2}, present {:.2}; overlay and rest {:.2} ms){gpu}",
            ms(scened),
            ms(drawn_at),
            ms(heard_at - drawn_at),
            ms(sunk_at - heard_at),
            ms(scened - sunk_at),
            ms(posed - scened),
            ms(render),
            ms(t.acquired_in),
            ms(t.encoded_in),
            ms(t.prepared_in),
            ms(t.submitted_in),
            ms(t.queued_in),
            ms(t.presented_in),
            ms(rest),
        );
    }
}

impl Play {
    fn hear(&mut self, dt: f64) {
        let eyes = self.view.eyes();
        let Some(audio) = &mut self.audio else {
            return;
        };
        let alpha = self.view.alpha;
        let piece = self.view.game.as_ref().map(|game| {
            move |piece| {
                let (at, turn) = crate::view::place(&game.then, &game.now, piece, alpha);
                crate::view::matrix(at, turn)
            }
        });
        if let Some(heard) = &mut audio.game {
            heard.set_listener_seat(eyes);
            let ticking = self.view.ticking.as_ref();
            heard.pace = ticking.map_or(1.0, |ticking| ticking.pace() as f32);
        }
        let piece = piece.as_ref().map(|p| p as &dyn Fn(i32) -> glam::Mat4);
        audio.on_frame(
            dt as f32,
            self.camera.position,
            self.camera.forward(),
            piece,
        );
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
        if let (Some(audio), Some(flow)) = (&mut self.audio, &self.flow) {
            audio.window_in_front(focused, flow.settings());
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, dt: f64, _alpha: f64) {
        self.dev.frame_at(ctx.time);
        self.sew(ctx.renderer);
        self.take_made(ctx);
        self.roll(ctx, dt);
        self.take_shown(ctx);
        self.film_gape();
        let ending = self.view.game.as_ref().map(|g| g.now.ending.clone());
        let night = self.sky.time == drawing::dusk::TimeOfDay::Night;
        let effects = self.flow.as_mut().map_or(Vec::new(), |flow| {
            flow.at_night(night);
            flow.update(ctx.time, ending.as_ref())
        });
        self.perform(ctx, effects);
        self.poll_session(ctx);
        let was_free = self.view.free;
        let Driven {
            mut shots,
            injected,
            placed,
        } = self.drive(ctx, dt);
        let input = injected.as_ref().unwrap_or(ctx.input);
        // While the report takes the keys, the match and the screens hear none of them.
        let unheard = Input::default();
        let input = if self.report_keys(ctx, input) {
            &unheard
        } else {
            input
        };
        if let Some(flow) = &mut self.flow {
            flow.in_hand(input.on_pad.then_some(input.pad.family));
        }
        if input.pad.lost() {
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.pad_lost());
            self.perform(ctx, effects);
        }
        if self.filming() {
            self.view.free = true;
            self.light_sky(0.0);
            self.film_light();
        } else {
            self.steer(ctx, input, dt, was_free, placed);
        }
        self.show_buffers(ctx);

        let clock = std::time::Instant::now();
        let (w, h) = ctx.renderer.size();
        let aspect = w as f32 / h.max(1) as f32;
        self.follow(dt);
        self.fit_lens(aspect);
        self.kick(dt as f32);
        // Felt only with the pad in hand and the match under it, not a menu.
        if input.on_pad && input.grabbed {
            let share = self.flow.as_ref().map_or(1.0, |f| f.settings().vibration);
            let (strong, weak) = self.view.rumble();
            ctx.rumble(strong * share, weak * share);
        }
        if self.view.game.is_none() {
            // No match shown: the menu's camera drifting about the ship it offers.
            self.camera = menu_view::camera(
                &self.config.ship,
                self.ship_matrix(),
                ctx.time as f32,
                self.camera.fov_y,
                aspect,
            );
        }
        // The sea's time set before what floats on it is placed: a film's boats, the wreckage.
        let time = self.counted.drawn(ctx.time);
        ctx.renderer.time = time;
        self.bear(ctx.renderer, time, dt as f32);
        self.film_eye(ctx.renderer);
        let left_out = self.film_leaves_out();
        let now = self.view.game.as_ref().map(|game| &game.now);
        let cuts = match (&mut self.her.sinking, now) {
            (Some(view), Some(now)) => {
                view.left_out = left_out;
                view.cuts(now)
            }
            _ => Vec::new(),
        };
        self.her.worn.break_railings(ctx.renderer, now, cuts);
        if let (Some(view), Some(_)) = (&mut self.her.sinking, &self.view.game) {
            view.take_plan(ctx.renderer);
        }
        if self.skips_ahead(&shots) {
            // Unseen: only what is made off the frame is taken in, so it is there once she is drawn.
            if let Some(view) = &mut self.her.sinking {
                view.take_made(ctx.renderer);
            }
            self.hear(dt);
            self.dev.listen(dt, true);
            self.dev.skipped = true;
            return;
        }
        let skipped = std::mem::take(&mut self.dev.skipped);
        let her = &mut self.her;
        let at = self.view.placed(&self.config.ship, her.sinking.as_ref());
        her.worn.bow_walls(ctx.renderer, &at.bursting());
        let pool = Arc::clone(ctx.renderer.job_pool());
        self.her.worn.bell_left_out = left_out.bell;
        let mut frame = self.her_frame(Moment::Window(dt as f32), Some(&pool));
        let drawn_at = clock.elapsed();
        self.hear(dt);
        let eyes = self.view.eyes();
        let heard_at = clock.elapsed();
        let r = &mut *ctx.renderer;
        // A cut: TAA's history and the motion start afresh rather than smear.
        let from = (self.view.game.is_some(), eyes, self.view.ghost_walks());
        let filmed = self.intro.as_ref().is_some_and(|intro| intro.cut);
        let cut = placed || filmed || skipped || self.view.seen_from != Some(from);
        if filmed || skipped {
            r.cut();
        } else if cut {
            r.reset_history();
        }
        self.view.seen_from = Some(from);
        self.expose(r);
        self.film_glass(r, dt as f32);
        let (mut sunk, mut foam) = (Vec::new(), Vec::new());
        let mut grains = std::mem::take(&mut self.grains);
        grains.clear();
        let (gushes, told) = (self.film_gushes(), self.film_floods());
        if let (Some(view), Some(game)) = (&mut self.her.sinking, &self.view.game) {
            let eye = sinking::eye(self.camera.position, self.camera.forward(), eyes);
            view.show.scene.water.told = told;
            for (cue, on) in &gushes {
                view.show.scene.throw(cue, *on, self.camera.position);
            }
            view.frame(
                r,
                Between {
                    then: &game.then,
                    now: &game.now,
                    alpha: self.view.alpha,
                },
                eye,
                &mut frame.items,
                &mut sunk,
                &mut grains,
            );
            foam.extend(view.foam().iter().map(spray::foam));
        }
        self.film_wake(r, &mut frame, &mut foam, &mut grains);
        r.set_foam_patches(&foam);
        self.film_lamps(&mut sunk);
        let sunk_at = clock.elapsed();
        her_frame::apply(r, &frame, &sunk, &mut self.light);
        self.film_glow();
        let scened = clock.elapsed();
        self.wet_eye(r, dt as f32, cut);
        self.film_people(r);
        self.film_props(r, &mut frame.items, &mut grains);
        self.pose_people(r, time);
        let mut stirs = Vec::new();
        if let Some(people) = &mut self.her.people {
            people.water(r, self.camera.position, &mut frame.items);
            people.grains(&mut grains);
            people.stirs(&mut stirs);
        }
        if let Some(view) = &self.her.sinking {
            view.stirs(&mut stirs);
        }
        let stirs: Vec<_> = stirs.iter().map(spray::stir).collect();
        r.set_sea_stirs(&stirs);
        self.fly(r, time, dt as f32, &mut frame.items, &mut grains);
        let day = self.film_day();
        if let Some(spray) = &mut self.her.spray {
            spray.show(r, &grains, day);
        }
        self.grains = grains;
        let posed = clock.elapsed();
        let finder = self.finder_seen();
        let overlay = self.overlay.get_or_insert_with(overlay::Overlay::new);
        let heard = match &self.intro {
            Some(intro) if intro.deafens() => overlay::Heard::default(),
            _ => overlay::Heard::of(input),
        };
        let film = self.intro.as_ref().and_then(crate::intro::Intro::plate);
        let captions = self.audio.as_ref().map_or(Vec::new(), |a| a.captions());
        let report = self.report.panel(ctx.time);
        let view = overlay::View {
            flow: self.flow.as_ref(),
            shown: self.view.game.as_ref(),
            heard: &heard,
            // A recorded run's frames come at its own clock's pace: no rate worth showing.
            fps: (!self.start.clock.framed()).then_some(self.counted.fps),
            finder: finder.as_ref(),
            debug_view: r.debug_view,
            captions: &captions,
            report: report.as_ref(),
            film: film.as_ref(),
        };
        let mut presses = Vec::new();
        self.counted.shown += 1;
        self.dev.grabs(self.counted.shown, &mut shots);
        let picture = self.photo.asked.take();
        let hud = (!self.dev.hud_off || report.is_some()) && picture.is_none();
        let report_shot = self.report.shot_due();
        let recording = self.dev.recording();
        let kept = self.intro.as_ref().is_none_or(crate::intro::Intro::kept);
        let stats = match shots.split_first() {
            _ if recording => {
                let screens = |target: &mut shoal_render::OverlayTarget| {
                    if hud {
                        presses = overlay.screens(target, &view);
                    }
                };
                // A shot in it is a still, whatever the film.
                let still = !shots.is_empty() || picture.is_some() || report_shot;
                let (w, h, px, stats) = if self.dev.draft && !still {
                    r.capture_live(&frame.items, &self.camera, &self.light, screens)
                } else {
                    r.capture_with(&frame.items, &self.camera, &self.light, screens)
                };
                for path in &shots {
                    self.dev.save_shot(path, &px, w, h);
                }
                if let Some(path) = picture {
                    self.photo.write(path, px.clone(), w, h);
                }
                if report_shot {
                    self.report.took(px.clone(), w, h);
                }
                if kept {
                    self.dev.record(px, w, h);
                }
                Some(stats)
            }
            Some((path, more)) => {
                let (w, h, px, stats) =
                    r.capture_with(&frame.items, &self.camera, &self.light, |target| {
                        if hud {
                            presses = overlay.screens(target, &view);
                        }
                    });
                for path in std::iter::once(path).chain(more) {
                    if self.dev.save_shot(path, &px, w, h) {
                        log::info!("{path}: frame {}, {stats:?}", self.counted.shown);
                    }
                }
                if report_shot {
                    self.report.took(px.clone(), w, h);
                }
                if let Some(path) = picture {
                    self.photo.write(path, px, w, h);
                }
                Some(stats)
            }
            None if picture.is_some() || report_shot => {
                let (w, h, px, stats) =
                    r.capture_with(&frame.items, &self.camera, &self.light, |target| {
                        if hud {
                            presses = overlay.screens(target, &view);
                        }
                    });
                if report_shot {
                    self.report.took(px.clone(), w, h);
                }
                if let Some(path) = picture {
                    self.photo.write(path, px, w, h);
                }
                Some(stats)
            }
            _ => r.render_with(&frame.items, &self.camera, &self.light, |target| {
                if hud {
                    presses = overlay.screens(target, &view);
                }
            }),
        };
        if std::env::var_os("PROFILE").is_some()
            && (self.counted.frames.is_multiple_of(60) || clock.elapsed().as_secs_f64() > 0.04)
        {
            let all = clock.elapsed();
            self.profile(r, &[drawn_at, heard_at, sunk_at, scened, posed, all]);
        }
        self.counted.frames += 1;
        self.counted.hud_timer += dt;
        if self.counted.hud_timer >= 1.0 {
            self.title(ctx, stats);
            self.counted.hud_timer = 0.0;
            self.counted.fps = self.counted.frames as f32;
            self.counted.frames = 0;
        }
        frame.items.clear();
        self.drawn = frame.items;
        if let (Some(audio), Some(overlay)) = (&mut self.audio, &self.overlay) {
            for &sound in &overlay.sounds {
                audio.ui(sound);
            }
        }
        self.dev.listen(dt, kept);
        for press in presses {
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.press(press));
            self.perform(ctx, effects);
        }
    }
}
