//! The seats as people. Each frame: `show`, then `charge` once posed, or `hide`.

use crate::charge_look;
use crate::figure_look::FigureLook;
use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::figure_sway::{Around, Going, Sway};
use crate::seat_charge::{Charging, SeatCharge};
use crate::seat_figure::{FigureClips, FigureFrame, SeatFigure};
use glam::{Mat4, Quat, Vec3};
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::snapshot_field::{field, Snapshot};

/// In its holder's space (a standing body's axes, `SeatCharge`), as the client found them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PosedParts {
    /// Fists and shoulders: sparks stream off them.
    pub points: Vec<Vec3>,
    pub chest: Option<Vec3>,
    pub hips: Vec3,
    pub neck: Vec3,
    pub ahead: Vec3,
}

#[derive(Clone, Debug)]
pub struct Person {
    pub look: FigureLook,
    pub figure: SeatFigure,
    pub charge: SeatCharge,
    pub shown: bool,
    sway: Sway,
    /// The tick of the last shove seen landing; `i32::MIN` until one is seen.
    hit_at: i32,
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

    /// Each a transform of `seat_charge::band_mesh` in its holder's space.
    pub fn bands(&self, parts: &PosedParts) -> Vec<Mat4> {
        self.charge
            .hang(parts.hips, parts.neck, parts.ahead, self.look.height)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Footing {
    /// In its piece's space or the world's.
    pub feet: Vec3,
    pub stands: Quat,
    pub crawling: bool,
    /// The sea's face over a swimmer's feet.
    pub sea: f32,
}

#[derive(Clone, Debug)]
pub struct SeatFigures {
    rules: BrawlRules,
    seats: Vec<Person>,
    aloft: Vec<bool>,
    landed: Vec<f32>,
}

impl SeatFigures {
    /// `clips` holds each of `figure_look::FIGURES`'s clips, in that order.
    pub fn new(clips: Vec<FigureClips>, seats: usize, rules: BrawlRules) -> SeatFigures {
        assert!(!clips.is_empty(), "no figure's clips");
        let people = (0..seats)
            .map(|seat| Person::new(seat as i32, &clips, seat as i32))
            .collect();
        SeatFigures {
            rules,
            seats: people,
            aloft: vec![false; seats],
            landed: vec![f32::MAX; seats],
        }
    }

    pub fn seat(&self, seat: usize) -> &Person {
        &self.seats[seat]
    }

    /// For a seat that is out, or the one looked out of.
    pub fn hide(&mut self, seat: usize) {
        let person = &mut self.seats[seat];
        person.shown = false;
        person.figure.set_shown(false);
        person.charge.hide();
        person.sway.reset();
        person.hit_at = i32::MIN;
    }

    /// Stood up in the world, looking about by what is round it.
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

        // Come down on its feet, it gives at the knees a moment before it stands or goes on.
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

        // In a hit-stop, drawn going as the held knock will send it: the recoil starts on landing.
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

    /// Once its skeleton is posed; its bands are `Person::bands`.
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
        // A shove taken before it was first shown throws nothing.
        for _ in 0..6 {
            let frame = show(&mut figures, &seat);
            assert_eq!(frame.bend.spine, Quat::IDENTITY);
        }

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
        assert!(!person.charge.sparks.is_empty());
        let kinds: Vec<i32> = person.charge.bands().iter().map(|band| band.kind).collect();
        assert_eq!(kinds, [1, 0]);
        assert_eq!(person.bands(&parts).len(), 2);
        figures.hide(0);
        assert!(figures.seat(0).charge.sparks.is_empty());
    }
}
