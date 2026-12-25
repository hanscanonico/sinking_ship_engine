//! The film's own people: who they are, and what each does in a shot, as its reel says (ADR 0369).

use super::looks::wander;
use super::props::Held;
use super::reel::turned;
use super::reel::{placed, On};
use crate::extras::{Acted, Gone, Playing, Regard};
use crate::grasp::{Reach, Toward};
use drawing::figure_look::{Beard, Costume, FigureLook, HAIR_STYLES, KNITTED, PEAKED, POMPADOUR};
use drawing::figure_sway::Bend;
use glam::{Mat4, Quat, Vec3, Vec4};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Metres over its feet a standing person's eyes are, and ahead of them.
const EYES: f32 = 1.60;
const EYES_AHEAD: f32 = 0.09;
/// Seconds a walk takes to get going, and to stop.
const GETS_GOING: f64 = 0.35;
/// Metres before and after a corner over which one turns it.
const TURNS: f32 = 0.4;
/// Seconds in which eyes are on what a head yet turns to.
const EYES_TAKE: f64 = 0.14;
/// Seconds between two blinks, near enough, and the seconds one takes.
const BLINKS: f32 = 3.7;
const BLINK: f32 = 0.19;
/// Radians a trunk and a head are never still by, as a rule, and a shiver at its worst.
const SWAYS: [f32; 2] = [0.008, 0.018];
const SHIVER: [f32; 2] = [0.007, 0.016];

