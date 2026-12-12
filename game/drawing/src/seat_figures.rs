//! The seats as people: one figure a seat, stood between two snapshots (`seat_place`), posed
//! from its entry alone, dressed by its look, with a shove and bonuses drawn on it; and figures
//! staged for the capture sweep. Each frame: `show`, then `charge` once posed, or `hide`.

use crate::charge_look;
use crate::figure_look::{self, FigureLook};
use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::figure_sway::{Around, Going, Sway};
use crate::seat_charge::{Charging, SeatCharge};
use crate::seat_figure::{FigureClips, FigureFrame, SeatFigure};
use crate::seat_place;
use glam::{Mat4, Quat, Vec3};
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::player_state::PlayerAction;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;
use sim::vec3::Vec3 as SimVec3;

/// A figure stood for a picture: where in ship space, facing where, in what move and how far
/// through it; holding a charge so full (none under 0), going at a share of a charge's walk;
/// wearing the bonuses of those kinds.
#[derive(Clone, Debug, PartialEq)]
pub struct Staged {
    pub feet: SimVec3,
    pub facing_deg: f64,
    pub figure_move: FigureMove,
    pub share: f32,
    pub look: i32,
    pub charge: f32,
    pub moving: f32,
    pub bonuses: Vec<i32>,
}

impl Staged {
    pub fn new(
        feet: SimVec3,
        facing_deg: f64,
        figure_move: FigureMove,
        share: f32,
        look: i32,
    ) -> Staged {
        Staged {
            feet,
            facing_deg,
            figure_move,
            share,
            look,
            charge: -1.0,
            moving: 0.0,
            bonuses: Vec::new(),
        }
    }

    /// The action its seat would be in: a charge held, else the shove's part its move draws.
    pub fn action(&self) -> PlayerAction {
        if self.charge >= 0.0 {
            PlayerAction::Charge
        } else if self.figure_move == FigureMove::Windup {
            PlayerAction::Windup
        } else if self.figure_move == FigureMove::Shove {
            PlayerAction::Active
        } else {
            PlayerAction::Idle
        }
    }
}

/// Where the client found a posed figure's parts, in its holder's space (a standing body's
/// axes, `SeatCharge`): its fists and shoulders (sparks stream off them), its chest (lines run
/// back past it), its hips and neck (bands hang between them), and the way it faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PosedParts {
    pub points: Vec<Vec3>,
    pub chest: Option<Vec3>,
    pub hips: Vec3,
    pub neck: Vec3,
    pub ahead: Vec3,
}

/// One seat's figure as it is drawn now.
#[derive(Clone, Debug)]
pub struct Person {
    pub look: FigureLook,
    pub figure: SeatFigure,
    pub charge: SeatCharge,
    pub shown: bool,
    sway: Sway,
    /// The tick the last shove it was seen taking landed on; `i32::MIN` until it is seen.
    hit_at: i32,
    look_at: i32,
    action: PlayerAction,
    charged: i32,
    fill: f32,
    moving: f32,
    seconds: f32,
}

impl Person {
    fn new(seat_look: i32, clips: &[FigureClips], seed: i32) -> Person {
        let look = FigureLook::new(seat_look);
        let figure = SeatFigure::new(&look, &clips[look.figure.min(clips.len() - 1)]);
        Person {
            look_at: figure_look_index(seat_look),
            look,
            figure,
            charge: SeatCharge::new(false, seed),
            shown: false,
            sway: Sway::new(seed as u32),
            hit_at: i32::MIN,
            action: PlayerAction::Idle,
            charged: 0,
            fill: 0.0,
            moving: 0.0,
            seconds: 0.0,
        }
    }

    /// Its bands, posed as the client found its parts: each a transform of
    /// `seat_charge::band_mesh` in its holder's space.
    pub fn bands(&self, parts: &PosedParts) -> Vec<Mat4> {
        self.charge
            .hang(parts.hips, parts.neck, parts.ahead, self.look.height)
    }
}

/// Where a figure stands: its feet at a place (in its piece's space or the world's), turned as
/// it stands, crawling in a crawl space or not, the sea's face that far over a swimmer's feet.
#[derive(Clone, Copy, Debug)]
pub struct Footing {
    pub feet: Vec3,
    pub stands: Quat,
    pub crawling: bool,
    pub sea: f32,
}

/// Every seat's figure, and the staged ones.
#[derive(Clone, Debug)]
pub struct SeatFigures {
    clips: Vec<FigureClips>,
    rules: BrawlRules,
    seats: Vec<Person>,
    aloft: Vec<bool>,
    landed: Vec<f32>,
    staged: Vec<Person>,
}

