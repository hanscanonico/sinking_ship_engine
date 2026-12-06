//! The seats as people (Unity's `SeatFigures`): one figure a seat (`SeatFigure`), stood where
//! the two snapshots have the seat between them (`seat_place`) and posed from its entry and
//! nothing else (D5) — on its feet, in the air, in the sea, on all fours in a crawl space —,
//! each dressed as its seat's look has it (`FigureLook`), a shove coming and the bonuses it has
//! drawn on it (`SeatCharge`). And the figures a picture is staged with: people stood at places
//! of hers in a move — holding a charge so full, wearing bonuses — for the capture sweep.
//!
//! Each frame, for each seat drawn: `show` (the figure: its root and its clips), then — once
//! the client has posed its skeleton — `charge` with where its fists, shoulders and chest came
//! (the sparks', lines' and bands' places); a seat not drawn is `hide`n.

use crate::charge_look;
use crate::figure_look::{self, FigureLook};
use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::seat_charge::SeatCharge;
use crate::seat_figure::{FigureClips, FigureFrame, SeatFigure};
use crate::seat_place;
use glam::{Mat4, Vec3};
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
    }

    /// A seat's figure with its feet at a place (its piece's space, or the world's — the frame
    /// is in the space they are given in), standing as given (`seat_place::stands`, under the
    /// piece's turn), in the move its entry has it in: crawling in a crawl space, the sea's face
    /// that far over a swimmer's feet (`seat_place::sea_over`).
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        seat: usize,
        feet: Vec3,
        stands: glam::Quat,
        entry: &Snapshot,
        crawling: bool,
        sea: f32,
        seconds: f32,
    ) -> FigureFrame {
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
        let frame = person
            .figure
            .show(feet, stands, figure_move, speed, sea, seconds);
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
            person.action,
            person.charged,
            person.fill,
            person.moving,
            person.seconds,
            &parts.points,
            parts.chest,
        );
    }

    /// Stands figures for a picture at places of hers, each a still of a move, in her ship
    /// space; none, and the stage is cleared. `within` says whether a point of hers is inside
    /// her (what the client lays a figure on its layers by). Each figure's frame, and whether it
    /// stands inside.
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
            person.action,
            person.charged,
            person.fill,
            person.moving,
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
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            &seat.to_dict(),
            false,
            1.0,
            0.05,
        );
        assert_eq!(frame.figure_move, FigureMove::Fall);
        seat.body = PlayerBody::Grounded;
        let frame = figures.show(
            1,
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            &seat.to_dict(),
            false,
            1.0,
            0.05,
        );
        assert_eq!(frame.figure_move, FigureMove::Land);
        for _ in 0..10 {
            figures.show(
                1,
                Vec3::ZERO,
                glam::Quat::IDENTITY,
                &seat.to_dict(),
                false,
                1.0,
                0.05,
            );
        }

        let frame = figures.show(
            1,
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            &seat.to_dict(),
            false,
            1.0,
            0.05,
        );
        assert_eq!(frame.figure_move, FigureMove::Idle);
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
                Vec3::ZERO,
                glam::Quat::IDENTITY,
                &seat.to_dict(),
                false,
                1.0,
                1.0 / 60.0,
            );
            figures.charge(0, &parts);
        }

        let person = figures.seat(0);
        assert!(person.charge.hands_glow() > 0.7);
        assert!(!person.charge.sparks.is_empty());
        assert_eq!(person.charge.bands(), &[1, 0]);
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