/// A seat's own look, but for what is told.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Person {
    /// The seat whose figure, face and clothes it has.
    pub like: i32,
    pub outfit: Option<Outfit>,
    pub hat: Option<Hat>,
    pub muffler: Option<[f32; 3]>,
    pub lifebelt: bool,
    /// Its bare hair as the sea left it: a slender woman's or a man's; and its collar gone.
    pub soaked: bool,
    /// A suit's tie a dress bow, in the tie's colour.
    pub bow: bool,
    /// Its buttons and badge.
    pub gilt: bool,
    /// Its cloths keep the seat's own checks and stripes.
    pub figured: bool,
    /// Gamma rgb: coat or blouse, trousers or skirt, shirt, waistcoat, tie, hat, hair.
    pub coat: Option<[f32; 3]>,
    pub trousers: Option<[f32; 3]>,
    pub shirt: Option<[f32; 3]>,
    pub vest: Option<[f32; 3]>,
    pub tie: Option<[f32; 3]>,
    pub cloth: Option<[f32; 3]>,
    pub hair: Option<[f32; 3]>,
    /// Of `HAIR_STYLES`.
    pub hair_style: Option<usize>,
    pub beard: Option<Whiskers>,
    pub moustache: Option<bool>,
    /// 0 young, 1 grown, 2 old.
    pub age: Option<i32>,
    /// Of the tallest there is.
    pub height: Option<f32>,
    /// 0 to 1: reddened by the cold.
    pub flush: Option<f32>,
    /// Linear, times its skin's own colour; its irises'.
    pub complexion: Option<[f32; 3]>,
    pub iris: Option<[f32; 3]>,
    /// Its jaw, nose, cheeks and chin: which of `figure_look::FACES`' each, -1 none.
    pub features: Option<[i32; 4]>,
    /// The face made for its figure in the film, in the place of those.
    pub sculpted: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outfit {
    Hand,
    Jacket,
    Suit,
    Greatcoat,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Hat {
    Bare,
    /// A cap, a bowler or a lady's hat, as it is dressed.
    Own,
    Peaked,
    Knitted,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Whiskers {
    Shaven,
    Shadow,
    Stubble,
    Short,
    Full,
}

impl Person {
    pub fn look(&self) -> FigureLook {
        let mut look = FigureLook::new(self.like);
        let dyed = |to: &mut Vec4, told: Option<[f32; 3]>| {
            if let Some(told) = told {
                *to = Vec3::from(told).extend(1.0);
            }
        };
        if let (Some(outfit), false) = (self.outfit, look.is_woman) {
            look.outfit = match outfit {
                Outfit::Hand => "Hand",
                Outfit::Suit => "Suit",
                Outfit::Jacket | Outfit::Greatcoat => "Jacket",
            };
            look.feet = if outfit == Outfit::Suit {
                "Shoes"
            } else {
                "Boots"
            };
            look.waistcoat = outfit == Outfit::Hand && self.vest.is_some();
            look.braces = outfit == Outfit::Hand && !look.waistcoat;
            if outfit == Outfit::Suit {
                look.lower = look.upper;
            }
        }
        dyed(&mut look.upper, self.coat);
        dyed(&mut look.lower, self.trousers);
        dyed(&mut look.shirt, self.shirt);
        if look.outfit == "Suit" {
            look.vest = look.upper;
        }
        dyed(&mut look.vest, self.vest);
        dyed(&mut look.tie, self.tie);
        dyed(&mut look.cloth, self.cloth);
        dyed(&mut look.hair, self.hair);
        dyed(&mut look.complexion, self.complexion);
        dyed(&mut look.iris, self.iris);
        if let Some(hat) = self.hat {
            look.cap = hat != Hat::Bare;
        }
        let style = self.hair_style.and_then(|at| HAIR_STYLES.get(at));
        look.hair_style = match style {
            _ if look.is_woman => POMPADOUR,
            Some(style) => style,
            None => look.hair_style,
        };
        if let Some(beard) = self.beard {
            look.beard = match beard {
                Whiskers::Shaven => Beard::Shaven,
                Whiskers::Shadow => Beard::Shadow,
                Whiskers::Stubble => Beard::Stubble,
                Whiskers::Short => Beard::Short,
                Whiskers::Full => Beard::Full,
            };
        }
        look.moustached = self.moustache.unwrap_or(look.moustached) && !look.is_woman;
        if let Some(age) = self.age {
            look.skin = age.clamp(0, 2) + if look.is_woman { 3 } else { 0 };
        }
        look.height = self.height.unwrap_or(look.height);
        look.flush = self.flush.unwrap_or(look.flush);
        if let Some(features) = self.features {
            look.take_features(features);
        }
        if self.sculpted {
            look.take_features([-1; 4]);
        }
        look.costume = Some(Costume {
            greatcoat: self.outfit == Some(Outfit::Greatcoat) && !look.is_woman,
            hat: match self.hat {
                Some(Hat::Peaked) => Some(PEAKED),
                Some(Hat::Knitted) => Some(KNITTED),
                _ => None,
            },
            muffler: self.muffler.map(|told| Vec3::from(told).extend(1.0)),
            lifebelt: self.lifebelt,
            plain: !self.figured,
            gilt: self.gilt,
            bow: self.bow,
            soaked: self.soaked,
            sculpted: self.sculpted,
        });
        look
    }
}

/// One of them in a shot. Seconds are the shot's own.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extra {
    /// Of the reel's `people`.
    pub who: String,
    /// Its feet, in the shot's space; brought to her floor where one is within a step.
    pub at: [f32; 3],
    /// Degrees from her bow toward starboard.
    pub faces: f32,
    #[serde(default)]
    pub walks: Vec<Walk>,
    #[serde(default)]
    pub turns: Vec<Turned>,
    /// Idle till the first.
    #[serde(default)]
    pub plays: Vec<Played>,
    #[serde(default)]
    pub regards: Vec<Regarded>,
    /// Its face at moments, eased between.
    #[serde(default)]
    pub face: Vec<Made>,
    /// How much of the way from her deck's own upright to the world's it stands.
    #[serde(default = "upright")]
    pub upright: f32,
    /// From when, and over how long, it goes over to her deck's own: it has fallen on it.
    #[serde(default)]
    pub lies: Option<[f64; 2]>,
    /// 0 to 1.
    #[serde(default)]
    pub wet: f32,
    /// 0 to 1: how it shakes with cold, by fits.
    #[serde(default)]
    pub shivers: f32,
    #[serde(default)]
    pub holds: Vec<Held>,
    #[serde(default)]
    pub grasps: Vec<Grasp>,
    /// Where it is put, whatever floor is near.
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub inside: Option<bool>,
    /// How thick its breath shows, 1 as out in the cold; none tells by `inside`.
    #[serde(default)]
    pub breath: Option<f32>,
    /// From when to when it breathes out, as a word goes; none is its own calm breath.
    #[serde(default)]
    pub blows: Vec<[f64; 2]>,
    /// Which of her pieces it is on, whatever the shot is; none is where the shot is.
    #[serde(default)]
    pub piece: Option<usize>,
    /// Which of the shot's boats it is in, told from its middle; what it regards is not.
    #[serde(default)]
    pub rides: Option<usize>,
}

/// From where it stands, straight from point to point.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walk {
    pub from: f64,
    pub seconds: f64,
    #[serde(default)]
    pub through: Vec<[f32; 3]>,
    pub to: [f32; 3],
    #[serde(default = "walks")]
    pub how: String,
    /// Its gait at this rate, as up a stair; none goes by the ground it covers.
    #[serde(default)]
    pub rate: Option<f32>,
    /// It slides or falls there instead, gathering way, facing as it did and moving as it `plays`.
    #[serde(default)]
    pub slides: bool,
}

