//! The intro (ADR 0344): a reel of shots of her sinking before the menu, skipped by any key.

pub mod plate;
pub mod reel;
pub mod take;

use crate::flow::{Flow, Press};
use crate::match_loop::Control;
use crate::match_start::{Hookup, MatchStart, Order};
use crate::play::Play;
use drawing::dusk::TimeOfDay;
use glam::{Mat4, Vec3};
use plate::{Line, Plate};
use reel::{How, On, Reel, Shot};
use shoal_app::Ctx;
use shoal_jobs::JobPool;
use shoal_render::{kelvin, LightKind, LocalLight, LAYER_INSIDE, LAYER_OPEN_AIR};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::ticks::Ticks;
use std::collections::VecDeque;
use std::sync::Arc;
use take::Staged;

/// Matches made ahead of their shots, the next cut's among them.
const AHEAD: usize = 2;
/// Seconds the black takes to lift off the menu.
const LIFTS: f64 = 1.1;
/// Seconds her berg and her torn body are waited for under the card, at most.
const PATIENCE: f64 = 25.0;
/// Seconds after the blow by which she holds water to be drawn.
const HOLDS_WATER: f64 = 10.0;
/// A frame longer than this moves the card and the black by this much only.
const LONGEST_FRAME: f64 = 0.1;

pub struct Film {
    pub reel: Reel,
    pub config: Arc<MatchConfig>,
}

impl Film {
    pub fn load(flow: &Flow) -> Result<Film, String> {
        let reel = Reel::load()?;
        let mut choices = MatchChoices::new().with_seed(&reel.seed.to_string());
        choices.ship.clone_from(&reel.ship);
        choices.watch = true;
        let config = flow.struck_config(&choices, reel.struck)?;
        if reel.seats() > config.seats as usize {
            return Err(format!("a cast of {} for {}", reel.seats(), config.seats));
        }
        Ok(Film { reel, config })
    }

