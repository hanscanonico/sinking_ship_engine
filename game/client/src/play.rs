//! The game in its window (`shoal_app::Game`): the flow's screens over her and the match.

use crate::bindings::KeyBindings;
use crate::dev::{Dev, Driven};
use crate::dressing::{outside_camera, Dressed, Her};
use crate::match_loop::{Between, MatchLoop, Ticking};
use crate::match_view::{self, MatchView};
use crate::{applied, audio, flow, menu_view, night, overlay, paints, sinking, spray};
use glam::Vec3;
use shoal_app::{Ctx, Game, Input, KeyCode};
use shoal_jobs::JobPool;
use shoal_render::{Camera, DrawItem, Lighting, OceanSettings, Renderer};
use sim::ai::bot_profile::BotProfile;
use sim::match_config::MatchConfig;
use std::sync::Arc;

/// Apart from her lamps' (`2 * lamp`), deck lamps' (from `1 << 36`) and a pocket's (`1 << 42`).
const EYE_FILL_LIGHT_ID: u64 = 1 << 44;

pub struct Start {
    /// `--play`: straight into a match, past the menu.
    pub play_now: bool,
    /// A replay, the match argued or the menu's ship, made before the window; done in `init`.
    pub first: Vec<flow::Effect>,
    /// `--frames`, `--grab`, a playtest: windowed, frames neither synced nor capped.
    pub scripted: bool,
    /// A playtest's own (`playtest-out/settings`), so a script never changes the player's.
    pub settings_folder: std::path::PathBuf,
}

#[derive(Default)]
pub struct Counted {
    pub hud_timer: f64,
    /// Frames shown in the current second.
    pub frames: u32,
    /// Frames shown in the last second.
    pub fps: f32,
    pub shown: u64,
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
    /// Lit panes, deck lights, night glow: a shot's only with `--time`, so the looks' stand.
    pub lit_shown: bool,
    /// The share of their light her mains give this frame (`drawing::dusk::mains`).
    pub mains: f32,
    /// `--time=`, over the settings'.
    pub time_argued: Option<drawing::dusk::TimeOfDay>,
    pub overlay: Option<overlay::Overlay>,
    /// The window thread's half of the match's sound.
    pub audio: Option<audio::Audio>,
    /// As the flow last asked (`Effect::BakeAhead`).
    pub ahead: Option<crate::match_loop::BakeAhead>,
    /// The sun's height this frame, degrees.
    pub sun: f32,
    /// Nudged with `[` and `]`.
    pub sky: applied::Sun,
    pub counted: Counted,
    pub flow: Option<flow::Flow>,
    pub start: Start,
    pub eye_fill: drawing::eye_fill::EyeFill,
    /// ADR 0058.
    pub dev: Dev,
    /// Taken again as the focus comes back.
    pub grab_asked: bool,
    /// Polled each frame whatever screen is up (ADR 0120).
    pub session: Option<crate::online::OnlineSession>,
    /// The online match's room's, over the settings' and `--time` until it ends.
    pub room_time: Option<drawing::dusk::TimeOfDay>,
    /// Read once, for a playtest's bot in an online seat.
    pub bot_profiles: std::collections::HashMap<String, Option<Arc<BotProfile>>>,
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

    pub fn follow(&mut self, dt: f64) {
        if let Some(camera) = self.view.follow(dt) {
            self.camera = camera;
        }
    }

