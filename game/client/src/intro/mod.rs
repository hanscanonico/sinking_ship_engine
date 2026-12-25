//! The intro (ADR 0344): a reel of shots of her sinking before the menu, skipped by any key.

pub mod billow;
pub mod blaze;
pub mod boat;
pub mod boil;
mod breath;
pub mod cast;
pub mod flood;
pub mod gape;
pub mod glare;
pub mod gush;
pub mod heard;
pub mod looks;
pub mod pace;
pub mod plate;
pub mod plunge;
pub mod props;
pub mod reel;
pub mod rocket;
pub mod shear;
pub mod sparks;
pub mod studio;
pub mod take;
pub mod torrent;
pub mod wake;

use crate::applied;
use crate::audio::Audio;
use crate::extras::Acted;
use crate::flow::{Flow, Press};
use crate::her_frame::HerFrame;
use crate::her_lights::ids;
use crate::match_loop::Control;
use crate::match_start::{Hookup, MatchStart, Order};
use crate::people::People;
use crate::play::Play;
use crate::sinking::water::Told;
use crate::sinking::{self, LeftOut};
use breath::Breaths;
use cast::Person;
use drawing::dusk::TimeOfDay;
use drawing::fx_cue::FxCue;
use drawing::sprites::Sprite;
use drawing::swell::{Swell, Wave};
use glam::{Mat4, Vec2, Vec3};
use looks::Looks;
use plate::{Line, Plate};
use props::{Holder, Props};
use reel::{placed, Hers, How, Lamp, On, Reel, Set, Shot, EXTRAS};
use rocket::Shines;
use shoal_app::Ctx;
use shoal_jobs::JobPool;
use shoal_render::{
    kelvin, DrawItem, FoamPatch, LightKind, LightShadow, LocalLight, OceanSettings, Renderer,
    LAYER_INSIDE, LAYER_OPEN_AIR,
};
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::player_state::PlayerBody;
use sim::ticks::Ticks;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use studio::Studio;
use take::Staged;
use torrent::Torrents;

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
/// Seconds a shot may be up over its own before the log says so.
const LATE: f64 = 0.15;
/// Seconds before a match asked for another pace is seen to go at it.
const ASKED_AHEAD: f64 = 1.0 / 30.0;
/// Seconds into its first shot that how to skip it is still said.
const HINTED: f64 = 4.0;
/// The lookouts', of tools/models/film.py: one in a shot takes the place of the ship's.
const NEST_BELL: &str = "nest_bell";
/// Metres over its feet a standing seat's eyes are.
const EYES: f32 = 1.62;
/// Seconds a filament takes to glow and to go out, and the share of its kelvins it has left then.
const FILAMENT: f64 = 0.12;
const COOLED: f32 = 0.72;
/// Metres off which a rocket still lights anything.
const ROCKET_REACHES: f32 = 420.0;
const ARC_REACHES: f32 = 60.0;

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
    /// A studio's, till a shot is asked for and its match is made.
    Idle,
    Shot(usize),
    /// Over or skipped: the black let off the menu.
    Lifting,
    Done,
}

/// What the window does for a frame of it.
enum Turn {
    Rolls,
    /// Another match in the one shown's place.
    Cut(MatchStart),
    Pace(f64),
    /// The recorder's frames to another folder.
    Into(String),
    Over,
    Quit,
}

/// The sea's waves this frame.
struct SeaNow {
    swell: Swell,
    /// Only where a shot has something small afloat.
    fine: Vec<Wave>,
    second: f32,
}

pub struct Intro {
    film: Film,
    pool: Arc<JobPool>,
    stage: Stage,
    /// Into the stage; a shot's by the tick shown, so what shakes the eye is what is seen.
    seconds: f64,
    /// As the frame before had it.
    was: f64,
    /// Real seconds the shot has been up: more than its own where its match cannot keep up.
    took: f64,
    /// Those of each of its frames, told with `PROFILE=1`.
    frames: Vec<f64>,
    /// Up to which the shot's sounds were made.
    sounded: f64,
    /// Seconds its card was up before its first shot opened.
    carded: f64,
    /// The act of its music that plays.
    act: Option<String>,
    /// The shot's over the film's.
    looks: Looks,
    /// The reel's people as they were last dressed.
    hired: BTreeMap<String, Person>,
    /// Where the shot's extras have their eyes this frame, in the world.
    eyes: Vec<Vec3>,
    /// `Acted::nearest` of each, once the shot's eye was first in its place.
    nearest: Vec<f32>,
    sea: Option<SeaNow>,
    /// Where its boats are this frame, in the world.
    boats: [Option<Mat4>; boat::MOST],
    props: Props,
    torrents: Torrents,
    breaths: Breaths,
    /// Her half breadth by where along and up her it was asked: worked out for each only once.
    halves: HashMap<[u32; 2], f32>,
    studio: Option<Studio>,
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
    pub fn begin(film: Film, pool: &Arc<JobPool>, studio: Option<Studio>) -> Intro {
        // Alone: it bakes her sinking, which one thread at a time may ask for.
        let warms = film.reel.warms();
        let takes = VecDeque::from([(warms, film.take(warms, pool))]);
        let looks = film.reel.shots[warms].looks.over(&film.reel.looks);
        Intro {
            film,
            pool: Arc::clone(pool),
            stage: Stage::Opening { warming: false },
            seconds: 0.0,
            was: 0.0,
            sounded: 0.0,
            took: 0.0,
            frames: Vec::new(),
            carded: 0.0,
            act: None,
            looks,
            hired: BTreeMap::new(),
            eyes: Vec::new(),
            nearest: Vec::new(),
            sea: None,
            boats: [None; boat::MOST],
            props: Props::default(),
            torrents: Torrents::default(),
            breaths: Breaths::default(),
            halves: HashMap::new(),
            studio,
            from: 0.0,
            takes,
            next: 1,
            late: false,
            cut: false,
        }
    }

    fn sea_at(&self, at: Vec2) -> f32 {
        let sea = self.sea.as_ref();
        sea.map_or(0.0, |sea| sea.swell.height(at, sea.second))
    }

    /// As it is drawn close by, for what is small enough to show it.
    fn sea_under(&self, at: Vec2) -> f32 {
        let sea = self.sea.as_ref();
        sea.map_or(0.0, |sea| sea.swell.height_with(&sea.fine, at, sea.second))
    }

    fn boats_now(&self, her: Mat4) -> [Option<Mat4>; boat::MOST] {
        std::array::from_fn(|index| {
            let shot = self.shot()?;
            let seconds = if self.loads() { 0.0 } else { self.seconds };
            let boat = shot.boats.get(index)?;
            Some(boat.place((shot.on, her), seconds, &|at| self.sea_under(at)))
        })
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
        self.loads() || matches!(self.stage, Stage::Shot(_))
    }