impl SeatFigures {
    /// A figure for each of so many seats; `clips` holds each figure of
    /// `figure_look::FIGURES`'s clips, in that order.
    pub fn new(clips: Vec<FigureClips>, seats: usize, rules: BrawlRules) -> SeatFigures {
        assert!(!clips.is_empty(), "no figure's clips");
        let people = (0..seats)
            .map(|seat| Person::new(seat as i32, &clips, seat as i32))
            .collect();
        SeatFigures {
            clips,
            rules,
            seats: people,
            aloft: vec![false; seats],
            landed: vec![f32::MAX; seats],
            staged: Vec::new(),
        }
    }

    /// A seat's figure, as it was last drawn.
    pub fn seat(&self, seat: usize) -> &Person {
        &self.seats[seat]
    }

    /// The staged figures, as last staged.
    pub fn staged(&self) -> &[Person] {
        &self.staged
    }

    /// Draws a seat's figure, or not: one that is out, or the one looked out of, is not.
    pub fn hide(&mut self, seat: usize) {
        let person = &mut self.seats[seat];
        person.shown = false;
        person.figure.set_shown(false);
        person.charge.hide();
        person.sway.reset();
        person.hit_at = i32::MIN;
    }

    /// A seat's figure where `footing` has it, in the move its entry has; stood up in the world,
    /// looking about by what is round it.
    pub fn show(
        &mut self,
        seat: usize,
        footing: Footing,
        entry: &Snapshot,
        around: &Around,
        seconds: f32,
    ) -> FigureFrame {
        let Footing {
            feet,
            stands,
            crawling,
            sea,
        } = footing;
        let velocity = field(entry, "vel").as_vec3();
        let speed = ((velocity.x * velocity.x) + (velocity.z * velocity.z)).sqrt() as f32;
        let mut figure_move = figure_moves::of(entry, speed as f64, crawling);

        // A body that comes down on its feet gives at the knees for a moment before it stands or goes on.
        let aloft = figure_move == FigureMove::Jump || figure_move == FigureMove::Fall;
        if self.aloft[seat] && !aloft && figure_move == FigureMove::Idle {
            self.landed[seat] = 0.0;
        }

        self.aloft[seat] = aloft;
        if figure_move == FigureMove::Idle
            && self.landed[seat] < figure_moves::LAND_SECONDS
            && speed < figure_moves::WALK_FROM as f32
        {
            figure_move = FigureMove::Land;
        }

        self.landed[seat] = if figure_move == FigureMove::Land || figure_move == FigureMove::Idle {
            self.landed[seat] + seconds
        } else {
            f32::MAX
        };
        let rules = &self.rules;
        let person = &mut self.seats[seat];
        person.shown = true;
        let mut frame = person
            .figure
            .show(feet, stands, figure_move, speed, sea, seconds);

        // A body held in a hit-stop is drawn going as the knock it holds back will send it: its
        // lean and its recoil start on the tick the shove lands.
        let held = field(entry, "hitstop").as_i32() > 0;
        let going = crate::axes::point(if held {
            field(entry, "held_vel").as_vec3()
        } else {
            velocity
        });
        let hit_at = field(entry, "last_hit_at").as_i32();
        let hit =
            (person.hit_at != i32::MIN && hit_at >= 0 && hit_at != person.hit_at).then_some(going);
        person.hit_at = hit_at;
        let swayed = person.sway.step(
            &Going {
                figure_move: frame.figure_move,
                feet,
                turn: person.figure.turn(),
                stands,
                height: person.figure.height(),
                velocity: going,
                hit,
                still: figure_move == FigureMove::Idle && speed < figure_moves::WALK_FROM as f32,
            },
            around,
            seconds,
        );

        // Turned about its feet, or a swimmer about its collar, which stays at the sea's face.
        let root = frame.transform.w_axis.truncate();
        let pivot = if frame.afloat {
            root + (person.figure.turn() * Vec3::Y * person.figure.collar(frame.figure_move))
        } else {
            root
        };
        frame.transform = Mat4::from_translation(pivot)
            * Mat4::from_quat(swayed.tilt)
            * Mat4::from_translation(-pivot)
            * frame.transform;
        frame.bend = swayed.bend;
        person.action = charge_look::action(entry);
        person.charged = field(entry, "charge").as_i32();
        person.fill = charge_look::filled(entry, rules);
        person.moving = charge_look::moving(person.action, speed as f64, rules.charge_walk);
        person.seconds = seconds;
        person
            .charge
            .wear(field(entry, "bonuses").as_ints().iter().copied());
        frame
    }

