//! A frame of the window: what came since the last, the eye, the scene, its picture.

use super::Play;
use crate::dev::Driven;
use crate::flow::Flow;
use crate::her_frame::{self, HerFrame, Moment};
use crate::intro::Intro;
use crate::seen::Between;
use crate::{overlay, sinking, spray};
use drawing::sprites::Sprite;
use shoal_app::{Ctx, Input};
use shoal_os::time::{Duration, Instant};
use shoal_render::{FrameStats, LocalLight, OverlayTarget, Renderer};
use std::sync::Arc;

/// A frame's parts timed, for `PROFILE=1`.
struct Laps {
    began: Instant,
    last: Instant,
    her: Duration,
    audio: Duration,
    sinking: Duration,
    applied: Duration,
    people: Duration,
}

impl Laps {
    fn begin() -> Laps {
        let now = Instant::now();
        Laps {
            began: now,
            last: now,
            her: Duration::ZERO,
            audio: Duration::ZERO,
            sinking: Duration::ZERO,
            applied: Duration::ZERO,
            people: Duration::ZERO,
        }
    }

    /// Since the last lap.
    fn lap(&mut self) -> Duration {
        let last = std::mem::replace(&mut self.last, Instant::now());
        self.last - last
    }
}

impl Play {
    pub(super) fn show_frame(&mut self, ctx: &mut Ctx, dt: f64) {
        self.dev.frame_at(ctx.time);
        self.sew(ctx.renderer);
        self.take_made(ctx);
        self.roll(ctx);
        self.take_shown(ctx);
        self.film_gape();
        let ending = self.view.game.as_ref().map(|g| g.now.ending.clone());
        let night = self.sky.time == drawing::dusk::TimeOfDay::Night;
        let time = ctx.time;
        self.ask_flow(ctx, |flow| {
            flow.at_night(night);
            flow.update(time, ending.as_ref())
        });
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
        if self.flow.as_ref().is_none_or(Flow::goes_on) {
            ctx.keep_screen_on();
        }
        if input.pad.lost() {
            self.ask_flow(ctx, |flow| flow.pad_lost());
        }
        if self.filming() {
            self.view.free = true;
            self.light_sky(0.0);
            self.film_light();
        } else {
            self.steer(ctx, input, dt, was_free, placed);
        }
        self.show_buffers(ctx);

        let mut laps = Laps::begin();
        self.place_eye(ctx, input, dt);
        self.float(ctx, dt as f32);
        if self.skips_ahead(&shots) {
            self.skip(ctx.renderer, dt);
            return;
        }
        let mut frame = self.scene(ctx.renderer, dt, placed, &mut laps);
        self.counted.shown += 1;
        self.dev.grabs(self.counted.shown, &mut shots);
        let (presses, stats) = self.picture(ctx, &frame, &shots, input);
        self.profile(ctx.renderer, &mut laps);
        self.count(ctx, dt, stats);
        frame.items.clear();
        self.drawn = frame.items;
        if let (Some(audio), Some(overlay)) = (&mut self.audio, &self.overlay) {
            for &sound in &overlay.sounds {
                audio.ui(sound);
            }
        }
        self.dev.listen(dt, self.kept());
        for press in presses {
            self.ask_flow(ctx, |flow| flow.press(press));
        }
    }

    /// A studio's frames between those asked for are not kept.
    fn kept(&self) -> bool {
        self.intro.as_ref().is_none_or(Intro::kept)
    }

    /// The sea's time set, then what floats on it placed: a film's boats, the wreckage.
    fn float(&mut self, ctx: &mut Ctx, dt: f32) {
        let r = &mut *ctx.renderer;
        r.time = self.counted.drawn(ctx.time);
        self.make_way(r);
        self.bear(r, r.time, dt);
        self.film_eye(r);
        let left_out = self.film_leaves_out();
        self.her.worn.bell_left_out = left_out.bell;
        let now = self.view.game.as_ref().map(|game| &game.now);
        let cuts = match (&mut self.her.sinking, now) {
            (Some(view), Some(now)) => {
                view.left_out = left_out;
                view.cuts(now)
            }
            _ => Vec::new(),
        };
        self.her.worn.break_railings(r, now, cuts);
        if let (Some(view), Some(_)) = (&mut self.her.sinking, &self.view.game) {
            view.take_plan(r);
        }
    }