    /// Pitch and yaw only: Shoal's camera has no roll.
    fn kick(&mut self, dt: f32) {
        let strength = self.flow.as_ref().map_or(1.0, |f| f.settings().view_kick);
        let offset = self.view.kick(strength, dt);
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

    /// Her fittings placed on `pool`'s threads: the renderer's, idle meanwhile (ADR 0044).
    pub fn scene(&mut self, pool: Option<&JobPool>) -> Vec<DrawItem> {
        let mut items = std::mem::take(&mut self.drawn);
        items.clear();
        let eye = self.camera.position;
        let her = &mut self.her;
        let at = self.view.placed(&self.config.ship, her.sinking.as_ref());
        let whole = !her.sinking.as_ref().is_some_and(|s| s.draws_body());
        her.worn.drawn(&at, whole, eye, &mut items, pool);
        if self.lit_shown {
            her.worn
                .lit_and_lamps(&at, &self.config.ship, self.mains, &mut items);
        }
        her.worn.swing(&at, eye, &mut items);
        if let (Some(game), Some(figures)) = (&self.view.game, &her.figures) {
            let hidden = self.view.eyes();
            if her.people.is_none() {
                items.extend(figures.items(&game.then, &game.now, self.view.alpha, hidden));
            }
        }
        items
    }

    pub fn lights(&mut self) -> Vec<shoal_render::LocalLight> {
        let her = &mut self.her;
        let at = self.view.placed(&self.config.ship, her.sinking.as_ref());
        let deck = self.lit_shown.then_some(self.mains);
        her.worn.lights(&at, &self.camera, deck)
    }

    /// Without it a room under her waterline goes black once her generator drowns.
    pub fn eye_fill(&mut self, seconds: f32) -> Option<shoal_render::LocalLight> {
        use sim::sinking::ship_power::Power;
        let Some(game) = &self.view.game else {
            self.eye_fill = drawing::eye_fill::EyeFill::default();
            return None;
        };
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        let eye = self.camera.position;
        let along = at.ship.inverse().transform_point3(eye).x;
        let local = at.piece(along).inverse().transform_point3(eye);
        let at = sim::Vec3::new(local.x as f64, local.y as f64, local.z as f64);
        let pose = &game.now.pose;
        let lit = Power::from_i32(pose.lit_at(at)).unwrap_or(Power::Main);
        let under = pose.water_height(at) > at.y;
        self.eye_fill.show(lit, seconds, under);
        self.eye_fill.on().then(|| shoal_render::LocalLight {
            id: EYE_FILL_LIGHT_ID,
            kind: shoal_render::LightKind::Point,
            position: eye,
            direction: Vec3::NEG_Y,
            color: drawing::eye_fill::COLOUR,
            intensity: shoal_render::lumens_to_candela(self.eye_fill.lumens()),
            range: drawing::eye_fill::RANGE,
            radius: 0.5,
            shadow: None,
            layers: shoal_render::LAYER_INSIDE,
        })
    }

    /// ADR 0045.
    pub fn light_rooms(&self, r: &mut Renderer) {
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        self.her.worn.light_rooms(r, &at, &self.camera);
    }

    /// ADR 0048.
    pub fn hold_the_sea(&self, r: &mut Renderer) {
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        r.set_dry_boxes(&self.her.worn.dry_boxes(&at));
        r.set_hull_afloat(self.her.worn.hull_afloat(&at));
    }

    pub fn pose_people(&mut self, r: &mut Renderer, seconds: f32) {
        let hidden = self.view.eyes();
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
        let length = drawing::dusk::length_of(&self.config.ship);
        if nudge != 0.0 {
            self.sky.nudge_by(nudge, tick, end, length);
        }
        (self.light, self.sun) = self.sky.lighting(tick, end, length);
        if let Some(flow) = &self.flow {
            applied::cut(&mut self.light, flow.settings());
        }
        self.mains = drawing::dusk::mains(self.sky.time, tick, end);
        if let Some(lamps) = &mut self.her.worn.lamps {
            lamps.set_mains(self.mains);
        }
    }

    fn ports_lit(&self) -> f32 {
        paints::ports_lit(
            self.sun,
            self.view
                .game
                .as_ref()
                .map_or(&[][..], |game| &game.now.pose.lit[..]),
        ) * self.mains
    }

    /// Ports, panes, blinds and deck lamps (ADR 0043).
    pub fn light_ports(&mut self, r: &mut Renderer) {
        let lit = self.ports_lit();
        if self.her.worn.light_ports(r, self.sun, self.mains, lit) {
            self.lit_shown = true;
        }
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
            self.her.worn.light_lamps(&game.now.pose, seconds);
        }
    }