impl Walk {
    /// Whether that one begins as this ends: it never stops between them.
    fn goes_on_in(&self, next: &Walk) -> bool {
        let apart = next.from - (self.from + self.seconds.max(0.1));
        !self.slides && !next.slides && apart.abs() < 0.02
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turned {
    pub from: f64,
    pub seconds: f64,
    pub faces: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Played {
    pub from: f64,
    pub clip: String,
    /// Seconds it takes over in; 0 cuts, as at a shot's first frame.
    #[serde(default = "takes_over")]
    pub over: f64,
    #[serde(default = "one")]
    pub rate: f32,
    /// Seconds into the clip.
    #[serde(default)]
    pub start: f32,
    /// It stays at the clip's end, not beginning again.
    #[serde(default)]
    pub once: bool,
}

/// What a hand is brought to from a moment on, whatever its clip does with it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grasp {
    pub from: f64,
    #[serde(default = "takes_over")]
    pub over: f64,
    pub by: Side,
    /// None lets go: its clip has it again, turned if `ways` are told.
    #[serde(default)]
    pub on: Option<Hold>,
    /// The way its fingers go and its palm looks, in `on`'s space; with none in its breast's own.
    #[serde(default)]
    pub ways: Option<[[f32; 3]; 2]>,
    /// The clip whose fingers it has.
    #[serde(default)]
    pub shape: Option<String>,
    /// The way its elbow is out, to its own left, up and ahead; none the one its clip has.
    #[serde(default)]
    pub elbow: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

/// Where the middle of a palm goes. Another extra is one before it in the shot's list.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Hold {
    /// In the space it is in itself.
    Point([f32; 3]),
    /// Of one of the shot's props, in that part's own space: it goes and turns with it.
    Prop { prop: usize, at: [f32; 3] },
    /// Metres toward that hand's thumb, along its fingers and out of its palm.
    Hand {
        extra: usize,
        hand: Side,
        #[serde(default)]
        off: [f32; 3],
    },
    /// So far along that arm, 1 at its elbow and 2 at its wrist; `off` by its axes as it hangs.
    Arm {
        extra: usize,
        arm: Side,
        along: f32,
        #[serde(default)]
        off: [f32; 3],
    },
    /// Metres to that one's left, up and ahead of its breast's joint; its own with none named.
    Breast {
        #[serde(default)]
        extra: Option<usize>,
        breast: [f32; 3],
    },
    /// The same of a mouth, wherever that head looks.
    Mouth {
        #[serde(default)]
        extra: Option<usize>,
        mouth: [f32; 3],
    },
}

impl Grasp {
    fn reach(&self, seconds: f64, (on, her): (On, Mat4), props: &[Mat4]) -> Reach {
        let part = |prop: usize| props.get(prop).copied().unwrap_or(her);
        let ways = self.ways.map(|ways| match self.on {
            Some(Hold::Point(_)) => ways.map(|way| turned(on, way, her)),
            Some(Hold::Prop { prop, .. }) => {
                ways.map(|way| part(prop).transform_vector3(way.into()))
            }
            _ => ways.map(Vec3::from),
        });
        Reach {
            to: match self.on {
                None => Toward::Own,
                Some(Hold::Point(at)) => Toward::Point(placed(on, at, her)),
                Some(Hold::Prop { prop, at }) => {
                    Toward::Point(part(prop).transform_point3(at.into()))
                }
                Some(Hold::Hand { extra, hand, off }) => Toward::Hand {
                    of: extra,
                    side: hand as usize,
                    off: off.into(),
                },
                Some(Hold::Arm {
                    extra,
                    arm,
                    along,
                    off,
                }) => Toward::Arm {
                    of: extra,
                    side: arm as usize,
                    along,
                    off: off.into(),
                },
                Some(Hold::Breast { extra, breast }) => Toward::Breast {
                    of: extra,
                    off: breast.into(),
                },
                Some(Hold::Mouth { extra, mouth }) => Toward::Mouth {
                    of: extra,
                    off: mouth.into(),
                },
            },
            share: taken(seconds - self.from, self.over),
            ways,
            shape: self.shape.clone(),
            elbow: self.elbow.map(Vec3::from),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regarded {
    pub from: f64,
    #[serde(default = "takes_over")]
    pub over: f64,
    /// None looks ahead again.
    #[serde(default)]
    pub on: Option<Sight>,
    #[serde(default = "one")]
    pub share: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Sight {
    /// In the shot's space.
    Point([f32; 3]),
    /// Another of the shot's extras, by its place in the list.
    Extra { extra: usize },
}

/// The ways its face goes at a moment; those left out are 0.
#[derive(Clone, Debug, Deserialize)]
pub struct Made {
    pub at: f64,
    #[serde(flatten)]
    pub ways: BTreeMap<String, f32>,
}

fn upright() -> f32 {
    0.9
}

fn walks() -> String {
    "Walk".into()
}

fn takes_over() -> f64 {
    0.4
}

fn one() -> f32 {
    1.0
}

pub fn eased(share: f64) -> f32 {
    let share = share.clamp(0.0, 1.0) as f32;
    share * share * (3.0 - 2.0 * share)
}

/// How far in is what began `since` seconds ago; over none, all of it on the frame it begins.
fn taken(since: f64, over: f64) -> f32 {
    if over > 0.0 {
        eased(since / over)
    } else {
        1.0
    }
}

/// Where it stands, the degrees it faces, the metres it has walked, and its gaits by share.
struct Stance<'a> {
    at: Vec3,
    faces: f32,
    walked: f32,
    walking: Vec<(&'a Walk, f32)>,
}

fn toward(from: f32, to: f32, share: f32) -> f32 {
    from + ((to - from + 180.0).rem_euclid(360.0) - 180.0) * share
}

fn stretches(points: &[[f32; 3]]) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
    let pairs = points.windows(2);
    pairs.map(|pair| (pair[0].into(), pair[1].into()))
}

fn far(points: &[[f32; 3]]) -> f32 {
    stretches(points).map(|(from, to)| from.distance(to)).sum()
}

fn along(points: &[[f32; 3]], metres: f32) -> Vec3 {
    let mut left = metres.max(0.0);
    for (from, to) in stretches(points) {
        let long = from.distance(to);
        if left < long {
            return from.lerp(to, left / long);
        }
        left -= long;
    }
    points.last().copied().unwrap_or_default().into()
}

impl Extra {
    fn stance(&self, seconds: f64) -> Stance<'_> {
        let mut now = Stance {
            at: self.at.into(),
            faces: self.faces,
            walked: 0.0,
            walking: Vec::new(),
        };
        for (index, walk) in self.walks.iter().enumerate() {
            if walk.from > seconds {
                break;
            }
            let points = [&[now.at.to_array()], &walk.through[..], &[walk.to]].concat();
            let gone = seconds - walk.from;
            let all = walk.seconds.max(0.1);
            now.walking.clear();
            if walk.slides {
                now.at = along(&points, far(&points) * (gone / all).min(1.0).powi(2) as f32);
                continue;
            }
            let before = index.checked_sub(1).map(|at| &self.walks[at]);
            let led = before.filter(|before| before.goes_on_in(walk));
            let followed = self.walks.get(index + 1);
            let followed = followed.is_some_and(|next| walk.goes_on_in(next));
            // It gets going and stops over the same short while, whatever the way's length.
            let ends = GETS_GOING.min(all * 0.5);
            let starts = if led.is_some() { 0.0 } else { ends };
            let stops = if followed { 0.0 } else { ends };
            let even = 1.0 / (all - (starts + stops) * 0.5);
            let share = if gone >= all {
                1.0
            } else if gone < starts {
                even * gone * gone / (2.0 * starts)
            } else if gone > all - stops {
                let left = all - gone;
                1.0 - even * left * left / (2.0 * stops)
            } else {
                even * (gone - starts * 0.5)
            } as f32;
            let walked = far(&points) * share;
            now.walked += walked;
            now.at = along(&points, walked);
            let way = along(&points, walked + TURNS) - along(&points, walked - TURNS);
            if way.length_squared() > 1e-4 {
                let heading = way.z.atan2(way.x).to_degrees();
                now.faces = toward(now.faces, heading, eased(gone / 0.5));
            }
            let left = if followed { all } else { all - gone };
            let still = (left / ends).clamp(0.0, 1.0) as f32;
            let begun = (gone / ends).min(1.0) as f32;
            if gone >= all && !followed {
                continue;
            }
            if let Some(led) = led.filter(|_| begun < 1.0) {
                now.walking.push((led, still));
            }
            now.walking.push((walk, begun.min(still)));
        }
        for turn in self.turns.iter().filter(|turn| turn.from <= seconds) {
            let share = eased((seconds - turn.from) / turn.seconds.max(0.05));
            now.faces = toward(now.faces, turn.faces, share);
        }
        now
    }

    /// In the shot's space.
    pub fn feet(&self, seconds: f64) -> Vec3 {
        self.stance(seconds).at
    }

    /// Its eyes as it stands at its ease.
    pub fn eyes(&self, seconds: f64, on: On, her: Mat4) -> Vec3 {
        let stance = self.stance(seconds);
        let feet = placed(on, stance.at.to_array(), her);
        let (up, ahead) = self.stands(seconds, stance.faces, on, her);
        feet + up * EYES + ahead * EYES_AHEAD
    }

    fn stands(&self, seconds: f64, faces: f32, on: On, her: Mat4) -> (Vec3, Vec3) {
        let (along, across) = (faces.to_radians().cos(), faces.to_radians().sin());
        let ahead = Vec3::new(along, 0.0, across);
        match on {
            On::Sea => (Vec3::Y, ahead),
            On::Her => {
                let up = her.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
                let fallen = self
                    .lies
                    .filter(|lies| lies[0] <= seconds)
                    .map_or(0.0, |lies| taken(seconds - lies[0], lies[1]));
                let upright = self.upright * (1.0 - fallen);
                (
                    up.lerp(Vec3::Y, upright).normalize_or(Vec3::Y),
                    her.transform_vector3(ahead).normalize_or(ahead),
                )
            }
        }
    }

    /// `index` its place in the shot's list; the space it is in and the shot's; `eyes` another's.
    pub fn acted(
        &self,
        (who, index): (usize, usize),
        seconds: f64,
        ((on, her), shots): ((On, Mat4), (On, Mat4)),
        props: &[Mat4],
        eyes: impl Fn(usize) -> Option<Vec3>,
    ) -> Acted {
        let stance = self.stance(seconds);
        let (up, ahead) = self.stands(seconds, stance.faces, on, her);
        let t = seconds as f32;
        // No two of them breathe or blink together.
        let own = index as f32 * 1.37;
        let mut plays = vec![Playing {
            clip: "Idle".into(),
            gone: Gone::Seconds(t + own),
            share: 1.0,
        }];
        for play in self.plays.iter().filter(|play| play.from <= seconds) {
            let gone = (seconds - play.from) as f32 * play.rate + play.start;
            plays.push(Playing {
                clip: play.clip.clone(),
                gone: if play.once {
                    Gone::Once(gone)
                } else {
                    Gone::Seconds(gone)
                },
                share: taken(seconds - play.from, play.over),
            });
        }
        for (walk, share) in stance.walking {
            let timed = |rate: f32| Gone::Seconds((seconds - walk.from) as f32 * rate + own);
            plays.push(Playing {
                clip: walk.how.clone(),
                gone: walk.rate.map_or(Gone::Metres(stance.walked + own), timed),
                share,
            });
        }
        let grasps = |side: Side| {
            let begun = self.grasps.iter();
            let begun = begun.filter(|one| one.by == side && one.from <= seconds);
            begun
                .map(|one| one.reach(seconds, (on, her), props))
                .collect()
        };
        Acted {
            who,
            feet: placed(on, stance.at.to_array(), her),
            up,
            ahead,
            plays,
            stirs: stirs(t, own, self.shivers),
            reaches: [grasps(Side::Left), grasps(Side::Right)],
            regards: self.regarded(seconds, shots, eyes),
            face: self.made(t, own),
            wet: self.wet,
            her: (on == On::Her && !self.pinned).then_some(her),
            inside: self.inside,
            nearest: 0.0,
        }
    }

    fn regarded(
        &self,
        seconds: f64,
        (on, her): (On, Mat4),
        eyes: impl Fn(usize) -> Option<Vec3>,
    ) -> Vec<Regard> {
        let begun = self.regards.iter().filter(|look| look.from <= seconds);
        let looked = |look: &Regarded| {
            let gone = seconds - look.from;
            Regard {
                at: match look.on {
                    Some(Sight::Point(at)) => Some(placed(on, at, her)),
                    Some(Sight::Extra { extra }) => eyes(extra),
                    None => None,
                },
                share: look.share,
                head: taken(gone, look.over),
                eyes: taken(gone, look.over.min(EYES_TAKE)),
            }
        };
        begun.map(looked).collect()
    }

    /// What it is told, and what a face does by itself.
    fn made(&self, t: f32, own: f32) -> Vec<(String, f32)> {
        let mut ways: BTreeMap<&str, f32> = BTreeMap::new();
        let after = self.face.partition_point(|made| made.at as f32 <= t);
        let (before, next) = (
            after.checked_sub(1).map(|at| &self.face[at]),
            self.face.get(after),
        );
        let share = match (before, next) {
            (Some(a), Some(b)) => eased((f64::from(t) - a.at) / (b.at - a.at).max(1e-3)),
            (None, Some(_)) => 1.0,
            _ => 0.0,
        };
        for (made, by) in [(before, 1.0 - share), (next, share)] {
            for (way, told) in made.iter().flat_map(|made| &made.ways) {
                *ways.entry(way).or_default() += told * by;
            }
        }
        let wide = ways.get("EyesWide").copied().unwrap_or(0.0);
        let shut = ways.entry("EyesShut").or_default();
        *shut = shut.max(blink(t + own * 2.9) * (1.0 - wide * 0.7));
        // Eyes are never quite still: they rest on a thing and hop to the next.
        let hop = wander(((t + own) * 1.15).floor() * 0.77 + 0.5, own + 3.0) * 0.16;
        ways.insert("LookLeft", hop.max(0.0));
        ways.insert("LookRight", (-hop).max(0.0));
        let ways = ways.into_iter().filter(|(_, by)| *by > 1e-3);
        ways.map(|(way, by)| (way.to_owned(), by)).collect()
    }
}

/// Nobody is ever quite still: how the trunk and the head stray, and shake with cold.
fn stirs(t: f32, own: f32, shivers: f32) -> Bend {
    let strays = |line: f32| {
        let way = |line: f32, pace: f32| wander(t * pace + own * 5.3, line + own);
        Vec3::new(
            way(line, 0.61),
            way(line + 1.0, 0.43),
            way(line + 2.0, 0.52),
        )
    };
    // A fit of it comes and goes.
    let fit = shivers * (0.45 + 0.75 * wander(t * 0.7 + own, 31.0)).clamp(0.0, 1.0);
    let shakes =
        |line: f32| Vec3::new(wander(t * 9.5, line), 0.4 * wander(t * 7.0, line), 0.0) * fit;
    let turn = |line: f32, by: usize| {
        Quat::from_scaled_axis(strays(line) * SWAYS[by] + shakes(line + own) * SHIVER[by])
    };
    Bend {
        spine: turn(41.0, 0),
        head: turn(51.0, 1),
        ..Bend::default()
    }
}

/// How shut an eye is, 0 to 1.
fn blink(t: f32) -> f32 {
    let cell = (t / BLINKS).floor();
    let start = (0.5 + 0.35 * wander(cell + 0.5, 21.0)) * BLINKS;
    let gone = (t - cell * BLINKS - start) / BLINK;
    if !(0.0..1.0).contains(&gone) {
        return 0.0;
    }
    // Shut quicker than it opens.
    if gone < 0.35 {
        gone / 0.35
    } else {
        1.0 - (gone - 0.35) / 0.65
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra(more: &str) -> Extra {
        let text = format!(r#"{{"who": "a", "at": [2, 0, 1], "faces": 0{more}}}"#);
        serde_json::from_str(&text).expect("an extra")
    }

    fn acted(extra: &Extra, seconds: f64) -> Acted {
        let sea = (On::Sea, Mat4::IDENTITY);
        let lever = Mat4::from_translation(Vec3::X) * Mat4::from_rotation_z(1.0);
        let looks = |_| Some(Vec3::Y * 9.0);
        extra.acted((3, 0), seconds, (sea, sea), &[lever], looks)
    }

    #[test]
    fn one_in_a_boat_goes_with_it_and_looks_where_the_shot_says() {
        let one = extra(r#", "rides": 0, "upright": 0, "regards": [{"from": 0, "on": [5, 5, 5]}]"#);
        let sunk = Mat4::from_translation(Vec3::NEG_Y);
        let boat = sunk * Mat4::from_rotation_x(0.2);
        let spaces = ((On::Her, boat), (On::Sea, Mat4::IDENTITY));
        let seen = one.acted((3, 0), 2.0, spaces, &[], |_| None);
        let feet = boat.transform_point3(Vec3::new(2.0, 0.0, 1.0));
        assert!(seen.feet.distance(feet) < 1e-5);
        assert!(seen.up.distance(boat.transform_vector3(Vec3::Y)) < 1e-5);
        assert_eq!(seen.regards[0].at, Some(Vec3::new(5.0, 5.0, 5.0)));
    }

    #[test]
    fn one_walks_where_it_is_told_facing_the_way_it_goes() {
        let one = extra(r#", "walks": [{"from": 1, "seconds": 4, "to": [2, 0, 7]}]"#);
        assert_eq!(acted(&one, 0.5).feet, Vec3::new(2.0, 0.0, 1.0));
        assert_eq!(acted(&one, 0.5).plays.len(), 1);
        let midway = acted(&one, 3.0);
        assert!(midway.feet.distance(Vec3::new(2.0, 0.0, 4.0)) < 1e-3);
        assert!(midway.ahead.distance(Vec3::Z) < 1e-3, "{}", midway.ahead);
        assert!(midway.plays.last().is_some_and(|play| play.share > 0.99));
        let there = acted(&one, 9.0);
        assert!(there.feet.distance(Vec3::new(2.0, 0.0, 7.0)) < 1e-5);
        assert_eq!(there.plays.len(), 1, "it stands again");
    }

    #[test]
    fn one_that_walks_on_another_way_never_stands_between_them() {
        let one = extra(
            r#", "walks": [{"from": 0, "seconds": 2, "to": [2, 0, 3], "how": "Wade"},
                {"from": 2, "seconds": 2, "to": [2, 0, 5], "how": "Scramble"}]"#,
        );
        let gaits = |seconds| {
            let plays = acted(&one, seconds).plays;
            let walks = plays.into_iter().skip(1);
            walks
                .map(|play| (play.clip, play.share))
                .collect::<Vec<_>>()
        };
        assert_eq!(gaits(1.99), [("Wade".to_owned(), 1.0)]);
        let between = gaits(2.1);
        assert_eq!(between[0], ("Wade".to_owned(), 1.0));
        assert_eq!(between[1].0, "Scramble");
        assert!((0.2..0.4).contains(&between[1].1), "{between:?}");
        assert_eq!(gaits(3.0), [("Scramble".to_owned(), 1.0)]);
        assert_eq!(gaits(4.0), []);
        let gone = |a, b| acted(&one, a).feet.distance(acted(&one, b).feet);
        assert!(gone(1.95, 2.05) > 0.09, "{}", gone(1.95, 2.05));
        assert!(gone(0.0, 2.0) - 2.0 < 1e-4 && gone(2.0, 4.0) - 2.0 < 1e-4);
    }

    #[test]
    fn one_that_falls_on_her_deck_goes_over_to_its_upright() {
        let one = extra(r#", "upright": 1, "lies": [1, 0.5]"#);
        let her = Mat4::from_rotation_z(0.6);
        let spaces = ((On::Her, her), (On::Her, her));
        let up = |seconds| one.acted((0, 0), seconds, spaces, &[], |_| None);
        let deck = her.transform_vector3(Vec3::Y);
        assert!(up(0.9).up.distance(Vec3::Y) < 1e-5);
        assert!(up(1.25).up.dot(deck) > up(1.1).up.dot(deck));
        assert!(up(1.5).up.distance(deck) < 1e-5);
    }

    #[test]
    fn one_that_slides_gathers_way_and_faces_as_it_did() {
        let one = extra(
            r#", "walks": [{"from": 1, "seconds": 2, "to": [2, 0, 9], "slides": true}],
                "plays": [{"from": 1, "clip": "Crawl"}]"#,
        );
        let ahead = acted(&one, 0.5).ahead;
        let gone = [1.0, 2.0, 3.0, 4.0].map(|seconds| acted(&one, seconds).feet.z - 1.0);
        assert!(gone[1] - 2.0 < 1e-4 && gone[1] > 1.9, "{gone:?}");
        assert_eq!((gone[0], gone[2], gone[3]), (0.0, 8.0, 8.0));
        let sliding = acted(&one, 2.5);
        assert_eq!(sliding.ahead, ahead);
        assert_eq!(sliding.plays.last().expect("a clip").clip, "Crawl");
    }

    #[test]
    fn one_goes_through_its_points_at_an_even_pace_turning_at_each() {
        let one = extra(
            r#", "walks": [{"from": 0, "seconds": 8, "through": [[6, 0, 1], [6, 0, 5]], "to": [2, 0, 5]}]"#,
        );
        let corner = acted(&one, 4.0);
        assert!(corner.feet.distance(Vec3::new(6.0, 0.0, 3.0)) < 1e-3);
        assert!(corner.ahead.distance(Vec3::Z) < 1e-3, "{}", corner.ahead);
        let (was, is) = (acted(&one, 2.4).feet, acted(&one, 2.6).feet);
        assert!((0.28..0.33).contains(&was.distance(is)), "{was} to {is}");
        assert!(acted(&one, 5.8).ahead.distance(Vec3::NEG_X) < 0.05);
        assert!(acted(&one, 9.0).feet.distance(Vec3::new(2.0, 0.0, 5.0)) < 1e-5);
    }

    /// Eased in instead, everyone stood idle for the first frames of every shot.
    #[test]
    fn what_cuts_in_with_a_shot_is_whole_on_its_first_frame() {
        let one = extra(
            r#", "plays": [{"from": 0, "clip": "SitTable", "over": 0}],
                "regards": [{"from": 0, "over": 0, "on": [9, 1, 0]}]"#,
        );
        let opens = acted(&one, 0.0);
        assert_eq!(opens.plays.last().map(|play| play.share), Some(1.0));
        assert_eq!((opens.regards[0].head, opens.regards[0].eyes), (1.0, 1.0));
    }

    #[test]
    fn a_hand_is_brought_from_one_hold_to_the_next_and_let_go() {
        let one = extra(
            r#", "grasps": [
                {"from": 0, "over": 0, "by": "right", "on": [1, 2, 3], "ways": [[0, 1, 0], [1, 0, 0]]},
                {"from": 1, "over": 1, "by": "right", "on": {"extra": 0, "hand": "left", "off": [0, 0.1, 0]}, "shape": "Hang"},
                {"from": 1, "over": 1, "by": "left", "on": {"extra": 0, "breast": [0, 0.1, 0.2]}},
                {"from": 3, "by": "right"}]"#,
        );
        let [left, right] = acted(&one, 0.5).reaches;
        assert!(left.is_empty() && right.len() == 1 && right[0].share == 1.0);
        assert!(matches!(right[0].to, Toward::Point(at) if at == Vec3::new(1.0, 2.0, 3.0)));
        let [left, right] = acted(&one, 1.5).reaches;
        assert!(matches!(left[0].to, Toward::Breast { of: Some(0), .. }));
        assert!(matches!(right[1].to, Toward::Hand { of: 0, side: 0, .. }));
        assert!((right[1].share - 0.5).abs() < 1e-5);
        assert_eq!(right[1].shape.as_deref(), Some("Hang"));
        assert!(matches!(acted(&one, 9.0).reaches[1][2].to, Toward::Own));
    }

    #[test]
    fn a_hand_on_a_lever_goes_and_turns_with_it() {
        let one = extra(
            r#", "grasps": [{"from": 0, "over": 0, "by": "left", "on": {"prop": 0, "at": [0, 1, 0]},
                "ways": [[0, 1, 0], [0, 0, 1]]}]"#,
        );
        let [left, _] = acted(&one, 0.5).reaches;
        let grip = Vec3::new(1.0 - 1f32.sin(), 1f32.cos(), 0.0);
        assert!(matches!(left[0].to, Toward::Point(at) if at.distance(grip) < 1e-5));
        let [fingers, palm] = left[0].ways.expect("its ways");
        assert!(fingers.distance(grip - Vec3::X) < 1e-5 && palm.distance(Vec3::Z) < 1e-5);
    }

    #[test]
    fn nobody_is_quite_still_and_one_that_shivers_less_so() {
        let turns = |shivers: f32| {
            let head = |frame: u16| stirs(f32::from(frame) / 60.0, 1.37, shivers).head;
            let steps = (0..600).map(|frame| head(frame).angle_between(head(frame + 1)));
            steps.fold((0.0f32, 0.0f32), |(sum, most), by| (sum + by, most.max(by)))
        };
        let (calm, cold) = (turns(0.0), turns(1.0));
        assert!(calm.0 > 0.05 && calm.1 < 0.002, "{calm:?}");
        assert!(cold.0 > 2.0 * calm.0 && cold.1 < 0.02, "{cold:?}");
    }

    #[test]
    fn a_look_goes_over_from_one_thing_to_another_and_back() {
        let one = extra(
            r#", "regards": [{"from": 1, "over": 1, "on": [9, 1, 0]},
                {"from": 3, "over": 1, "on": {"extra": 1}}, {"from": 5, "over": 1}]"#,
        );
        assert!(acted(&one, 0.5).regards.is_empty());
        let last = |seconds| {
            let looks = acted(&one, seconds).regards;
            let last = *looks.last().expect("a look");
            (looks.len(), last.at, last.head, last.eyes)
        };
        assert_eq!(last(2.5), (1, Some(Vec3::new(9.0, 1.0, 0.0)), 1.0, 1.0));
        assert_eq!(last(3.5), (2, Some(Vec3::Y * 9.0), 0.5, 1.0));
        assert_eq!(last(6.5), (3, None, 1.0, 1.0));
    }

    #[test]
    fn a_face_is_eased_between_its_moments_and_blinks_by_itself() {
        let one = extra(
            r#", "face": [{"at": 1, "MouthOpen": 0.0}, {"at": 2, "MouthOpen": 1.0, "EyesWide": 0.5}]"#,
        );
        let way = |seconds: f64, name: &str| {
            let face = acted(&one, seconds).face;
            face.iter()
                .find(|(way, _)| way == name)
                .map_or(0.0, |(_, by)| *by)
        };
        assert_eq!(way(0.5, "MouthOpen"), 0.0);
        assert!((way(1.5, "MouthOpen") - 0.5).abs() < 1e-3);
        assert!((way(7.0, "MouthOpen") - 1.0).abs() < 1e-3);
        let shut = (0..600)
            .filter(|frame| way(f64::from(*frame) / 30.0, "EyesShut") > 0.4)
            .count();
        assert!((4..60).contains(&shut), "{shut} of 600 frames");
    }

    #[test]
    fn a_person_is_dressed_as_told_over_the_seat_it_is_like() {
        let text = r#"{"like": 0, "outfit": "greatcoat", "hat": "knitted",
            "muffler": [0.4, 0.1, 0.1], "coat": [0.1, 0.1, 0.15], "beard": "stubble"}"#;
        let look = serde_json::from_str::<Person>(text)
            .expect("a person")
            .look();
        assert!(["Greatcoat", "Knitted", "Muffler", "Boots", "Teeth"]
            .iter()
            .all(|part| look.wears(part)));
        assert!(!look.wears("Cap") && !look.wears("Hand"));
        assert_eq!(look.upper, Vec4::new(0.1, 0.1, 0.15, 1.0));
        assert_eq!(look.beard, Beard::Stubble);
    }
}