    fn loads(&self) -> bool {
        matches!(self.stage, Stage::Opening { .. } | Stage::Idle)
    }

    /// Whether a recorded frame is kept: every one of the film's, those asked of a studio's.
    pub fn kept(&self) -> bool {
        let asked = (self.studio.as_ref()).map(|studio| studio.now.as_ref());
        asked.is_none_or(|now| {
            let filmed = matches!(self.stage, Stage::Shot(_)) && !self.late;
            filmed && now.is_some_and(|now| now.keeps(self.was, self.seconds))
        })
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

    /// The act of its music due; none leaves on what plays.
    fn act_due(&self) -> Option<&str> {
        match self.stage {
            _ if self.studio.is_some() => None,
            Stage::Opening { .. } => Some(&self.film.reel.card.score),
            Stage::Shot(shot) => {
                let shots = self.film.reel.shots[..=shot].iter().rev();
                shots.filter_map(|shot| shot.score.as_deref()).next()
            }
            _ => None,
        }
    }

    fn put(&mut self, stage: Stage) {
        if matches!(self.stage, Stage::Opening { .. }) {
            self.carded = self.seconds;
        }
        if let (Stage::Shot(shot), None) = (self.stage, &self.studio) {
            let Shot { name, seconds, .. } = &self.film.reel.shots[shot];
            if self.took > seconds + LATE {
                log::info!("intro: {name} took {:.2} s for its {seconds}", self.took);
            }
            if std::env::var_os("PROFILE").is_some() {
                log::info!("intro: {name}, {}", frames_told(&mut self.frames));
            }
        }
        self.frames.clear();
        self.nearest.clear();
        self.stage = stage;
        self.halves.clear();
        (self.seconds, self.took, self.sounded, self.late) = (0.0, 0.0, 0.0, false);
        self.was = -1.0;
        if let Some(shot) = self.shot() {
            self.looks = shot.looks.over(&self.film.reel.looks);
        }
    }

    /// `made`: her drawing for the menu or the film; `held`: what else of the film's is not.
    fn step(&mut self, dt: f64, made: bool, held: Option<&str>) -> Turn {
        self.cut = false;
        self.took += dt;
        self.frames.push(dt);
        let dt = dt.min(LONGEST_FRAME);
        match self.stage {
            Stage::Opening { warming: false } => {
                self.seconds += dt;
                if made && self.takes.front().is_some_and(|(_, take)| take.is_made()) {
                    self.stage = Stage::Opening { warming: true };
                    if let Some((_, take)) = self.takes.pop_front() {
                        self.takes.push_back((0, self.film.take(0, &self.pool)));
                        return Turn::Cut(take);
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
                    if self.studio.is_some() {
                        self.takes.clear();
                        self.put(Stage::Idle);
                        return Turn::Rolls;
                    }
                    self.open(0)
                } else {
                    Turn::Rolls
                }
            }
            Stage::Idle => self.studios_next(),
            Stage::Shot(shot) => {
                self.begin_takes();
                let shown = &self.film.reel.shots[shot];
                let studio = self.studio.as_mut().and_then(|s| s.now.as_ref());
                let done = studio.is_some_and(|now| {
                    now.shot == shown.name
                        && (now.is_shot(self.seconds) || self.seconds >= shown.seconds)
                });
                if done {
                    log::info!("studio: {} filmed", shown.name);
                    self.put(Stage::Idle);
                    Turn::Rolls
                } else if self.seconds < shown.seconds && shown.pace.turns() {
                    Turn::Pace(shown.pace.at(self.seconds + ASKED_AHEAD))
                } else if self.seconds < shown.seconds {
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

    /// A studio's next shot, from the one whose match it goes on with; its reel read again.
    fn studios_next(&mut self) -> Turn {
        if let Some((shot, _)) = self.takes.front() {
            let shot = *shot;
            return self.open(shot);
        }
        let Some(studio) = &mut self.studio else {
            return Turn::Over;
        };
        let asked = match studio.next() {
            Some(studio::Line::Take(asked)) => asked,
            Some(studio::Line::Quit) => return Turn::Quit,
            None => return Turn::Rolls,
        };
        match Reel::load() {
            Ok(reel) => self.film.reel = reel,
            Err(why) => {
                log::error!("studio: {why}");
                return Turn::Rolls;
            }
        }
        let shots = &self.film.reel.shots;
        let Some(shot) = shots.iter().position(|shot| shot.name == asked.shot) else {
            log::error!("studio: no shot {}", asked.shot);
            return Turn::Rolls;
        };
        let opens = (shots[..=shot].iter())
            .rposition(|shot| shot.at.is_some())
            .unwrap_or(0);
        self.takes = VecDeque::from([(opens, self.film.take(opens, &self.pool))]);
        self.next = shots.len();
        let folder = asked.folder.clone();
        studio.now = Some(asked);
        Turn::Into(folder)
    }

    fn opens(&self, shot: usize) -> f64 {
        let staged = Staged::of(&self.film.reel.shots[shot]);
        f64::from(staged.opening(&self.film.config))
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
            self.from += before.pace.ran(before.seconds) * f64::from(Ticks::RATE);
            let pace = opened.pace.at(0.0);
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
                Turn::Cut(take)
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
            let ran = (tick - self.from) / f64::from(Ticks::RATE);
            if !self.cut {
                self.was = self.seconds;
            }
            self.seconds = self.film.reel.shots[shot].pace.second(ran);
        }
    }

    /// The shot's extras as they stand now, each looking at `eyes` of another; none on the card.
    fn acted(&self, hers: &Hers, eyes: &[Vec3]) -> Vec<Acted> {
        let Some(shot) = self.shot().filter(|_| !self.loads()) else {
            return Vec::new();
        };
        let props = shot.props.iter();
        let props: Vec<Mat4> = props
            .map(|prop| prop.stands(shot, hers, self.seconds))
            .collect();
        let acted = shot.extras.iter().enumerate().filter_map(|(index, extra)| {
            let who = self.hired.keys().position(|name| *name == extra.who)?;
            let another = |other: usize| eyes.get(other).copied();
            let own = hers.space(shot.on, extra.piece, extra.rides);
            let spaces = (own, hers.space(shot.on, extra.piece, None));
            Some(Acted {
                nearest: self.nearest.get(index).copied().unwrap_or(0.0),
                ..extra.acted((who, index), self.seconds, spaces, &props, another)
            })
        });
        acted.collect()
    }

    /// Its people dressed, if they are others than before, and where the shot's have their eyes.
    fn call(&mut self, r: &mut Renderer, people: &mut People, hers: &Hers) {
        if self.hired != self.film.reel.people {
            self.hired.clone_from(&self.film.reel.people);
            people.hire(r, self.hired.values().map(Person::look).collect());
        }
        let guessed = self.shot().map_or(Vec::new(), |shot| {
            let eyes = shot.extras.iter().map(|one| {
                let (on, her) = hers.space(shot.on, one.piece, one.rides);
                one.eyes(self.seconds, on, her)
            });
            eyes.collect()
        });
        self.eyes = people.eyes_of(&self.acted(hers, &guessed));
    }

    /// The shot's looks and its points' space.
    fn seen(&self) -> Option<(&Looks, On)> {
        self.shot().map(|shot| (&self.looks, shot.on))
    }

    fn black(&self) -> f32 {
        match self.stage {
            Stage::Opening { .. } | Stage::Idle => 1.0,
            // Metered, the frame of a cut is exposed for the shot before it.
            Stage::Shot(_) if self.late || (self.cut && self.looks.ev.is_none()) => 1.0,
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
        let (card_shows, since) = match self.stage {
            Stage::Opening { .. } => (eased(self.seconds - 0.3, 0.9), self.seconds),
            Stage::Shot(0) => {
                let shows = 1.0 - eased(self.seconds, 1.0);
                (shows, self.carded + self.seconds)
            }
            _ => (0.0, 0.0),
        };
        if card_shows > 0.0 {
            lines.push(Line {
                words: card.words.clone(),
                under: card.under.clone(),
                how: How::Card,
                shows: card_shows,
                since: since as f32,
            });
        }
        // Read once, it goes: the film is not watched through it.
        let hint = match self.stage {
            Stage::Opening { .. } | Stage::Idle => 1.0,
            Stage::Shot(0) => 1.0 - eased(self.seconds - HINTED, 1.0),
            _ => 0.0,
        };
        if let Stage::Shot(shot) = self.stage {
            for (said, since, left) in self.film.reel.shots[shot].said(self.seconds) {
                let faded = match said.how {
                    How::Card | How::Hour => (since / 0.6).min(left / 0.6),
                    How::Speech => (since / 0.08).min(left / 0.25),
                    How::Title => left / 0.9,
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
            hint,
        })
    }
}

impl Play {
    pub fn play_intro(&mut self, ctx: &mut Ctx, film: Film) {
        // Hers was a clear night, whatever the settings have; `Effect::StopMatch` puts theirs back.
        self.room_time = Some(TimeOfDay::Night);
        self.sky.time = TimeOfDay::Night;
        self.light_sky(0.0);
        let sea = film.reel.sea;
        ctx.renderer.ocean = Some(OceanSettings {
            wind_speed: sea.wind,
            swell_height: sea.swell,
            foam: sea.foam,
            ..OceanSettings::default()
        });
        self.dress(ctx.renderer, Arc::clone(&film.config));
        if let Some(audio) = &mut self.audio {
            audio.begin_film();
        }
        let studio = self.start.studio.as_deref().map(Studio::new);
        self.intro = Some(Intro::begin(film, &self.pool, studio));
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
        let mute = self.audio.as_mut().is_some_and(Audio::loads);
        let held = held.or(mute.then_some("its sounds"));
        match intro.step(dt, !self.her.is_pending(), held) {
            Turn::Rolls if self.start.clock.framed() && intro.loads() => {
                // A film's frames outrun what is loaded: its card is held in real time.
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            Turn::Rolls => {}
            Turn::Cut(take) => self.cut_to(ctx, take),
            Turn::Pace(pace) => {
                if let Some(ticking) = &self.view.ticking {
                    ticking.control(Control::Pace(pace));
                }
            }
            Turn::Into(folder) => self.dev.record_into(&folder),
            Turn::Quit => ctx.exit(),
            Turn::Over => {
                let effects =
                    (self.flow.as_mut()).map_or(Vec::new(), |f| f.press(Press::SkipIntro));
                self.perform(ctx, effects);
            }
        }
        if self.intro.as_ref().is_some_and(|i| i.stage == Stage::Done) {
            self.end_film(ctx.renderer);
        }
        self.score_film();
    }

    /// What it brought goes with it.
    fn end_film(&mut self, r: &mut Renderer) {
        let Some(intro) = self.intro.take() else {
            return;
        };
        let before = (r.held(), r.skinned_held());
        intro.props.free(r);
        intro.torrents.free(r);
        if let Some(people) = &mut self.her.people {
            people.dismiss(r);
        }
        let after = (r.held(), r.skinned_held());
        log::info!("intro: over, held before and after it let go: {before:?} {after:?}");
    }

    /// The act due begun, once there are sounds to play.
    fn score_film(&mut self) {
        let (Some(intro), Some(audio)) = (&mut self.intro, &mut self.audio) else {
            return;
        };
        let due = intro.act_due().filter(|_| audio.is_loaded());
        let due = due.filter(|due| intro.act.as_deref() != Some(due));
        if let Some(due) = due.map(str::to_owned) {
            audio.film_score(Some(&due));
            intro.act = Some(due);
        }
    }

    fn cut_to(&mut self, ctx: &mut Ctx, mut take: MatchStart) {
        if let Some(sinking) = &mut self.her.sinking {
            sinking.show.scene.framed = self.start.clock.framed();
        }
        let (her, start, view) = (&self.her, &self.start, &self.view);
        let made = take.poll(|| Hookup {
            sinking: her
                .sinking
                .as_ref()
                .map(crate::sinking::SinkingView::ticker),
            hearing: None,
            words: None,
            speed: start.speed,
            steps: Arc::clone(&view.steps),
        });
        match made {
            Some(Ok(made)) => {
                let ticking = made.start(Arc::clone(&self.start.clock));
                let shot = self.intro.as_ref().and_then(Intro::shot);
                ticking.control(Control::Pace(shot.map_or(1.0, |shot| shot.pace.at(0.0))));
                self.view.ticking = Some(ticking);
                self.view.free = true;
                self.view.lit = -1;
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

    /// Her halves put where the shot has them, over the match's, before anything reads her place.
    pub fn film_gape(&mut self) {
        let Some(intro) = self.intro.as_ref() else {
            return;
        };
        let seconds = if intro.loads() { 0.0 } else { intro.seconds };
        let gape = intro.shot().and_then(|shot| shot.gape.as_ref());
        // Read afresh each frame only while a match ticks: swung twice, they would go on opening.
        let game = self
            .view
            .game
            .as_mut()
            .filter(|_| self.view.ticking.is_some());
        if let (Some(gape), Some(game)) = (gape, game) {
            for seen in [&mut game.then, &mut game.now] {
                seen.pose = gape.swung(&seen.pose, seconds);
            }
        }
    }

    /// The piece of her the shot is played on: all of her till she parts.
    pub fn film_piece(&self) -> i32 {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        let game = self.view.game.as_ref();
        let parted = game.is_some_and(|game| !game.now.pose.pieces.is_empty());
        shot.filter(|_| parted).map_or(0, |shot| shot.piece)
    }

    /// How thick the water an eye is in lies before it, of hers, and its silt.
    pub fn film_water(&self) -> (f32, f32) {
        let seen = self.intro.as_ref().and_then(Intro::seen);
        seen.map_or((1.0, 0.0), |(looks, _)| {
            (looks.murk.unwrap_or(1.0), looks.silt.unwrap_or(0.0))
        })
    }

    /// That piece in the world.
    fn film_her(&self) -> Mat4 {
        self.film_hers(self.film_piece())
    }

    /// A piece of her in the world; all of her before she parts, or for a piece she has not.
    fn film_hers(&self, piece: i32) -> Mat4 {
        let game = self.view.game.as_ref();
        let game = game.filter(|game| (1..=game.now.pose.pieces.len()).contains(&(piece as usize)));
        let Some(game) = game else {
            return self.ship_matrix();
        };
        let (at, turn) = crate::view::place(&game.then, &game.now, piece, self.view.alpha);
        crate::view::matrix(at, turn)
    }

    fn film_pieces(&self) -> Hers {
        let her = self.film_her();
        let intro = self.intro.as_ref();
        let boats = intro.map_or([None; boat::MOST], |intro| intro.boats);
        Hers {
            her,
            pieces: [0, 1, 2].map(|piece| self.film_hers(piece)),
            boats: boats.map(|boat| boat.unwrap_or(her)),
        }
    }

    /// The shot's own lamps, and her furnaces' light as much as it leaves them.
    pub fn film_lamps(&mut self, out: &mut Vec<LocalLight>) {
        let Some(intro) = &self.intro else {
            return;
        };
        let Some(shot) = intro.shot() else {
            return;
        };
        let hers = self.film_pieces();
        let (her, seconds) = (hers.her, intro.seconds);
        let fires = intro.seen().map_or(1.0, |(looks, _)| looks.fires(seconds));
        let hot = |light: &&mut LocalLight| ids::FIRES.contains(&light.id);
        for light in out.iter_mut().filter(hot) {
            light.intensity *= fires;
        }
        let lamps = shot.lamps.iter().enumerate();
        out.extend(lamps.filter_map(|(index, lamp)| {
            let space = hers.space(shot.on, None, lamp.rides);
            lit(index, lamp, space, seconds)
        }));
        let rockets = shot.rockets.iter().map(|rocket| {
            let shines = rocket.shines(seconds)?;
            let at = placed(shot.on, shines.at.to_array(), her);
            Some((Shines { at, ..shines }, ROCKET_REACHES))
        });
        let arcs = shot.sparks.iter();
        let arcs = arcs.map(|arcs| Some((arcs.shines(&hers, shot.on, seconds)?, ARC_REACHES)));
        let bursts = rockets.chain(arcs).enumerate();
        out.extend(bursts.filter_map(|(index, burst)| {
            let (shines, range) = burst?;
            Some(LocalLight {
                id: ids::film(shot.lamps.len() + index),
                kind: LightKind::Point,
                position: shines.at,
                direction: Vec3::NEG_Y,
                color: shines.colour,
                intensity: shines.candela,
                range,
                radius: 2.0,
                shadow: None,
                layers: LAYER_INSIDE | LAYER_OPEN_AIR,
                bounces: false,
            })
        }));
    }

    /// Over the sky's light, made this frame.
    pub fn film_light(&mut self) {
        let her = self.film_her();
        let Some((looks, on)) = self.intro.as_ref().and_then(Intro::seen) else {
            return;
        };
        looks.light(&mut self.light, on, her);
        // Told, it stands over the match's: a shot's lamps may outlast her generators.
        let seconds = self.intro.as_ref().map_or(0.0, |intro| intro.seconds);
        self.mains = looks.mains(seconds).unwrap_or(self.mains);
        self.failing = looks.failing(seconds);
    }

    /// Once her own glow is in the light, and the eye in its place.
    pub fn film_glow(&mut self) {
        if let Some((looks, _)) = self.intro.as_ref().and_then(Intro::seen) {
            self.light.glow *= looks.glow.unwrap_or(1.0);
            self.light.soft = looks.soft(&self.camera);
        }
    }

    /// The share of day its spray shines of: all of it in a match.
    pub fn film_day(&self) -> f32 {
        let seen = self.intro.as_ref().and_then(Intro::seen);
        seen.map_or(1.0, |(looks, _)| looks.day.unwrap_or(0.0))
    }

    /// The shot's exposure, grade and lens over the night's.
    pub fn film_glass(&self, r: &mut Renderer, dt: f32) {
        let seen = self.intro.as_ref().and_then(Intro::seen);
        r.set_light_shadow_size(seen.and_then(|(looks, _)| looks.shadows).unwrap_or(0));
        if let (Some(intro), Some(flow)) = (&self.intro, &self.flow) {
            // Recorded, a frame may take as long as it likes: only one played live is drawn smaller.
            let live = intro.studio.is_none() && !self.start.clock.framed();
            let share = seen.and_then(|(looks, _)| looks.scale.filter(|_| live));
            r.set_render_scale(applied::render_scale(flow.settings()) * share.unwrap_or(1.0));
            let (wide, high) = r.size();
            r.barred = match intro.rolls() {
                true => plate::barred(wide as f32 / high.max(1) as f32),
                false => 0.0,
            };
        }
        let Some((looks, on)) = seen else {
            return;
        };
        let brightness = self.flow.as_ref().map_or(0.0, |f| f.settings().brightness);
        if let Some(exposure) = looks.exposure(brightness) {
            r.exposure = exposure;
        }
        if let Some(grade) = looks.graded() {
            r.grade = grade;
        }
        let her = self.film_her();
        let (eyes, intro) = (self.seats_eyes(), self.intro.as_ref());
        let extras = intro.map_or(&[][..], |intro| &intro.eyes);
        let set = Set {
            her,
            boat: None,
            seat: &|whom| eyes_of(whom, &eyes, extras),
            sea: &|_| 0.0,
            felt: 0.0,
        };
        let seconds = self.intro.as_ref().map_or(0.0, |intro| intro.seconds);
        r.post_fx = looks.glass(seconds, &self.camera, on, &set, dt);
    }

    /// Its own people, posed for the frame its eye was just put to.
    pub fn film_people(&mut self, r: &mut Renderer) {
        let hers = self.film_pieces();
        let her = hers.her;
        let (Some(intro), Some(people), Some(game)) =
            (&mut self.intro, &mut self.her.people, &self.view.game)
        else {
            return;
        };
        let acted = intro.acted(&hers, &intro.eyes);
        people.act(r, &acted, &game.now);
        if intro.studio.is_some() && intro.kept() {
            let Some(shot) = intro.shot() else { return };
            let back = match shot.on {
                On::Sea => Mat4::IDENTITY,
                On::Her => her.inverse(),
            };
            for (extra, grip) in shot.extras.iter().zip(people.grips()) {
                let [left, right] = grip.palms.map(|palm| back.transform_point3(palm.at));
                let head = back.transform_point3(grip.head);
                log::info!(
                    "studio: {} head {head:.2} hands {left:.2} {right:.2}",
                    extra.who
                );
            }
            // What falls and sinks, for a water simulated about it (tools/film_water/paths.py).
            let sinking = self.her.sinking.as_ref();
            let funnels = sinking.map_or(&[][..], |view| &view.show.scene.frame.funnels);
            let lies = |place: Mat4| {
                let (_, turn, at) = place.to_scale_rotation_translation();
                [&at.to_array()[..], &turn.to_array()[..]].concat()
            };
            let told = serde_json::json!({
                "at": intro.seconds,
                "pieces": hers.pieces.map(lies),
                "funnels": funnels.iter().map(|one| lies(one.standing)).collect::<Vec<_>>(),
            });
            log::info!("studio: lies {told}");
        }
    }

    /// What it sets down, puts in hands and lets fall, once its people are posed.
    pub fn film_props(
        &mut self,
        r: &mut Renderer,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<Sprite>,
    ) {
        let hers = self.film_pieces();
        let (Some(intro), Some(finishes)) = (&mut self.intro, self.her.worn.finishes()) else {
            return;
        };
        let mut props = std::mem::take(&mut intro.props);
        let mut breaths = std::mem::take(&mut intro.breaths);
        let mut torrents = std::mem::take(&mut intro.torrents);
        let mut halves = std::mem::take(&mut intro.halves);
        if intro.loads() {
            props.ready(r, finishes, &intro.film.reel);
            torrents.read(&intro.film.reel);
        } else if let Some(shot) = intro.shot() {
            let seen = (hers.her, self.camera.position);
            torrents.draw(r, &shot.torrents, seen, intro.seconds, items, grains);
            for torrent in &shot.torrents {
                for (part, lies) in torrents.bears(torrent, hers.her, intro.seconds) {
                    props.put(r, finishes, part, lies, items);
                }
            }
            let grips = (self.her.people.as_ref()).map_or(&[][..], |people| people.grips());
            let seconds = intro.seconds;
            let holders = shot.extras.iter().zip(grips).map(|(extra, grip)| Holder {
                holds: &extra.holds,
                grip: *grip,
                space: hers.matrix(shot.on, extra.piece, extra.rides),
            });
            let holders: Vec<_> = holders.collect();
            let fires = intro.looks.fires(seconds);
            props.burn(r, fires);
            let first = grains.len();
            props.draw(r, finishes, shot, &holders, &hers, seconds, items, grains);
            let place = |point: Vec3| placed(shot.on, point.to_array(), hers.her);
            for blaze in &shot.blazes {
                blaze.grains((seconds, fires), place, grains);
            }
            let structure = self.config.ship.structure.as_ref();
            // Over her deck's edge there is no shell: its breadth is what is next under it.
            let half = |x: f32, y: f32| {
                let out = |down: u8| {
                    let y = f64::from(y) - f64::from(down);
                    structure.map_or(0.0, |her| her.half_breadth(f64::from(x), y, 1))
                };
                (0..8).map(out).find(|&out| out > 0.0).unwrap_or(0.0) as f32
            };
            for shear in &shot.shears {
                shear.draw(seconds, grains, place, |x, y| {
                    let known = halves.entry([x, y].map(f32::to_bits));
                    *known.or_insert_with(|| half(x, y))
                });
            }
            for billow in &shot.billows {
                let space = hers.matrix(shot.on, billow.piece, None);
                billow.draw(seconds, space, drawing::sprites::wind(), grains);
            }
            clear_of_the_lens(&mut grains[first..], self.camera.position);
            for rocket in &shot.rockets {
                rocket.grains(seconds, place, grains);
            }
            for arcs in &shot.sparks {
                arcs.grains(&hers, shot.on, seconds, grains);
            }
            let bow = hers.her.transform_vector3(Vec3::X).normalize_or(Vec3::X);
            breaths.mark(seconds, grips);
            breaths.draw(
                shot,
                (self.camera.position, bow * shot.steams),
                seconds,
                grains,
            );
        }
        (intro.props, intro.breaths, intro.torrents) = (props, breaths, torrents);
        intro.halves = halves;
    }

    /// Where each seat still in it has its eyes, in the world.
    fn seats_eyes(&self) -> Vec<Option<Vec3>> {
        let Some(game) = &self.view.game else {
            return Vec::new();
        };
        let (then, now, alpha) = (&game.then, &game.now, self.view.alpha);
        let eyes = |seat: usize| {
            let seen = &now.seats[seat];
            (seen.body != PlayerBody::Out).then(|| {
                let (at, turn) = crate::view::place(then, now, seen.piece, alpha);
                let (feet, _) = crate::view::seat_between(then, now, seat, alpha);
                let up = crate::view::deck_up(then, now, seat, alpha);
                (at + turn * feet).as_vec3() + up * EYES
            })
        };
        (0..now.seats.len()).map(eyes).collect()
    }

    /// The match's berg, for a shot sets down its own, and what is there to be picked up.
    pub fn film_leaves_out(&self) -> LeftOut {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        LeftOut {
            berg: shot.is_some(),
            bonuses: shot.is_some(),
            steam: shot.is_some(),
            thrown: shot.is_some(),
            torn: shot.is_some(),
            coals: shot.is_some(),
            bell: shot.is_some_and(|shot| shot.props.iter().any(|prop| prop.part == NEST_BELL)),
        }
    }

    pub fn film_floods(&self) -> Option<Told> {
        let intro = self.intro.as_ref()?;
        // Under the card it stands as the shot opens.
        let seconds = if intro.loads() { 0.0 } else { intro.seconds };
        flood::told(intro.shot()?, seconds)
    }

    /// What the shot throws since the frame before, each cue with the space it is told in.
    pub fn film_gushes(&self) -> Vec<(FxCue, Mat4)> {
        let intro = self.intro.as_ref().filter(|intro| !intro.loads());
        let Some((intro, shot)) = intro.and_then(|intro| Some((intro, intro.shot()?))) else {
            return Vec::new();
        };
        let space = (shot.on, self.film_her());
        gush::thrown(&shot.gushes, space, intro.was, intro.seconds)
    }

    /// The wind her own way through a shot makes, m/s: none in a match, where she lies still.
    pub fn film_wind(&self) -> Vec3 {
        let shot = self.intro.as_ref().and_then(Intro::shot);
        let Some(shot) = shot.filter(|shot| shot.steams > 0.0) else {
            return Vec3::ZERO;
        };
        self.film_her().transform_vector3(Vec3::X) * -shot.steams
    }

    /// What a shot has thrown up and left on the sea: where it boils, and her way through it.
    pub fn film_wake(
        &mut self,
        r: &mut Renderer,
        frame: &mut HerFrame,
        foam: &mut Vec<FoamPatch>,
        grains: &mut Vec<Sprite>,
    ) {
        let her = self.film_her();
        let Some(intro) = &mut self.intro else {
            return;
        };
        let Some(shot) = intro.shot() else {
            return;
        };
        if !shot.cleared.is_empty() {
            let back = her.inverse();
            let stands = |item: &DrawItem| {
                let sphere = r.mesh_sphere(item.mesh);
                let middle = item.transform.transform_point3(sphere.truncate());
                !cleared(&shot.cleared, back.transform_point3(middle))
            };
            frame.items.retain(stands);
        }
        // The match's own patches lie flat under a sea that is told whole.
        let told = intro.torrents.tell_the_sea(&shot.torrents);
        if told {
            foam.clear();
        }
        foam.extend(boil::foam(&shot.boils, intro.seconds));
        boil::spray(&shot.boils, intro.seconds, grains);
        for plunge in &shot.plunges {
            foam.extend(plunge.foam(intro.seconds));
            plunge.spray(intro.seconds, grains);
        }
        if let Some(hull) = &frame.afloat {
            foam.extend(wake::foam(hull, her, shot.steams, told));
        }
    }

    /// The shot's eye in the seat's or the menu's place, and its sounds as they come due.
    pub fn film_eye(&mut self, r: &mut Renderer) {
        if let (Some(intro), Some(game)) = (&mut self.intro, &self.view.game) {
            let (then, now) = (f64::from(game.then.tick), f64::from(game.now.tick));
            intro.at(then + (now - then) * self.view.alpha);
        }
        let her = self.film_her();
        let felt = self.view_kick();
        let eyes = self.seats_eyes();
        if let (Some(intro), Some(sea)) = (&mut self.intro, &mut r.ocean) {
            let steams = intro.shot().map_or(0.0, |shot| shot.steams);
            let told = intro
                .shot()
                .is_some_and(|shot| intro.torrents.tell_the_sea(&shot.torrents));
            wake::stream(sea, her, (steams, intro.seconds), told);
            let ringed = intro.shot();
            sea.rings = ringed.map_or(Vec::new(), |shot| wake::rings(&shot.rings, intro.seconds));
            let mut boats = intro.shot().into_iter().flat_map(|shot| &shot.boats);
            let small = boats.any(|boat| boat.afloat.is_some());
            intro.sea = Some(SeaNow {
                swell: sinking::swell_of(sea),
                fine: if small {
                    sinking::fine_swell_of(sea)
                } else {
                    Vec::new()
                },
                second: r.time,
            });
        }
        if let Some(intro) = &mut self.intro {
            intro.boats = intro.boats_now(her);
        }
        let hers = self.film_pieces();
        let Some(intro) = &mut self.intro else {
            return;
        };
        if let Some(people) = &mut self.her.people {
            intro.call(r, people, &hers);
        }
        let Some(shot) = intro.shot() else {
            return;
        };
        let warming = intro.loads();
        let seconds = if warming { 0.0 } else { intro.seconds };
        let set = Set {
            her,
            boat: shot.rides.and_then(|boat| hers.boats.get(boat)).copied(),
            seat: &|whom| eyes_of(whom, &eyes, &intro.eyes),
            sea: &|at| intro.sea_at(at),
            felt,
        };
        self.camera = shot.camera(seconds, &set);
        if warming {
            return;
        }
        let begins = intro.nearest.is_empty();
        let nearest = begins.then(|| nearest(shot, &set, &hers));
        let due = shot
            .sounds
            .iter()
            .filter(|sound| (intro.sounded..seconds).contains(&sound.at));
        if let Some(audio) = &mut self.audio {
            for sound in due {
                audio.film(&sound.sound);
            }
        }
        intro.sounded = intro.sounded.max(seconds);
        if let Some(nearest) = nearest {
            intro.nearest = nearest;
        }
    }
}

/// Of each of its extras, `Acted::nearest`: looked for along the whole shot, its eye and theirs.
fn nearest(shot: &Shot, set: &Set, hers: &Hers) -> Vec<f32> {
    const LOOKS: u8 = 12;
    let looks = (0..=LOOKS).map(|look| {
        let seconds = shot.seconds * f64::from(look) / f64::from(LOOKS);
        (seconds, shot.camera(seconds, set))
    });
    let looks: Vec<_> = looks.collect();
    let of = |one: &cast::Extra| {
        let (on, her) = hers.space(shot.on, one.piece, one.rides);
        let off = looks.iter().map(|(seconds, eye)| {
            one.eyes(*seconds, on, her).distance(eye.position) * (eye.fov_y * 0.5).tan()
        });
        off.fold(f32::MAX, f32::min)
    };
    shot.extras.iter().map(of).collect()
}

/// A shot's frames, each in seconds, as one line of a log.
fn frames_told(frames: &mut [f64]) -> String {
    let along = by_parts(frames);
    frames.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let index = (share * frames.len() as f64) as usize;
        1e3 * frames[index.min(frames.len() - 1)]
    };
    if frames.is_empty() {
        return "no frames".into();
    }
    let late = frames.iter().filter(|&&seconds| seconds > 1.0 / 30.0);
    format!(
        "{} frames: median {:.1} ms, p95 {:.1} ms, worst {:.1} ms, {} over 33 ms; along it {along}",
        frames.len(),
        at(0.5),
        at(0.95),
        at(1.0),
        late.count()
    )
}

/// The mean of its frames in milliseconds in each part of a shot, one after another.
fn by_parts(frames: &[f64]) -> String {
    const PARTS: usize = 10;
    let part = frames.iter().sum::<f64>() / PARTS as f64;
    let (mut gone, mut counts) = (0.0, [0u32; PARTS]);
    for seconds in frames {
        counts[((gone / part) as usize).min(PARTS - 1)] += 1;
        gone += seconds;
    }
    let mean = |count: u32| format!("{:.0}", 1e3 * part / f64::from(count.max(1)));
    counts.map(mean).join(" ")
}

/// Whether what has its middle `at` in her space is struck from the set.
fn cleared(boxes: &[[[f32; 3]; 2]], at: Vec3) -> bool {
    let within = |[low, high]: &[[f32; 3]; 2]| {
        at.cmpge(Vec3::from(*low)).all() && at.cmple(Vec3::from(*high)).all()
    };
    boxes.iter().any(within)
}

/// A splash or a puff thins out as the eye comes into it: on the lens it would be one smear.
fn clear_of_the_lens(grains: &mut [Sprite], eye: Vec3) {
    for grain in grains {
        let off = grain.at.distance(eye) / (1.5 + 3.0 * grain.size);
        grain.fade *= ((off - 0.35) / 0.65).clamp(0.0, 1.0);
    }
}

/// A seat's, or an extra's from `EXTRAS` up.
fn eyes_of(whom: usize, seats: &[Option<Vec3>], extras: &[Vec3]) -> Option<Vec3> {
    match whom.checked_sub(EXTRAS) {
        Some(extra) => extras.get(extra).copied(),
        None => seats.get(whom).copied().flatten(),
    }
}

impl Reel {
    fn warms(&self) -> usize {
        let holds = self.struck + HOLDS_WATER;
        (self.shots.iter())
            .position(|shot| shot.after.is_some() || shot.at.is_some_and(|at| at >= holds))
            .unwrap_or(0)
    }
}

/// How much of itself a lamp gives: all of it on the first frame of a shot it is lit in.
fn glows(lit: Option<[f64; 2]>, seconds: f64) -> f32 {
    let Some([from, to]) = lit else {
        return 1.0;
    };
    let since = |at: f64| ((seconds - at) / FILAMENT).clamp(0.0, 1.0) as f32;
    let up = if from > 0.0 { since(from) } else { 1.0 };
    up * (1.0 - since(to))
}

fn lit(index: usize, lamp: &Lamp, (on, her): (On, Mat4), seconds: f64) -> Option<LocalLight> {
    let glows = glows(lamp.lit, seconds);
    if glows <= 0.0 {
        return None;
    }
    let position = placed(on, lamp.at, her);
    let toward = lamp.toward.map(|at| placed(on, at, her) - position);
    let edge = (lamp.spread.clamp(1.0, 170.0) * 0.5).to_radians();
    let flicker = looks::flicker(seconds + index as f64 * 7.3) * lamp.flickers;
    Some(LocalLight {
        id: ids::film(index),
        kind: match toward {
            Some(_) => LightKind::Spot {
                inner_cos: (edge * 0.35).cos(),
                outer_cos: edge.cos(),
            },
            None => LightKind::Point,
        },
        position,
        direction: toward.map_or(Vec3::NEG_Y, |way| way.normalize_or(Vec3::NEG_Y)),
        color: kelvin(lamp.kelvin * (COOLED + (1.0 - COOLED) * glows)),
        intensity: lamp.candela * (1.0 - flicker) * glows,
        range: lamp.range,
        radius: lamp.globe,
        shadow: lamp.casts.then(|| LightShadow {
            frame: match on {
                On::Sea => glam::Quat::IDENTITY,
                On::Her => her.to_scale_rotation_translation().1,
            },
            // Drawn anew each tick: whoever it lights moves.
            version: (seconds.max(0.0) * f64::from(Ticks::RATE)) as u64,
            people: true,
        }),
        layers: LAYER_INSIDE | LAYER_OPEN_AIR,
        bounces: false,
    })
}

#[cfg(test)]
mod tests {
    use super::cast::Hold;
    use super::*;
    use sim::match_rules::MatchRules;

    #[test]
    fn a_lamp_glows_up_and_dies_away_but_is_whole_as_a_shot_cuts_in() {
        assert_eq!(glows(None, 0.0), 1.0);
        assert_eq!(glows(Some([0.0, 2.0]), 0.0), 1.0);
        let one = |seconds| glows(Some([1.0, 2.0]), seconds);
        assert_eq!([0.9, 1.5, 2.0, 2.5].map(one), [0.0, 1.0, 1.0, 0.0]);
        let next = |seconds| glows(Some([2.0, 9.0]), seconds);
        for frame in 0..30 {
            let seconds = 1.8 + f64::from(frame) / 60.0;
            let both = one(seconds) + next(seconds);
            assert!((both - 1.0).abs() < 1e-5, "{both} at {seconds}");
            assert!((one(seconds) - one(seconds + 1.0 / 60.0)).abs() < 0.15);
        }
    }

    #[test]
    fn who_comes_up_to_the_lens_is_drawn_for_there_from_the_first() {
        let told = r#"{"name": "a", "seconds": 4, "eye": [[0, 1.6, 0], [0, 1.6, 0]],
            "look": [[9, 1.6, 0], [9, 1.6, 0]], "fov": [90, 90], "extras": [
                {"who": "a", "at": [20, 0, 0], "faces": 180,
                    "walks": [{"from": 0, "seconds": 4, "to": [5, 0, 0]}]},
                {"who": "b", "at": [30, 0, 0], "faces": 180}]}"#;
        let shot: Shot = serde_json::from_str(told).expect("a shot");
        let whole = Mat4::IDENTITY;
        let hers = Hers {
            her: whole,
            pieces: [whole; 3],
            boats: [whole; boat::MOST],
        };
        let set = Set {
            her: whole,
            boat: None,
            seat: &|_| None,
            sea: &|_| 0.0,
            felt: 0.0,
        };
        let near = nearest(&shot, &set, &hers);
        assert!((4.5..5.0).contains(&near[0]), "{near:?}");
        assert!((29.5..30.0).contains(&near[1]), "{near:?}");
    }

    #[test]
    fn the_reels_words_are_translated_and_its_sounds_are_in_the_kit() {
        let reel = Reel::load().expect("the intro's reel");
        let kit = sound::SoundKit::load(crate::audio::kit_dir()).expect("the kit");
        let root = std::path::PathBuf::from(bots::data_root());
        let mut words = vec![plate::SKIP, &reel.card.words, &reel.card.under];
        let mut acts = vec![&reel.card.score];
        for shot in &reel.shots {
            acts.extend(&shot.score);
            for said in &shot.says {
                words.extend((said.how != How::Title).then_some(said.words.as_str()));
                words.extend((!said.under.is_empty()).then_some(said.under.as_str()));
            }
            for sound in &shot.sounds {
                assert!(kit.film.contains_key(&sound.sound), "{}", sound.sound);
                assert!(sound.at < shot.seconds, "{}: never heard", shot.name);
            }
        }
        assert!(acts.len() > 1, "a film with no music");
        for act in acts {
            assert!(kit.music.film.contains_key(act), "{act}");
        }
        for code in ["fr", "es", "de", "it"] {
            let lang = shell::Language::load(code, &root);
            for said in &words {
                assert_ne!(lang.t(said), *said, "{code}: {said}");
            }
        }
        let seconds = reel.seconds();
        assert!((60.0..170.0).contains(&seconds), "{seconds} s");
    }

    #[test]
    fn its_people_do_what_their_figures_know_and_hold_those_stood_before_them() {
        let reel = Reel::load().expect("the intro's reel");
        let figures = crate::people::readied_figures();
        for shot in &reel.shots {
            for (index, extra) in shot.extras.iter().enumerate() {
                let clips = extra.plays.iter().map(|play| &play.clip);
                let shapes = extra.grasps.iter().filter_map(|grasp| grasp.shape.as_ref());
                for clip in clips.chain(shapes) {
                    let known = figures.iter().all(|figure| figure.clip(clip).is_some());
                    assert!(known, "{}: {clip}", shot.name);
                }
                for grasp in &extra.grasps {
                    let held = match grasp.on {
                        Some(Hold::Hand { extra, .. }) => Some(extra),
                        Some(Hold::Breast { extra, .. } | Hold::Mouth { extra, .. }) => extra,
                        _ => None,
                    };
                    let stood = held.is_none_or(|extra| extra < index);
                    assert!(stood, "{}: {index} holds {held:?}", shot.name);
                }
            }
        }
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
        let mut intro = Intro::begin(Film { reel, config }, &pool, None);

        let (mut cuts, mut paces, mut over) = (Vec::new(), Vec::new(), false);
        let mut tick = 0.0;
        for _ in 0..60_000 {
            match intro.step(0.05, true, None) {
                Turn::Rolls => {}
                Turn::Cut(mut take) => {
                    let made = take.poll(Hookup::default);
                    let made = made.expect("made").expect("a match");
                    tick = f64::from(made.game.now.tick);
                    cuts.push(tick);
                }
                Turn::Pace(pace) => paces.push((tick, pace)),
                Turn::Into(_) | Turn::Quit => panic!("a studio's"),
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
        assert_eq!(cuts, [150.0, 150.0, 270.0]);
        assert_eq!(paces.len(), 1);
        assert!(
            paces[0].1 == 2.0 && (180.0..182.0).contains(&paces[0].0),
            "{paces:?}"
        );
    }

    fn film(told: &str) -> Film {
        let folder = std::env::temp_dir().join(format!("intro-{told}-{}", std::process::id()));
        let flow = Flow::new(crate::flow::Setup {
            data_root: bots::data_root().into(),
            settings_folder: folder.clone(),
            photos: folder.clone(),
            credits: crate::flow::credits_register(),
            seed: 1,
            system_language: String::new(),
        });
        let film = Film::load(&flow.expect("the flow")).expect("the intro");
        let _ = std::fs::remove_dir_all(&folder);
        film
    }

    #[test]
    fn all_a_shot_is_counted_from_befalls_her() {
        let film = film("befalls");
        for shot in &film.reel.shots {
            if let Some(told) = &shot.after {
                let tick = take::befalls(&film.config, told);
                assert!(tick.is_some(), "{}: \"{told}\" never does", shot.name);
            }
        }
    }

    #[test]
    #[ignore = "tells the film's sinking, for a shot's `at`: --ignored --nocapture"]
    fn the_films_sinking_is_told() {
        let film = film("told");
        let schedule = film.config.schedule();
        let timeline = schedule.timeline().expect("a timeline");
        for event in &timeline.events {
            let at = schedule.physics_tick(event.seconds) as f64 / f64::from(Ticks::RATE);
            println!(
                "{at:7.1} {:?} {}, piece {}",
                event.kind, event.name, event.piece
            );
        }
        let stern = sim::Vec3::new(-139.0, 3.3, 0.0);
        for seconds in (0..=schedule.end_tick() / Ticks::RATE).step_by(10) {
            let pose = schedule.pose_at(seconds * Ticks::RATE);
            let halves = [0, 1, 2].map(|piece| {
                let half = pose.of_piece(piece);
                let up = (half.transform * stern).y;
                format!(
                    "down {:5.1} deg, over {:5.1}, her stern {up:6.1} m up",
                    half.trim_deg, half.heel_deg
                )
            });
            println!("{seconds:5} s: {}", halves.join(" | "));
        }
    }

    #[test]
    #[ignore = "times each shot's match, optimised, on a quiet machine: --ignored --nocapture"]
    fn the_films_matches_are_timed() {
        const WINDOW: f64 = 0.5;
        let film = film("timed");
        let mut runner = None;
        for shot in &film.reel.shots {
            if shot.at.is_some() {
                runner = Some(Staged::of(shot).runner(&film.config));
            }
            let runner = runner.as_mut().expect("the first has its moment");
            let mut took = vec![0.0; (shot.seconds / WINDOW).ceil() as usize];
            let ticks = shot.pace.ran(shot.seconds) * f64::from(Ticks::RATE);
            for tick in 0..ticks.round() as u32 {
                let begun = std::time::Instant::now();
                take::step(runner);
                let at = shot.pace.second(f64::from(tick) / f64::from(Ticks::RATE));
                let window = ((at / WINDOW) as usize).min(took.len() - 1);
                took[window] += begun.elapsed().as_secs_f64();
            }
            let busy: f64 = took.iter().sum::<f64>() / shot.seconds;
            let worst = took.iter().copied().fold(0.0, f64::max) / WINDOW;
            println!(
                "{:>10}: {ticks:5.0} ticks of {:5.2} ms, busy {:3.0} %, at worst {:3.0} %",
                shot.name,
                1e3 * busy * shot.seconds / ticks,
                100.0 * busy,
                100.0 * worst
            );
        }
    }

    #[test]
    fn a_film_skipped_under_its_card_leaves_no_shot_to_come() {
        let film = film("skipped");
        let mut intro = Intro::begin(film, &Arc::new(JobPool::new(2)), None);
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
    }
}
