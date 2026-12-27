//! The intro (ADR 0344): a reel of shots of her sinking before the menu, skipped by any key.

pub mod billow;
pub mod boat;
pub mod boil;
mod breath;
pub mod cast;
pub mod flood;
pub mod gape;
pub mod gush;
pub mod heard;
pub mod looks;
mod motion;
pub mod pace;
pub mod plate;
pub mod plunge;
pub mod props;
mod readings;
pub mod reel;
pub mod rocket;
pub mod shear;
pub mod spaces;
pub mod sparks;
pub mod studio;
pub mod take;
pub mod torrent;
pub mod wake;

use crate::extras::Acted;
use crate::match_order::Order;
use crate::match_start::MatchStart;
use crate::people::People;
use breath::Breaths;
use cast::Person;
use drawing::swell::{Swell, Wave};
use glam::{Mat4, Vec2, Vec3};
use looks::Looks;
use plate::{Line, Plate};
use props::Props;
use readings::frames_told;
pub(crate) use readings::{clear_of_the_lens, cleared, lit, nearest};
use reel::{How, Reel, Shot, EXTRAS};
use shoal_jobs::JobPool;
use shoal_render::Renderer;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::ticks::Ticks;
use spaces::{Hers, On, MOST_BOATS};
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
pub(crate) const NEST_BELL: &str = "nest_bell";
/// Metres over its feet a standing seat's eyes are.
pub(crate) const EYES: f32 = 1.62;
/// Seconds a filament takes to glow and to go out, and the share of its kelvins it has left then.
pub(crate) const FILAMENT: f64 = 0.12;
pub(crate) const COOLED: f32 = 0.72;
/// Metres off which a rocket still lights anything.
pub(crate) const ROCKET_REACHES: f32 = 420.0;
pub(crate) const ARC_REACHES: f32 = 60.0;

pub struct Film {
    pub reel: Reel,
    pub config: Arc<MatchConfig>,
}

impl Film {
    pub fn load(
        struck: impl FnOnce(&MatchChoices, f64) -> Result<Arc<MatchConfig>, String>,
    ) -> Result<Film, String> {
        let reel = Reel::load()?;
        let mut choices = MatchChoices::new().with_seed(&reel.seed.to_string());
        choices.ship.clone_from(&reel.ship);
        choices.watch = true;
        let config = struck(&choices, reel.struck)?;
        if reel.seats() > config.seats as usize {
            return Err(format!("a cast of {} for {}", reel.seats(), config.seats));
        }
        Ok(Film { reel, config })
    }