    /// The night's exposure and her glow over the sea (ADR 0042).
    pub fn light_night(&mut self, r: &mut Renderer) {
        r.exposure = applied::exposure(self.sky.time);
        if self.sky.time != drawing::dusk::TimeOfDay::Night {
            return;
        }
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        let glow = self.her.worn.glow_line;
        let line = glow.and_then(|line| line.placed(|x| at.piece(x)));
        let lit = self.ports_lit() * glow.map_or(0.0, |line| line.share());
        night::glow(&mut self.light, line, lit);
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

    fn take_made(&mut self, ctx: &mut Ctx) {
        // A match made waits for her drawing: it is drawn from its first tick.
        if self.her.is_pending() {
            return;
        }
        let Some(made) = self.view.making.as_ref().and_then(|task| task.take()) else {
            return;
        };
        self.view.making = None;
        self.her.free_spare(ctx.renderer);
        let result = made.map(|mut game| {
            if let Some(sinking) = &self.her.sinking {
                game.sinking = Some(sinking.ticker());
            }
            // `--replay --at`: stepped there before it is heard, so no sound is owed.
            if let Some((tick, seat, _)) = self.view.replay_at.take() {
                let skipping = std::time::Instant::now();
                game.skip_to(tick, seat);
                log::info!(
                    "replay: at tick {} in seat {seat}'s eyes, stepped in {:.1} s",
                    game.now.tick,
                    skipping.elapsed().as_secs_f64()
                );
            }
            if let Some(audio) = &self.audio {
                game.hearing = audio.hearing();
            }
            if let Some(flow) = &self.flow {
                game.speak(flow.lang().clone(), flow.keys().clone());
            }
            game.recording = self.view.recording.take().map(|r| *r);
            log::info!(
                "{} made: {} seats, you at seat {}, {:.2} s since start",
                if game.is_replay() { "replay" } else { "match" },
                game.now.seats.len(),
                game.local_seat,
                crate::STARTED
                    .get()
                    .map_or(0.0, |t| t.elapsed().as_secs_f64())
            );
            // A watcher's eye flies free; a replay's is in a seat's eyes.
            self.view.free = game.local_seat < 0 && !game.is_replay();
            let _ = self.view.made_on.compare_exchange(
                0,
                self.counted.shown.max(1),
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
            );
            let steps = Arc::clone(&self.view.steps);
            let speed = match game.is_online() {
                // A server's match runs at its own pace (ADR 0118 item 6): `--speed` waits.
                true if self.view.speed != 1.0 => {
                    static SAID: std::sync::Once = std::sync::Once::new();
                    SAID.call_once(|| log::info!("online: --speed is ignored, the match is 1x"));
                    1.0
                }
                _ => self.view.speed,
            };
            self.view.ticking = Some(Ticking::start_at(game, steps, speed));
            self.view.lit = -1;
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
        if (input.pressed(KeyCode::Tab) && self.view.may_fly_free()) || !game {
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
            self.view.wish(input, look, keys);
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
            self.keep_over_sea(ctx.renderer, ctx.time as f32, dt as f32);
        }
        self.light_sky(nudge * 10.0 * dt as f32);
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
        let played = session.play(source);
        let names = shell::room_text::seat_names(flow.lang(), config.seats, seat, &begun.players);
        let correction = flow.net_rules().map_or(0.1, |n| n.correction_time);
        self.ahead = None;
        // In its host's time of day, as every member draws it; the player's own after the match.
        self.room_time = drawing::dusk::parse(Some(&begun.time));
        if let Some(time) = self.room_time {
            self.sky.time = time;
        }
        self.dress(ctx.renderer, Arc::clone(&config));
        self.light_sky(0.0);
        if let Some(audio) = &mut self.audio {
            audio.begin_match(&config, seat.max(0));
        }
        // An online match is never recorded (`MatchLoop::record`).
        self.view.recording = None;
        self.view.making = Some(MatchLoop::begin_online(played, wish, names, correction));
    }

    pub(crate) fn perform(&mut self, ctx: &mut Ctx, effects: Vec<flow::Effect>) {
        use flow::Effect;
        for effect in effects {
            match effect {
                Effect::StartMatch {
                    config,
                    local_seat,
                    session,
                    recording,
                } => {
                    // A sinking baked ahead goes on only where it is this match's.
                    if let Some(ahead) = self.ahead.take() {
                        ahead.leave_to(&config);
                    }
                    self.dress(ctx.renderer, Arc::clone(&config));
                    if let Some(audio) = &mut self.audio {
                        audio.begin_match(&config, local_seat.max(0));
                    }
                    self.view.recording = recording;
                    self.view.making = Some(MatchLoop::begin_played(
                        config,
                        Arc::clone(&self.pool),
                        local_seat,
                        session,
                        self.autopilot(),
                    ));
                }
                Effect::BakeAhead(config) => {
                    // The one before gives up as it is dropped.
                    self.ahead = None;
                    self.ahead = crate::match_loop::BakeAhead::begin(config);
                }
                Effect::WatchReplay { config, replay } => {
                    self.ahead = None;
                    self.dress(ctx.renderer, Arc::clone(&config));
                    if let Some(audio) = &mut self.audio {
                        audio.begin_match(&config, 0);
                    }
                    self.view.recording = None;
                    self.view.making = Some(MatchLoop::begin_replay(config, replay));
                }
                Effect::StopMatch => {
                    self.view.stop();
                    if let Some(audio) = &mut self.audio {
                        audio.end_match();
                    }
                    self.her.fresh_sinking(ctx.renderer, &self.config);
                    // The player's own time of day again, after a room's (only then).
                    let saved = self.flow.as_ref().map(|f| f.settings().time_of_day());
                    if let (Some(_), Some(saved)) = (self.room_time.take(), saved) {
                        self.sky.time = self.time_argued.unwrap_or(saved);
                        self.light_sky(0.0);
                    }
                }
                Effect::PauseMatch(paused) => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.pause(paused);
                    }
                }
                Effect::PaceMatch(pace) => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.set_pace(pace);
                    }
                }
                Effect::SkipMatch(skipping) => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.skip(skipping);
                    }
                }
                Effect::FinishMatch => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.finish();
                    }
                }
                Effect::HoldInput(held) => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.hold(held);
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
                    self.camera.fov_y = settings.fov_deg.to_radians();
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
                    if self.view.game.is_none() && self.view.making.is_none() {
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
                Effect::PlayOnline => {
                    self.view.stop();
                    self.play_online(ctx);
                }
                Effect::Quit => ctx.exit(),
            }
        }
    }

    /// With `PROFILE=1`.
    fn profile(&self, r: &Renderer, parts: &[std::time::Duration; 7]) {
        let [drawn_at, heard_at, lit_at, sunk_at, scened, posed, all] = *parts;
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
            "scene {:.2} ms (items {:.2}, audio {:.2}, lights {:.2}, sinking {:.2}, rest {:.2}), people {:.2} ms, render {:.2} ms (target {:.2} ms, recording {:.2} ms, its batching {:.2} ms, submitted {:.2} ms: submit {:.2}, present {:.2}; overlay and rest {:.2} ms){gpu}",
            ms(scened),
            ms(drawn_at),
            ms(heard_at - drawn_at),
            ms(lit_at - heard_at),
            ms(sunk_at - lit_at),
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

impl Game for Play {
    fn init(&mut self, ctx: &mut Ctx) {
        ctx.renderer.ocean = Some(OceanSettings::default());
        let start = std::mem::take(&mut self.start.first);
        // None for a run recorded frame by frame, whose clock is not the speakers'.
        if !crate::record::is_virtual() {
            self.audio = Some(audio::Audio::new());
        }
        // The settings first: her panes are lit for the time of day's sun as she is dressed.
        let window = !self.start.scripted;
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
    }

    fn frame(&mut self, ctx: &mut Ctx, dt: f64, _alpha: f64) {
        crate::record::set(ctx.time);
        self.sew(ctx.renderer);
        self.take_made(ctx);
        self.take_shown(ctx);
        let ending = self.view.game.as_ref().map(|g| g.now.ending.clone());
        let effects = self
            .flow
            .as_mut()
            .map_or(Vec::new(), |f| f.update(ctx.time, ending.as_ref()));
        self.perform(ctx, effects);
        self.poll_session(ctx);
        let was_free = self.view.free;
        let Driven {
            mut shots,
            injected,
            placed,
        } = self.drive(ctx, dt);
        let input = injected.as_ref().unwrap_or(ctx.input);
        self.steer(ctx, input, dt, was_free, placed);

        let clock = std::time::Instant::now();
        self.follow(dt);
        self.kick(dt as f32);
        if self.view.game.is_none() {
            // No match shown: the menu's camera drifting about the ship it offers.
            let (w, h) = ctx.renderer.size();
            self.camera = menu_view::camera(
                &self.config.ship,
                self.ship_matrix(),
                ctx.time as f32,
                self.camera.fov_y,
                w as f32 / h.max(1) as f32,
            );
        }
        if let (Some(railings), Some(paints)) = (&mut self.her.worn.railings, &self.her.worn.paints)
        {
            // Spans broken by hits, failed by her sinking or on decks collapsed.
            let seen = self.view.game.as_ref().map(|game| {
                let hp = match game.now.snapshot.get("railing_hp") {
                    Some(sim::snapshot_field::SnapValue::Amounts(hp)) => hp.as_slice(),
                    _ => &[],
                };
                (&*game.now.pose, hp)
            });
            railings.show(ctx.renderer, seen, paints);
        }
        let pool = Arc::clone(ctx.renderer.job_pool());
        let mut items = self.scene(Some(&pool));
        let drawn_at = clock.elapsed();
        let eyes = self.view.eyes();
        if let Some(audio) = &mut self.audio {
            let alpha = self.view.alpha;
            let piece = self.view.game.as_ref().map(|game| {
                move |piece| {
                    let (at, turn) = crate::view::place(&game.then, &game.now, piece, alpha);
                    crate::view::matrix(at, turn)
                }
            });
            if let Some(heard) = &audio.game {
                heard.set_listener_seat(eyes);
            }
            let piece = piece.as_ref().map(|p| p as &dyn Fn(i32) -> glam::Mat4);
            audio.on_frame(
                dt as f32,
                self.camera.position,
                self.camera.forward(),
                piece,
            );
        }
        let heard_at = clock.elapsed();
        let mut lights = self.lights();
        lights.extend(self.eye_fill(dt as f32));
        let lit_at = clock.elapsed();
        let r = &mut *ctx.renderer;
        // A cut: TAA's history and the motion start afresh rather than smear.
        let from = (self.view.game.is_some(), eyes, self.view.ghost_walks());
        if placed || self.view.seen_from != Some(from) {
            r.reset_history();
        }
        self.view.seen_from = Some(from);
        self.light_ports(r);
        self.light_night(r);
        // The sea's time set before her sinking is shown: the wreckage afloat rides it.
        r.time = ctx.time as f32;
        let mut grains = Vec::new();
        if let (Some(view), Some(game)) = (&mut self.her.sinking, &self.view.game) {
            let eye = sinking::eye(self.camera.position, self.camera.forward(), eyes);
            view.frame(
                r,
                Between {
                    then: &game.then,
                    now: &game.now,
                    alpha: self.view.alpha,
                },
                eye,
                &mut items,
                &mut lights,
                &mut grains,
            );
            let foam: Vec<_> = view.foam().iter().map(spray::foam).collect();
            r.set_foam_patches(&foam);
        }
        let sunk_at = clock.elapsed();
        self.hold_the_sea(r);
        let scened = clock.elapsed();
        r.set_lights(&lights);
        self.light_rooms(r);
        self.pose_people(r, ctx.time as f32);
        // Their wakes lie from the next frame.
        if let Some(people) = &self.her.people {
            people.grains(&mut grains);
            if let Some(view) = &mut self.her.sinking {
                view.lay_wakes(people.wakes());
            }
        }
        if let Some(spray) = &mut self.her.spray {
            spray.show(r, &grains);
        }
        let posed = clock.elapsed();
        let finder = self.finder_seen();
        let overlay = self.overlay.get_or_insert_with(overlay::Overlay::new);
        let heard = overlay::Heard::of(input);
        let view = overlay::View {
            flow: self.flow.as_ref(),
            shown: self.view.game.as_ref(),
            heard: &heard,
            // A recorded run's frames come at its own clock's pace: no rate worth showing.
            fps: (!crate::record::is_virtual()).then_some(self.counted.fps),
            finder: finder.as_ref(),
        };
        let mut presses = Vec::new();
        self.counted.shown += 1;
        self.dev.grabs(self.counted.shown, &mut shots);
        let hud = !self.dev.hud_off;
        let recording = self.dev.recording();
        let stats = match shots.split_first() {
            _ if recording => {
                let (w, h, px, stats) =
                    r.capture_with(&items, &self.camera, &self.light, |target| {
                        if hud {
                            presses = overlay.screens(target, &view);
                        }
                    });
                for path in &shots {
                    let saved =
                        image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8);
                    if let Err(e) = saved {
                        log::error!("{path}: {e}");
                    }
                }
                self.dev.record(px, w, h);
                Some(stats)
            }
            Some((path, more)) => {
                let (w, h, px, stats) =
                    r.capture_with(&items, &self.camera, &self.light, |target| {
                        if hud {
                            presses = overlay.screens(target, &view);
                        }
                    });
                for path in std::iter::once(path).chain(more) {
                    if let Some(dir) = std::path::Path::new(path).parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    match image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8) {
                        Ok(()) => log::info!("{path}: frame {}, {stats:?}", self.counted.shown),
                        Err(e) => log::error!("{path}: {e}"),
                    }
                }
                Some(stats)
            }
            _ => r.render_with(&items, &self.camera, &self.light, |target| {
                if hud {
                    presses = overlay.screens(target, &view);
                }
            }),
        };
        if std::env::var_os("PROFILE").is_some()
            && (self.counted.frames.is_multiple_of(60) || clock.elapsed().as_secs_f64() > 0.04)
        {
            let all = clock.elapsed();
            self.profile(
                r,
                &[drawn_at, heard_at, lit_at, sunk_at, scened, posed, all],
            );
        }
        self.counted.frames += 1;
        self.counted.hud_timer += dt;
        if self.counted.hud_timer >= 1.0 {
            self.title(ctx, stats);
            self.counted.hud_timer = 0.0;
            self.counted.fps = self.counted.frames as f32;
            self.counted.frames = 0;
        }
        items.clear();
        self.drawn = items;
        if let (Some(audio), Some(overlay)) = (&mut self.audio, &self.overlay) {
            for &sound in &overlay.sounds {
                audio.ui(sound);
            }
        }
        for press in presses {
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.press(press));
            self.perform(ctx, effects);
        }
    }
}