    /// The shove coming on a seat shown this frame, once its skeleton is posed: its hands'
    /// glow, its sparks and lines (`SeatCharge`). Its bands are `Person::bands`.
    pub fn charge(&mut self, seat: usize, parts: &PosedParts) {
        let person = &mut self.seats[seat];
        person.charge.show(
            Charging {
                action: person.action,
                charge: person.charged,
                fill: person.fill,
                moving: person.moving,
            },
            person.seconds,
            &parts.points,
            parts.chest,
        );
    }

    /// Stands figures for a picture at places of hers, each a still of a move, in her ship space
    /// (none clears the stage); `within` says whether a point of hers is inside her. Each figure's
    /// frame, and whether it stands inside.
    pub fn stage(
        &mut self,
        staged: &[Staged],
        within: impl Fn(SimVec3) -> bool,
        sea: f32,
        seconds: f32,
    ) -> Vec<(FigureFrame, bool)> {
        let mut frames = Vec::new();
        for (at, one) in staged.iter().enumerate() {
            let look = figure_look_index(one.look);
            if at < self.staged.len() && figure_look_index(self.staged[at].look_at) != look {
                self.staged[at] = Person::new(one.look, &self.clips, at as i32);
            } else if at >= self.staged.len() {
                self.staged
                    .push(Person::new(one.look, &self.clips, at as i32));
            }

            let stands = seat_place::stands(Up::Deck as i32, one.facing_deg.to_radians());
            let inside = within(one.feet + SimVec3::new(0.0, 0.9, 0.0));
            let person = &mut self.staged[at];
            person.shown = true;
            let frame = person.figure.pose(
                crate::axes::point(one.feet),
                stands,
                one.figure_move,
                one.share,
                sea,
            );
            let full = Ticks::from_seconds(self.rules.charge_full);
            person.action = one.action();
            person.charged = if one.charge >= 0.0 { full } else { 0 };
            person.fill = one.charge.max(0.0);
            person.moving = one.moving;
            person.seconds = seconds;
            person.charge.wear(one.bonuses.iter().copied());
            frames.push((frame, inside));
        }

        for person in self.staged.iter_mut().skip(staged.len()) {
            person.shown = false;
            person.figure.set_shown(false);
            person.charge.hide();
        }

        frames
    }

    /// The shove coming on a staged figure, once its skeleton is posed.
    pub fn charge_staged(&mut self, at: usize, parts: &PosedParts) {
        let person = &mut self.staged[at];
        person.charge.show(
            Charging {
                action: person.action,
                charge: person.charged,
                fill: person.fill,
                moving: person.moving,
            },
            person.seconds,
            &parts.points,
            parts.chest,
        );
    }
}

