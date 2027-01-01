//! What the flow asks of the window, and the matches and ships that come of it.

use super::Play;
use crate::dressing::{outside_camera, Dressed};
use crate::intro::Intro;
use crate::match_loop::Ticking;
use crate::match_order::{self, Order};
use crate::match_start::{self, Hookup, MatchStart};
use crate::wish::{LocalInputSource, Wish};
use crate::{applied, audio, flow};
use shell::online_link::OnlineLink;
use shoal_app::Ctx;
use shoal_render::{OceanSettings, Renderer};
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

impl Play {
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
                Effect::StopMatch => self.stop_match(ctx),
                Effect::Control(control) => {
                    if let Some(ticking) = &self.view.ticking {
                        ticking.control(control);
                    }
                }
                Effect::GrabCursor(grab) => {
                    self.grab_asked = grab;
                    ctx.grab_cursor(self.grabs());
                }
                Effect::ApplySettings { window } => self.apply_settings(ctx, window),
                Effect::ShowShip(config) => {
                    // Behind the menu only: a match made or being made keeps its own.
                    if self.view.game.is_none() && self.view.starting.is_none() {
                        self.dress(ctx.renderer, config);
                    }
                }
                Effect::Connect(link) => self.dial(ctx, link),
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

    /// The flow is asked, and what it asks back done.
    pub(crate) fn ask_flow(
        &mut self,
        ctx: &mut Ctx,
        ask: impl FnOnce(&mut flow::Flow) -> Vec<flow::Effect>,
    ) {
        let effects = self.flow.as_mut().map_or(Vec::new(), ask);
        self.perform(ctx, effects);
    }

    fn stop_match(&mut self, ctx: &mut Ctx) {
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

    /// `window`: its mode too.
    fn apply_settings(&mut self, ctx: &mut Ctx, window: bool) {
        let Some(settings) = self.flow.as_ref().map(|f| f.settings().clone()) else {
            return;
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

    fn dial(&mut self, ctx: &mut Ctx, link: OnlineLink) {
        let Some(flow) = &self.flow else {
            return;
        };
        // The flow asks no Connect without net rules (the Online screen says so).
        let Some(net_rules) = flow.net_rules().cloned() else {
            return;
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

    /// Dressed, heard, and the match made for it (`match_start`).
    fn start(&mut self, ctx: &mut Ctx, order: Order) {
        self.view.latch = Default::default();
        // A sinking baked ahead goes on only where it is this match's.
        if let Some(ahead) = self.ahead.take() {
            ahead.leave_to(order.config());
        }
        // A replay sought is drawn and heard where it was until it is at its moment.
        if !self.seeking() {
            let config = Arc::clone(order.config());
            self.dress(ctx.renderer, Arc::clone(&config));
            if let Some(audio) = &mut self.audio {
                audio.begin_match(&config, order.local_seat());
            }
        }
        let by_bot = self.autopilot();
        self.view.starting = Some(MatchStart::begin(order, &self.pool, by_bot));
    }

    fn seeking(&self) -> bool {
        self.flow.as_ref().is_some_and(flow::Flow::seeking)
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
        let wish = Arc::new(Mutex::new(Wish::default()));
        let source = if seat < 0 {
            None
        } else if autopilot {
            // Each tier's profile read once, the first time a bot plays it.
            let root = flow.data_root().to_string_lossy().into_owned();
            let tier = &config.bot_tier;
            let read = || BotProfile::for_tier(&root, tier).ok().flatten();
            let profile = self.bot_profiles.entry(tier.clone());
            let profile = profile.or_insert_with(|| read().map(Arc::new)).clone();
            profile.map(|profile| -> Box<dyn InputSource> {
                let config = Arc::clone(&config);
                Box::new(BotInputSource::new(seat, profile, config, None))
            })
        } else {
            let keys = LocalInputSource::new(seat, Arc::clone(&wish));
            Some(Box::new(keys) as Box<dyn InputSource>)
        };
        let online = match_order::Online {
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

    /// This game's data does not read: the Online screen says the server was not reached.
    fn cannot_dial(&mut self, ctx: &mut Ctx, why: &str) {
        log::warn!("online: no session: {why}");
        let shown = crate::online::SessionShown::ended(crate::online::Note::NoConnection);
        self.ask_flow(ctx, |flow| flow.session(&shown));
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

    pub(super) fn sew(&mut self, r: &mut Renderer) {
        let drawn = self.counted.shown > 1;
        let unmoving = self.intro.as_ref().map_or(drawn, Intro::card_stands);
        if let Some(config) = self.her.sew(r, unmoving) {
            self.wear(config);
        }
    }

    pub(super) fn take_made(&mut self, ctx: &mut Ctx) {
        // A match made waits for her drawing: it is drawn from its first tick.
        if self.her.is_pending() {
            return;
        }
        // A replay made again at another moment keeps its eye as it flew.
        let seeking = self.seeking();
        let Some(starting) = &mut self.view.starting else {
            return;
        };
        if let Some(sinking) = &mut self.her.sinking {
            sinking.show.scene.framed = self.start.clock.framed();
        }
        let (her, audio, flow) = (&self.her, &self.audio, &self.flow);
        let hookup = || Hookup {
            sinking: her.sinking.as_ref().map(|sinking| {
                if seeking {
                    sinking.show.ticker_aside()
                } else {
                    sinking.ticker()
                }
            }),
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
        let result = made.map(|mut made| {
            if seeking {
                if let (Some(hers), Some(ticker)) = (&mut self.her.sinking, &made.game.sinking) {
                    hers.show.follow(ticker);
                }
                if let Some(audio) = &mut self.audio {
                    audio.begin_match(&self.config, made.game.local_seat);
                    made.game.hearing = audio.hearing();
                }
            } else {
                self.view.begin(made.eye_free());
                if self.view.game.is_some() {
                    // Not where the eye was left in the match before.
                    self.camera = outside_camera(&self.config.ship);
                }
            }
            let _ = self.view.made_on.compare_exchange(
                0,
                self.counted.shown.max(1),
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
            self.view.ticking = Some(made.start(Arc::clone(&self.start.clock)));
            self.view.lit = -1;
            if self.start.clock.framed() {
                self.counted.loading = ctx.time;
            }
        });
        self.ask_flow(ctx, |flow| flow.made(result));
    }

    pub(super) fn take_shown(&mut self, ctx: &mut Ctx) {
        if let Some(failed) = self.view.ticking.as_ref().and_then(Ticking::failed) {
            // The match thread died: back to the menu, which says so.
            self.view.ticking = None;
            self.ask_flow(ctx, |flow| flow.failed(&failed));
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

    pub(super) fn poll_session(&mut self, ctx: &mut Ctx) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.poll((ctx.time * 1e3) as i64);
        let shown = session.shown();
        self.ask_flow(ctx, |flow| flow.session(&shown));
    }
}