    fn take(&self, shot: usize, pool: &Arc<JobPool>) -> MatchStart {
        let order = Order::Staged {
            config: Arc::clone(&self.config),
            staged: Staged::of(&self.reel.shots[shot]),
        };
        MatchStart::begin(order, pool, false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The card on black; a shot with water in her run once under it, for her drawing to be made.
    Opening {
        warming: bool,
    },
    Shot(usize),
    /// Over or skipped: the black let off the menu.
    Lifting,
    Done,
}

/// What the window does for a frame of it.
enum Turn {
    Rolls,
    /// Another match in the one shown's place; unheard while it only warms.
    Cut {
        take: MatchStart,
        heard: bool,
    },
    Pace(f64),
    Over,
}

pub struct Intro {
    film: Film,
    pool: Arc<JobPool>,
    stage: Stage,
    /// Into the stage; a shot's by the tick shown, so what shakes the eye is what is seen.
    seconds: f64,
    /// Up to which the shot's sounds were made.
    sounded: f64,
    /// The tick its shot opened at.
    from: f64,
    takes: VecDeque<(usize, MatchStart)>,
    /// The first shot no match was begun for.
    next: usize,
    /// The cut due waits for its match, on black.
    late: bool,
    /// On the frame a shot opens.
    pub cut: bool,
}

impl Intro {
    pub fn begin(film: Film, pool: &Arc<JobPool>) -> Intro {
        // Alone: it bakes her sinking, which one thread at a time may ask for.
        let warms = film.reel.warms();
        let takes = VecDeque::from([(warms, film.take(warms, pool))]);
        Intro {
            film,
            pool: Arc::clone(pool),
            stage: Stage::Opening { warming: false },
            seconds: 0.0,
            sounded: 0.0,
            from: 0.0,
            takes,
            next: 1,
            late: false,
            cut: false,
        }
    }

    fn shot(&self) -> Option<&Shot> {
        match self.stage {
            Stage::Opening { warming: true } => self.film.reel.shots.get(self.film.reel.warms()),
            Stage::Shot(shot) => self.film.reel.shots.get(shot),
            _ => None,
        }
    }

    /// The window is the film's, not the menu's.
    pub fn rolls(&self) -> bool {
        matches!(self.stage, Stage::Opening { .. } | Stage::Shot(_))
    }

    fn loads(&self) -> bool {
        matches!(self.stage, Stage::Opening { .. })
    }

    /// The menu under it takes no key yet: the one that skipped the film presses nothing.
    pub fn deafens(&self) -> bool {
        self.stage == Stage::Lifting && self.black() > 0.5
    }

    pub fn over(&mut self) {
        if self.rolls() {
            self.takes.clear();
            self.put(Stage::Lifting);
        }
    }

    fn put(&mut self, stage: Stage) {
        self.stage = stage;
        (self.seconds, self.sounded, self.late) = (0.0, 0.0, false);
    }

    /// `made`: her drawing for the menu or the film; `held`: what of her sinking's is not.
    fn step(&mut self, dt: f64, made: bool, held: Option<&str>) -> Turn {
        self.cut = false;
        let dt = dt.min(LONGEST_FRAME);
        match self.stage {
            Stage::Opening { warming: false } => {
                self.seconds += dt;
                if made && self.takes.front().is_some_and(|(_, take)| take.is_made()) {
                    self.stage = Stage::Opening { warming: true };
                    if let Some((_, take)) = self.takes.pop_front() {
                        self.takes.push_back((0, self.film.take(0, &self.pool)));
                        return Turn::Cut { take, heard: false };
                    }
                }
                Turn::Rolls
            }
            Stage::Opening { warming: true } => {
                self.begin_takes();
                self.seconds += dt;
                let read = self.seconds >= self.film.reel.card.seconds;
                if read && (held.is_none() || self.seconds > PATIENCE) {
                    if let Some(what) = held {
                        log::warn!("intro: begun without {what}, not made in {PATIENCE} s");
                    }
                    log::info!("intro: its card up {:.1} s", self.seconds);
                    self.open(0)
                } else {
                    Turn::Rolls
                }
            }
            Stage::Shot(shot) => {
                self.begin_takes();
                if self.seconds < self.film.reel.shots[shot].seconds {
                    Turn::Rolls
                } else if shot + 1 == self.film.reel.shots.len() {
                    Turn::Over
                } else {
                    self.open(shot + 1)
                }
            }
            Stage::Lifting => {
                if made {
                    self.seconds += dt;
                }
                if self.seconds >= LIFTS {
                    self.stage = Stage::Done;
                }
                Turn::Rolls
            }
            Stage::Done => Turn::Rolls,
        }
    }

    fn opens(&self, shot: usize) -> f64 {
        f64::from(Staged::of(&self.film.reel.shots[shot]).opens)
    }

    fn begin_takes(&mut self) {
        while self.takes.len() < AHEAD && self.next < self.film.reel.shots.len() {
            if self.film.reel.shots[self.next].at.is_some() {
                let take = self.film.take(self.next, &self.pool);
                self.takes.push_back((self.next, take));
            }
            self.next += 1;
        }
    }

    fn open(&mut self, shot: usize) -> Turn {
        let opened = &self.film.reel.shots[shot];
        if opened.at.is_none() {
            let before = &self.film.reel.shots[shot - 1];
            self.from += before.seconds * before.pace * f64::from(Ticks::RATE);
            let pace = opened.pace;
            self.put(Stage::Shot(shot));
            self.cut = true;
            return Turn::Pace(pace);
        }
        let made = |(at, take): &mut (usize, MatchStart)| *at == shot && take.is_made();
        match self.takes.pop_front_if(made) {
            Some((_, take)) => {
                self.from = self.opens(shot);
                self.put(Stage::Shot(shot));
                self.cut = true;
                Turn::Cut { take, heard: true }
            }
            None => {
                self.late = true;
                Turn::Rolls
            }
        }
    }

    /// The tick on screen, once a frame: where in its shot it stands.
    fn at(&mut self, tick: f64) {
        if let Stage::Shot(shot) = self.stage {
            let pace = self.film.reel.shots[shot].pace;
            self.seconds = (tick - self.from) / (f64::from(Ticks::RATE) * pace);
        }
    }

    fn black(&self) -> f32 {
        match self.stage {
            Stage::Opening { .. } => 1.0,
            // The frame of a cut is exposed for the shot before it.
            Stage::Shot(_) if self.late || self.cut => 1.0,
            Stage::Shot(shot) => self.film.reel.shots[shot].black(self.seconds),
            Stage::Lifting => 1.0 - (self.seconds / LIFTS).clamp(0.0, 1.0) as f32,
            Stage::Done => 0.0,
        }
    }

    /// Over everything the window draws; none once the menu stands clear.
    pub fn plate(&self) -> Option<Plate> {
        if self.stage == Stage::Done {
            return None;
        }
        let eased = |seconds: f64, over: f64| (seconds / over).clamp(0.0, 1.0) as f32;
        let mut lines = Vec::new();
        let card = &self.film.reel.card;
        let card_shows = match self.stage {
            Stage::Opening { .. } => eased(self.seconds - 0.3, 0.9),
            Stage::Shot(0) => 1.0 - eased(self.seconds, 1.0),
            _ => 0.0,
        };
        if card_shows > 0.0 {
            lines.push(Line {
                words: card.words.clone(),
                under: card.under.clone(),
                how: How::Card,
                shows: card_shows,
                since: self.seconds as f32,
            });
        }
        if let Stage::Shot(shot) = self.stage {
            for (said, since, left) in self.film.reel.shots[shot].said(self.seconds) {
                let faded = match said.how {
                    How::Card => (since / 0.6).min(left / 0.6),
                    // A shout is there at once.
                    How::Shout => (since / 0.07).min(left / 0.5),
                };
                lines.push(Line {
                    words: said.words.clone(),
                    under: said.under.clone(),
                    how: said.how,
                    shows: faded.clamp(0.0, 1.0),
                    since,
                });
            }
        }
        Some(Plate {
            black: self.black(),
            barred: self.rolls(),
            lines,
            hint: if self.rolls() { 1.0 } else { 0.0 },
        })
    }
}

impl Play {
    pub fn play_intro(&mut self, ctx: &mut Ctx, film: Film) {
        // Hers was a clear night, whatever the settings have; `Effect::StopMatch` puts theirs back.
        self.room_time = Some(TimeOfDay::Night);
        self.sky.time = TimeOfDay::Night;
        self.light_sky(0.0);
        self.dress(ctx.renderer, Arc::clone(&film.config));
        if let Some(audio) = &mut self.audio {
            audio.begin_match(&film.config, 0);
            audio.direct(Some(0.0));
        }
        self.intro = Some(Intro::begin(film, &self.pool));
    }

    pub fn filming(&self) -> bool {
        self.intro.as_ref().is_some_and(Intro::rolls)
    }

    /// The film's own step, before the match shown is read.
    pub fn roll(&mut self, ctx: &mut Ctx, dt: f64) {
        let Some(intro) = &mut self.intro else {
            return;
        };
        let sinking = self.her.sinking.as_ref();
        let held = sinking.and_then(|view| match view.show.track() {
            Some(_) => view.held_by(),
            None => Some("her plan"),
        });
        match intro.step(dt, !self.her.is_pending(), held) {
            Turn::Rolls if self.start.clock.framed() && intro.loads() => {
                // A film's frames outrun what is loaded: its card is held in real time.
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            Turn::Rolls => {}
            Turn::Cut { take, heard } => self.cut_to(ctx, take, heard),
            Turn::Pace(pace) => {
                if let Some(ticking) = &self.view.ticking {
                    ticking.control(Control::Pace(pace));
                }
                self.direct();
            }
            Turn::Over => {
                let effects =
                    (self.flow.as_mut()).map_or(Vec::new(), |f| f.press(Press::SkipIntro));
                self.perform(ctx, effects);
            }
        }
        if self.intro.as_ref().is_some_and(|i| i.stage == Stage::Done) {
            self.intro = None;
        }
    }

    fn cut_to(&mut self, ctx: &mut Ctx, mut take: MatchStart, heard: bool) {
        let config = Arc::clone(&self.config);
        if let Some(sinking) = &mut self.her.sinking {
            sinking.show.scene.framed = self.start.clock.framed();
        }
        if let Some(audio) = &mut self.audio {
            audio.begin_match(&config, 0);
        }
        let (her, audio, start, view) = (&self.her, &self.audio, &self.start, &self.view);
        let made = take.poll(|| Hookup {
            sinking: her
                .sinking
                .as_ref()
                .map(crate::sinking::SinkingView::ticker),
            hearing: (audio.as_ref().filter(|_| heard)).and_then(crate::audio::Audio::hearing),
            words: None,
            speed: start.speed,
            steps: Arc::clone(&view.steps),
        });
        match made {
            Some(Ok(made)) => {
                let ticking = made.start(Arc::clone(&self.start.clock));
                let shot = self.intro.as_ref().and_then(Intro::shot);
                ticking.control(Control::Pace(shot.map_or(1.0, |shot| shot.pace)));
                self.view.ticking = Some(ticking);
                self.view.free = true;
                self.view.lit = -1;
                self.direct();
            }
            Some(Err(why)) => {
                log::error!("the intro ends early, a shot's match failed: {why}");
                let effects =
                    (self.flow.as_mut()).map_or(Vec::new(), |f| f.press(Press::SkipIntro));
                self.perform(ctx, effects);
            }
            None => {}
        }
    }

    fn direct(&mut self) {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        if let (Some(audio), Some(shot)) = (&mut self.audio, shot) {
            audio.direct(Some(shot.tension));
        }
    }

    pub fn film_lamps(&self, out: &mut Vec<LocalLight>) {
        let Some(shot) = self.intro.as_ref().and_then(Intro::shot) else {
            return;
        };
        let her = self.ship_matrix();
        out.extend(
            shot.lamps
                .iter()
                .enumerate()
                .map(|(index, lamp)| LocalLight {
                    id: crate::her_lights::ids::film(index),
                    kind: LightKind::Point,
                    position: placed(shot.on, lamp.at, her),
                    direction: Vec3::NEG_Y,
                    color: kelvin(lamp.kelvin),
                    intensity: lamp.candela,
                    range: lamp.range,
                    radius: 0.3,
                    shadow: None,
                    layers: LAYER_INSIDE | LAYER_OPEN_AIR,
                    bounces: false,
                }),
        );
    }

    /// The shot's eye in the seat's or the menu's place, and its sounds as they come due.
    pub fn film_eye(&mut self) {
        let her = self.ship_matrix();
        let felt = self.view_kick();
        let Some(intro) = &mut self.intro else {
            return;
        };
        if let Some(game) = &self.view.game {
            let (then, now) = (f64::from(game.then.tick), f64::from(game.now.tick));
            intro.at(then + (now - then) * self.view.alpha);
        }
        let Some(shot) = intro.shot() else {
            return;
        };
        let warming = intro.loads();
        let seconds = if warming { 0.0 } else { intro.seconds };
        self.camera = shot.camera(seconds, her, felt);
        if warming {
            return;
        }
        let due = shot
            .sounds
            .iter()
            .filter(|sound| (intro.sounded..seconds).contains(&sound.at));
        if let Some(audio) = &mut self.audio {
            for sound in due {
                audio.film(&sound.sound, sound.from.map(|at| placed(shot.on, at, her)));
            }
        }
        intro.sounded = intro.sounded.max(seconds);
    }
}

impl Reel {
    fn warms(&self) -> usize {
        let holds = self.struck + HOLDS_WATER;
        (self.shots.iter())
            .position(|shot| shot.at.is_some_and(|at| at >= holds))
            .unwrap_or(0)
    }
}

fn placed(on: On, at: [f32; 3], her: Mat4) -> Vec3 {
    match on {
        On::Sea => Vec3::from(at),
        On::Her => her.transform_point3(Vec3::from(at)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::match_rules::MatchRules;

    #[test]
    fn the_reels_words_are_translated_and_its_sounds_are_in_the_kit() {
        let reel = Reel::load().expect("the intro's reel");
        let kit = sound::SoundKit::load(crate::audio::kit_dir()).expect("the kit");
        let root = std::path::PathBuf::from(bots::data_root());
        let mut words = vec![plate::SKIP, &reel.card.words, &reel.card.under];
        for shot in &reel.shots {
            words.extend(shot.says.iter().map(|said| said.words.as_str()));
            for sound in &shot.sounds {
                assert!(kit.film.contains_key(&sound.sound), "{}", sound.sound);
                assert!(sound.at < shot.seconds, "{}: never heard", shot.name);
            }
        }
        for code in ["fr", "es", "de", "it"] {
            let lang = shell::Language::load(code, &root);
            for said in &words {
                assert_ne!(lang.t(said), *said, "{code}: {said}");
            }
        }
        let seconds = reel.seconds();
        assert!((30.0..75.0).contains(&seconds), "{seconds} s");
    }

    #[test]
    fn it_opens_on_the_card_cuts_through_its_shots_and_lifts_off_the_menu() {
        let rules = MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH);
        let rules = Arc::new(rules.expect("the rules"));
        let mut choices = MatchChoices::new().with_seed("1701");
        choices.ship = "tug".into();
        choices.watch = true;
        let config = crate::flow::config_of(&rules, &choices).expect("the tug's match");
        let shots = r#"[
            {"name": "a", "at": 5, "seconds": 1, "eye": [[0,0,0]], "look": [[1,0,0]], "fov": [40,40]},
            {"name": "b", "seconds": 1, "pace": 2, "eye": [[0,0,0]], "look": [[1,0,0]], "fov": [40,40]},
            {"name": "c", "at": 9, "seconds": 1, "eye": [[0,0,0]], "look": [[1,0,0]], "fov": [40,40]}
        ]"#;
        let mut reel = Reel::load().expect("the reel");
        reel.shots = serde_json::from_str(shots).expect("shots");
        reel.card.seconds = 1.0;
        let pool = Arc::new(JobPool::new(2));
        let mut intro = Intro::begin(Film { reel, config }, &pool);

        let (mut cuts, mut paces, mut over) = (Vec::new(), Vec::new(), false);
        let mut tick = 0.0;
        for _ in 0..60_000 {
            match intro.step(0.05, true, None) {
                Turn::Rolls => {}
                Turn::Cut { take, heard } => {
                    let made = { take }
                        .poll(Hookup::default)
                        .expect("made")
                        .expect("a match");
                    tick = f64::from(made.game.now.tick);
                    cuts.push((tick, heard));
                }
                Turn::Pace(pace) => paces.push((tick, pace)),
                Turn::Over => {
                    over = true;
                    assert!(intro.rolls());
                    intro.over();
                    assert!(!intro.rolls() && intro.deafens(), "black over the menu");
                }
            }
            if intro.stage == Stage::Done {
                break;
            }
            let pace = if paces.is_empty() || cuts.len() > 2 {
                1.0
            } else {
                2.0
            };
            tick += 0.05 * 30.0 * pace;
            intro.at(tick);
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        assert!(over && intro.plate().is_none());
        // Once under the card for her drawing, then again as the film's own.
        assert_eq!(cuts, [(150.0, false), (150.0, true), (270.0, true)]);
        assert_eq!(paces.len(), 1);
        assert!(
            paces[0].1 == 2.0 && (180.0..182.0).contains(&paces[0].0),
            "{paces:?}"
        );
    }

    #[test]
    fn a_film_skipped_under_its_card_leaves_no_shot_to_come() {
        let folder = std::env::temp_dir().join(format!("intro-skipped-{}", std::process::id()));
        let flow = Flow::new(crate::flow::Setup {
            data_root: bots::data_root().into(),
            settings_folder: folder.clone(),
            photos: folder.clone(),
            credits: crate::flow::credits_register(),
            seed: 1,
            system_language: String::new(),
        });
        let film = Film::load(&flow.expect("the flow")).expect("the intro");
        let mut intro = Intro::begin(film, &Arc::new(JobPool::new(2)));
        intro.over();
        assert!(intro.takes.is_empty());
        for _ in 0..40 {
            assert!(matches!(intro.step(0.05, false, None), Turn::Rolls));
        }
        assert!(
            intro.plate().is_some_and(|plate| plate.black == 1.0),
            "her menu still made"
        );
        for _ in 0..40 {
            assert!(matches!(intro.step(0.05, true, None), Turn::Rolls));
        }
        assert!(intro.plate().is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