    /// Unseen: only what is made off the frame is taken in, so it is there once she is drawn.
    fn skip(&mut self, r: &mut Renderer, dt: f64) {
        if let Some(view) = &mut self.her.sinking {
            view.take_made(r);
        }
        self.hear(dt);
        self.dev.listen(dt, true);
        self.dev.skipped = true;
    }

    /// Everything drawn but the overlay, given to the renderer or in the frame.
    fn scene(&mut self, r: &mut Renderer, dt: f64, placed: bool, laps: &mut Laps) -> HerFrame {
        let seconds = dt as f32;
        let skipped = std::mem::take(&mut self.dev.skipped);
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        self.her.worn.bow_walls(r, &at.bursting());
        let pool = Arc::clone(r.job_pool());
        let mut frame = self.her_frame(Moment::Window(seconds), Some(&pool));
        laps.her = laps.lap();
        self.hear(dt);
        laps.audio = laps.lap();
        let cut = self.cut(r, placed, skipped);
        self.expose(r);
        self.film_glass(r, seconds);
        let mut grains = std::mem::take(&mut self.grains);
        grains.clear();
        let sunk = self.sink(r, seconds, &mut frame, &mut grains);
        laps.sinking = laps.lap();
        her_frame::apply(r, &frame, &sunk, &mut self.light);
        self.film_glow();
        laps.applied = laps.lap();
        self.wet_eye(r, seconds, cut);
        self.people(r, seconds, &mut frame, &mut grains);
        self.grains = grains;
        laps.people = laps.lap();
        frame
    }

    /// Whether another eye sees: TAA's history and the motion start afresh rather than smear.
    fn cut(&mut self, r: &mut Renderer, placed: bool, skipped: bool) -> bool {
        let from = (
            self.view.game.is_some(),
            self.view.eyes(),
            self.view.ghost_walks(),
        );
        let filmed = self.intro.as_ref().is_some_and(|intro| intro.cut);
        let cut = placed || filmed || skipped || self.view.seen_from != Some(from);
        if filmed || skipped {
            r.cut();
        } else if cut {
            r.reset_history();
        }
        self.view.seen_from = Some(from);
        cut
    }

    /// Her sinking and its water; the lights it gives.
    fn sink(
        &mut self,
        r: &mut Renderer,
        dt: f32,
        frame: &mut HerFrame,
        grains: &mut Vec<Sprite>,
    ) -> Vec<LocalLight> {
        let (mut lights, mut foam) = (Vec::new(), Vec::new());
        let (gushes, told) = (self.film_gushes(), self.film_floods());
        if let (Some(view), Some(game)) = (&mut self.her.sinking, &self.view.game) {
            let camera = &self.camera;
            let eye = sinking::eye(camera.position, camera.forward(), self.view.eyes());
            let scene = &mut view.show.scene;
            scene.water.told = told;
            scene.ran_on = if game.now.ending.over {
                scene.ran_on + f64::from(dt)
            } else {
                0.0
            };
            for (cue, on) in &gushes {
                view.show.scene.throw(cue, *on, camera.position);
            }
            let between = Between {
                then: &game.then,
                now: &game.now,
                alpha: self.view.alpha,
            };
            view.frame(r, between, eye, &mut frame.items, &mut lights, grains);
            foam.extend(view.foam().iter().map(spray::foam));
        }
        self.film_wake(r, frame, &mut foam, grains);
        r.set_foam_patches(&foam);
        self.film_lamps(&mut lights);
        lights
    }

    /// The people, a film's props, the gulls, and what they all stir up and throw.
    fn people(
        &mut self,
        r: &mut Renderer,
        dt: f32,
        frame: &mut HerFrame,
        grains: &mut Vec<Sprite>,
    ) {
        self.film_people(r);
        self.film_props(r, &mut frame.items, grains);
        self.pose_people(r, r.time);
        let mut stirs = Vec::new();
        if let Some(people) = &mut self.her.people {
            people.water(r, self.camera.position, &mut frame.items);
            people.grains(grains);
            people.stirs(&mut stirs);
        }
        if let Some(view) = &self.her.sinking {
            view.stirs(&mut stirs);
        }
        let stirs: Vec<_> = stirs.iter().map(spray::stir).collect();
        r.set_sea_stirs(&stirs);
        self.fly(r, r.time, dt, &mut frame.items, grains);
        let day = self.film_day();
        if let Some(spray) = &mut self.her.spray {
            spray.show(r, grains, day);
        }
    }