/// A look by its seat: any seat a round on is the same person.
fn figure_look_index(look: i32) -> i32 {
    look.rem_euclid(figure_look::ROUND)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seat_figure::tests::clips;
    use sim::player_state::{PlayerBody, PlayerState};

    fn rules() -> BrawlRules {
        BrawlRules::default()
    }

    #[test]
    fn a_body_that_comes_down_standing_lands_and_then_stands() {
        let mut figures = SeatFigures::new(vec![clips(); 7], 2, rules());
        let mut seat = PlayerState::new(1);
        seat.body = PlayerBody::Airborne;
        let frame = figures.show(
            1,
            Footing {
                feet: Vec3::ZERO,
                stands: Quat::IDENTITY,
                crawling: false,
                sea: 1.0,
            },
            &seat.to_dict(),
            &Around::default(),
            0.05,
        );
        assert_eq!(frame.figure_move, FigureMove::Fall);
        seat.body = PlayerBody::Grounded;
        let frame = figures.show(
            1,
            Footing {
                feet: Vec3::ZERO,
                stands: Quat::IDENTITY,
                crawling: false,
                sea: 1.0,
            },
            &seat.to_dict(),
            &Around::default(),
            0.05,
        );
        assert_eq!(frame.figure_move, FigureMove::Land);
        for _ in 0..10 {
            figures.show(
                1,
                Footing {
                    feet: Vec3::ZERO,
                    stands: Quat::IDENTITY,
                    crawling: false,
                    sea: 1.0,
                },
                &seat.to_dict(),
                &Around::default(),
                0.05,
            );
        }

        let frame = figures.show(
            1,
            Footing {
                feet: Vec3::ZERO,
                stands: Quat::IDENTITY,
                crawling: false,
                sea: 1.0,
            },
            &seat.to_dict(),
            &Around::default(),
            0.05,
        );
        assert_eq!(frame.figure_move, FigureMove::Idle);
    }

    #[test]
    fn on_her_heeled_deck_a_figure_stands_up_in_the_world() {
        let mut figures = SeatFigures::new(vec![clips(); 7], 1, rules());
        let seat = PlayerState::new(0);
        // She lies 25° over: the world's up, in her space, 25° off her deck's.
        let up = Quat::from_rotation_x(25f32.to_radians()) * Vec3::Y;
        let around = Around {
            up,
            ..Around::default()
        };
        let frame = figures.show(
            0,
            Footing {
                feet: Vec3::new(1.0, 0.0, 2.0),
                stands: Quat::IDENTITY,
                crawling: false,
                sea: 1.0,
            },
            &seat.to_dict(),
            &around,
            0.05,
        );
        let stood = frame.transform.transform_vector3(Vec3::Y).normalize();
        assert!(stood.angle_between(up) < 3f32.to_radians(), "{stood}");
        assert!(
            (frame.transform.w_axis.truncate() - Vec3::new(1.0, 0.0, 2.0)).length() < 1e-5,
            "turned about its feet"
        );
    }

    #[test]
    fn a_shove_landing_throws_it_and_one_seen_already_does_not() {
        let mut figures = SeatFigures::new(vec![clips(); 7], 1, rules());
        let mut seat = PlayerState::new(0);
        seat.last_hit_at = 40;
        seat.last_hit_by = 3;
        let show = |figures: &mut SeatFigures, seat: &PlayerState| {
            figures.show(
                0,
                Footing {
                    feet: Vec3::ZERO,
                    stands: Quat::IDENTITY,
                    crawling: false,
                    sea: 1.0,
                },
                &seat.to_dict(),
                &Around::default(),
                1.0 / 60.0,
            )
        };
        // Shown first with a shove taken before: nothing thrown.
        for _ in 0..6 {
            let frame = show(&mut figures, &seat);
            assert_eq!(frame.bend.spine, Quat::IDENTITY);
        }

        // A shove lands, held in its hit-stop: thrown the way the knock it holds back goes.
        seat.last_hit_at = 90;
        seat.hitstop = 3;
        seat.held_vel = sim::vec3::Vec3::new(-8.0, 0.0, 0.0);
        let mut frame = show(&mut figures, &seat);
        for _ in 0..4 {
            frame = show(&mut figures, &seat);
        }
        assert!(frame.bend.spine.angle_between(Quat::IDENTITY) > 10f32.to_radians());
    }

    #[test]
    fn a_charge_held_glows_and_sparks_and_its_bonuses_are_banded() {
        let mut figures = SeatFigures::new(vec![clips(); 7], 1, rules());
        let mut seat = PlayerState::new(0);
        seat.action = PlayerAction::Charge;
        seat.charge = 60;
        seat.bonuses = vec![1, 0];
        let parts = PosedParts {
            points: vec![Vec3::new(0.3, 1.0, 0.2), Vec3::new(0.3, 1.0, -0.2)],
            chest: Some(Vec3::new(0.0, 1.3, 0.0)),
            hips: Vec3::new(0.0, 1.0, 0.0),
            neck: Vec3::new(0.0, 1.5, 0.0),
            ahead: Vec3::X,
        };
        for _ in 0..20 {
            figures.show(
                0,
                Footing {
                    feet: Vec3::ZERO,
                    stands: Quat::IDENTITY,
                    crawling: false,
                    sea: 1.0,
                },
                &seat.to_dict(),
                &Around::default(),
                1.0 / 60.0,
            );
            figures.charge(0, &parts);
        }

        let person = figures.seat(0);
        assert!(person.charge.hands_glow() > 0.7);
        assert!(!person.charge.sparks.is_empty());
        let kinds: Vec<i32> = person.charge.bands().iter().map(|band| band.kind).collect();
        assert_eq!(kinds, [1, 0]);
        assert_eq!(person.bands(&parts).len(), 2);
        figures.hide(0);
        assert_eq!(figures.seat(0).charge.hands_glow(), 0.0);
    }

    #[test]
    fn a_stage_is_stood_and_cleared() {
        let mut figures = SeatFigures::new(vec![clips(); 7], 1, rules());
        let staged = vec![
            Staged::new(SimVec3::new(1.0, 0.0, 0.0), 90.0, FigureMove::Shove, 0.5, 3),
            Staged::new(SimVec3::new(2.0, 0.0, 0.0), 0.0, FigureMove::Idle, 0.0, 4),
        ];
        let frames = figures.stage(&staged, |_| true, 1.0, 0.0);
        assert_eq!(frames.len(), 2);
        assert!(frames[0].1);
        assert_eq!(frames[0].0.clips[0].clip, FigureMove::Shove);
        assert_eq!(figures.staged()[0].look, FigureLook::new(3));
        figures.stage(&staged[..1], |_| false, 1.0, 0.0);
        assert!(!figures.staged()[1].shown);
    }
}