    fn take(&self, shot: usize, pool: &Arc<JobPool>) -> MatchStart {
        let order = Order::Staged {
            config: Arc::clone(&self.config),
            staged: Staged::of(&self.reel.shots[shot]).ordered(),
        };
        MatchStart::begin(order, pool, false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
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
pub(crate) enum Turn {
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
pub(crate) struct SeaNow {
    pub(crate) swell: Swell,
    /// Only where a shot has something small afloat.
    pub(crate) fine: Vec<Wave>,
    pub(crate) second: f32,
}

pub struct Intro {
    pub(crate) film: Film,
    pool: Arc<JobPool>,
    pub(crate) stage: Stage,
    /// Into the stage; a shot's by the tick shown, so what shakes the eye is what is seen.
    pub(crate) seconds: f64,
    /// As the frame before had it.
    pub(crate) was: f64,
    /// Real seconds the shot has been up: more than its own where its match cannot keep up.
    took: f64,
    /// Those of each of its frames, told with `PROFILE=1`.
    frames: Vec<f64>,
    /// Up to which the shot's sounds were made.
    pub(crate) sounded: f64,
    /// Seconds its card was up before its first shot opened.
    carded: f64,
    /// The act of its music that plays.
    pub(crate) act: Option<String>,
    /// The shot's over the film's.
    pub(crate) looks: Looks,
    /// The reel's people as they were last dressed.
    hired: BTreeMap<String, Person>,
    /// Where the shot's extras have their eyes this frame, in the world.
    pub(crate) eyes: Vec<Vec3>,
    /// `Acted::nearest` of each, once the shot's eye was first in its place.
    pub(crate) nearest: Vec<f32>,
    pub(crate) sea: Option<SeaNow>,
    /// Where its boats are this frame, in the world.
    pub(crate) boats: [Option<Mat4>; MOST_BOATS],
    pub(crate) props: Props,
    pub(crate) torrents: Torrents,
    pub(crate) breaths: Breaths,
    /// Her half breadth by where along and up her it was asked: worked out for each only once.
    pub(crate) halves: HashMap<[u32; 2], f32>,
    pub(crate) studio: Option<Studio>,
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
            boats: [None; MOST_BOATS],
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

    pub(crate) fn sea_at(&self, at: Vec2) -> f32 {
        let sea = self.sea.as_ref();
        sea.map_or(0.0, |sea| sea.swell.height(at, sea.second))
    }

    /// As it is drawn close by, for what is small enough to show it.
    fn sea_under(&self, at: Vec2) -> f32 {
        let sea = self.sea.as_ref();
        sea.map_or(0.0, |sea| sea.swell.height_with(&sea.fine, at, sea.second))
    }

    pub(crate) fn boats_now(&self, her: Mat4) -> [Option<Mat4>; MOST_BOATS] {
        std::array::from_fn(|index| {
            let shot = self.shot()?;
            let seconds = if self.loads() { 0.0 } else { self.seconds };
            let boat = shot.boats.get(index)?;
            Some(boat.place((shot.on, her), seconds, &|at| self.sea_under(at)))
        })
    }

    pub(crate) fn shot(&self) -> Option<&Shot> {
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

    pub(crate) fn loads(&self) -> bool {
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
    pub(crate) fn act_due(&self) -> Option<&str> {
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
    pub(crate) fn step(&mut self, dt: f64, made: bool, held: Option<&str>) -> Turn {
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
    pub(crate) fn at(&mut self, tick: f64) {
        if let Stage::Shot(shot) = self.stage {
            let ran = (tick - self.from) / f64::from(Ticks::RATE);
            if !self.cut {
                self.was = self.seconds;
            }
            self.seconds = self.film.reel.shots[shot].pace.second(ran);
        }
    }

    /// The shot's extras as they stand now, each looking at `eyes` of another; none on the card.
    pub(crate) fn acted(&self, hers: &Hers, eyes: &[Vec3]) -> Vec<Acted> {
        let Some(shot) = self.shot().filter(|_| !self.loads()) else {
            return Vec::new();
        };
        let props = shot.props.iter();
        let props: Vec<Mat4> = props
            .map(|prop| prop.stands((shot.on, shot.steams), hers, self.seconds))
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
    pub(crate) fn call(&mut self, r: &mut Renderer, people: &mut People, hers: &Hers) {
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
    pub(crate) fn seen(&self) -> Option<(&Looks, On)> {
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

/// A seat's, or an extra's from `EXTRAS` up.
pub(crate) fn eyes_of(whom: usize, seats: &[Option<Vec3>], extras: &[Vec3]) -> Option<Vec3> {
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

#[cfg(test)]
mod tests {
    use super::cast::Hold;
    use super::readings::{glows, nearest};
    use super::spaces::Set;
    use super::*;
    use crate::match_start::Hookup;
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
            boats: [whole; MOST_BOATS],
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
        let flow = crate::flow::Flow::new(crate::flow::Setup {
            data_root: bots::data_root().into(),
            settings_folder: folder.clone(),
            photos: folder.clone(),
            credits: crate::flow::credits_register(),
            seed: 1,
            system_language: String::new(),
        });
        let flow = flow.expect("the flow");
        let film = Film::load(|c, at| flow.struck_config(c, at)).expect("the intro");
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