    /// The scene with the overlay over it, to the window or kept as asked; what was pressed on it.
    fn picture(
        &mut self,
        ctx: &mut Ctx,
        frame: &HerFrame,
        shots: &[String],
        input: &Input,
    ) -> (Vec<crate::flow::Press>, Option<FrameStats>) {
        if let (Some(why), Some(flow)) = (self.photo.lost(), &mut self.flow) {
            flow.photo_lost(why);
        }
        let r = &mut *ctx.renderer;
        let finder = self.finder_seen();
        let overlay = self.overlay.get_or_insert_with(overlay::Overlay::new);
        let heard = match &self.intro {
            Some(intro) if intro.deafens() => overlay::Heard::default(),
            _ => overlay::Heard::of(input),
        };
        let film = self.intro.as_ref().and_then(Intro::plate);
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
        let photo = self.photo.asked.take();
        let hud = (!self.dev.hud_off || report.is_some()) && photo.is_none();
        let mut presses = Vec::new();
        let screens = |target: &mut OverlayTarget| {
            if hud {
                presses = overlay.screens(target, &view);
            }
        };
        let reported = self.report.shot_due();
        #[cfg(target_family = "wasm")]
        let (photo, reported) = {
            if let Some(name) = photo.as_ref().and_then(|path| path.file_name()) {
                shoal_app::web::photo(&name.to_string_lossy());
            }
            if reported {
                self.report.took_none();
            }
            (None::<std::path::PathBuf>, false)
        };
        let still = !shots.is_empty() || photo.is_some() || reported;
        let recording = self.dev.recording();
        let (items, camera, light) = (&frame.items, &self.camera, &self.light);
        if !still && !recording {
            let stats = r.render_with(items, camera, light, screens);
            return (presses, stats);
        }
        #[cfg(feature = "dev")]
        self.dev.shoot_sets(r, items, (camera, light), shots);
        // A shot in a recorded draft is a still, whatever the film.
        let (w, h, px, stats) = if self.dev.draft && !still {
            r.capture_live(items, camera, light, screens)
        } else {
            r.capture_with(items, camera, light, screens)
        };
        for path in shots {
            if self.dev.save_shot(path, &px, w, h) {
                log::info!("{path}: frame {}, {stats:?}", self.counted.shown);
            }
        }
        if let Some(path) = photo {
            self.photo.write(path, px.clone(), w, h);
        }
        if reported {
            self.report.took(px.clone(), w, h);
        }
        if recording && self.kept() {
            self.dev.record(px, w, h);
        }
        (presses, Some(stats))
    }

    fn count(&mut self, ctx: &mut Ctx, dt: f64, stats: Option<FrameStats>) {
        self.counted.frames += 1;
        self.counted.hud_timer += dt;
        if self.counted.hud_timer >= 1.0 {
            self.title(ctx, stats);
            self.counted.hud_timer = 0.0;
            self.counted.fps = self.counted.frames as f32;
            self.counted.frames = 0;
        }
    }

    fn hear(&mut self, dt: f64) {
        let eyes = self.view.eyes();
        let under = self.eye_piece();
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
            heard.under = under;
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

    /// With `PROFILE=1`: once in 60 frames, and each over 40 ms.
    fn profile(&self, r: &Renderer, laps: &mut Laps) {
        if std::env::var_os("PROFILE").is_none() {
            return;
        }
        let slow = laps.began.elapsed().as_secs_f64() > 0.04;
        if !slow && !self.counted.frames.is_multiple_of(60) {
            return;
        }
        // ADR 0050: waiting on the target is the GPU (or swap chain) behind; the rest the CPU's.
        let render = laps.lap();
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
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
            ms(laps.her + laps.audio + laps.sinking + laps.applied),
            ms(laps.her),
            ms(laps.audio),
            ms(laps.sinking),
            ms(laps.applied),
            ms(laps.people),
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
