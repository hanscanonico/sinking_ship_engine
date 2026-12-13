//! One seat's figure, posed by a spring-eased mix of its clips; the sim owns where it is.

use crate::figure_look::FigureLook;
use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::figure_spring::{self, Spring};
use crate::figure_sway::Bend;
use glam::{Mat4, Quat, Vec3};

/// Metres a stride of the library's own figure covers; scaled by LIBRARY_SCALES and height.
pub(crate) const WALK_STRIDE: f32 = 1.2;
pub(crate) const RUN_STRIDE: f32 = 4.2;

pub(crate) const WALK_SECONDS: f32 = 1.3333;
pub(crate) const RUN_SECONDS: f32 = 0.9333;

/// A walk is never played slower than this share of its own pace: under it the feet would hang.
pub(crate) const SLOWEST_WALK: f32 = 0.6;

/// How far under the sea's face a swimmer's collar rides, its shoulders' tops out.
pub(crate) const SWIM_LINE: f32 = 0.03;

/// Degrees a second: standing, a person turns on the spot in about half a second.
pub(crate) const TURN_STANDING: f32 = 360.0;
pub(crate) const TURN_GOING: f32 = 900.0;

/// The window-height share under which a figure takes its PART_LOD1 meshes: about 7 m off.
pub(crate) const FAR_AT: f32 = 0.22;

/// A clip weighed in under this is not drawn (nor sampled): a spring's tail, a hair of a pose.
pub(crate) const LEAST_WEIGHT: f32 = 0.01;

/// In shares of its height.
pub(crate) const TREAD_BOB: f32 = 0.025;

/// The library's figure against each of `figure_look::FIGURES` (Unity's `FigureKit.libraryScales`).
pub(crate) const LIBRARY_SCALES: [f32; 7] = [
    1.0618004, 1.0875026, 1.0637131, 1.067432, 1.0635875, 1.0862017, 1.0893475,
];

/// The baked figure faces +Z at rest (ADR 0003); a body facing nowhere faces her bow, +X.
pub(crate) fn model_turn() -> Quat {
    Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
}

/// Unity's `Mathf.Repeat`.
pub fn repeat(t: f32, length: f32) -> f32 {
    (t - (t / length).floor() * length).clamp(0.0, length)
}

/// Unity's `Mathf.MoveTowards`.
pub fn move_towards(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else {
        current + (target - current).signum() * max_delta
    }
}

/// Unity's `Mathf.InverseLerp`.
pub(crate) fn inverse_lerp(a: f32, b: f32, value: f32) -> f32 {
    if a != b {
        ((value - a) / (b - a)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Unity's `Quaternion.Angle`, degrees.
pub fn angle_between(a: Quat, b: Quat) -> f32 {
    let dot = a.dot(b).abs().min(1.0);
    if dot > 1.0 - 1e-6 {
        0.0
    } else {
        dot.acos() * 2.0 * 57.295_78
    }
}

/// Unity's `Quaternion.RotateTowards`.
pub(crate) fn rotate_towards(from: Quat, to: Quat, max_degrees: f32) -> Quat {
    let angle = angle_between(from, to);
    if angle == 0.0 {
        return to;
    }

    let share = (max_degrees / angle).min(1.0);
    let to = if from.dot(to) < 0.0 { -to } else { to };
    from.slerp(to, share).normalize()
}

/// The weights of a frame sum to one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipPlay {
    pub clip: FigureMove,
    pub time: f32,
    pub weight: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FigureFrame {
    /// The rest frame turned its way and scaled to its height, in its feet's space.
    pub transform: Mat4,
    pub clips: Vec<ClipPlay>,
    pub figure_move: FigureMove,
    pub afloat: bool,
    pub bend: Bend,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigureClips {
    pub lengths: [Option<f32>; FigureMove::COUNT],
    /// The neck over the root amid the afloat clips, in the file's metres.
    pub collars: [f32; FigureMove::COUNT],
}

#[derive(Clone, Debug)]
pub struct SeatFigure {
    height: f32,
    has: [bool; FigureMove::COUNT],
    lengths: [f32; FigureMove::COUNT],
    weights: [Spring<f32>; FigureMove::COUNT],
    wanted: [f32; FigureMove::COUNT],
    times: [f32; FigureMove::COUNT],
    collar: [f32; FigureMove::COUNT],
    walk_stride: f32,
    run_stride: f32,
    figure_move: FigureMove,
    stride: f32,
    shown: bool,
    turn: Quat,
    turned: bool,
}

impl SeatFigure {
    pub fn new(look: &FigureLook, clips: &FigureClips) -> SeatFigure {
        // The library's figure is taller: its strides cover less ground on this one.
        let library = LIBRARY_SCALES
            .get(look.figure)
            .copied()
            .unwrap_or(LIBRARY_SCALES[0]);
        let scale = look.height / library.max(0.01);
        let mut figure = SeatFigure {
            height: look.height,
            has: [false; FigureMove::COUNT],
            lengths: [0.0; FigureMove::COUNT],
            weights: [Spring::at(0.0); FigureMove::COUNT],
            wanted: [0.0; FigureMove::COUNT],
            times: [0.0; FigureMove::COUNT],
            collar: [0.0; FigureMove::COUNT],
            walk_stride: WALK_STRIDE * scale,
            run_stride: RUN_STRIDE * scale,
            figure_move: FigureMove::Idle,
            stride: 0.0,
            shown: true,
            turn: Quat::IDENTITY,
            turned: false,
        };
        for (at, length) in clips.lengths.iter().enumerate() {
            if let Some(length) = length {
                figure.has[at] = true;
                figure.lengths[at] = *length;
            }

            figure.collar[at] = clips.collars[at] * look.height;
        }

        figure.weights[FigureMove::Idle as usize] = Spring::at(1.0);
        figure
    }

    pub fn turn(&self) -> Quat {
        self.turn
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn figure_move(&self) -> FigureMove {
        self.figure_move
    }

    pub fn stride_of(&self, figure_move: FigureMove) -> f32 {
        if figure_move == FigureMove::Run {
            self.run_stride
        } else {
            self.walk_stride
        }
    }

    pub fn collar(&self, figure_move: FigureMove) -> f32 {
        self.collar[figure_move as usize]
    }

    /// 0 to under 1: what a swimmer's strokes are timed by (`people_fx`).
    pub fn phase(&self, figure_move: FigureMove) -> f32 {
        let at = figure_move as usize;
        if !self.has[at] || self.lengths[at] <= 0.0 {
            return 0.0;
        }
        (self.times[at] / self.lengths[at]).rem_euclid(1.0)
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// A figure hidden and shown again turns at once.
    pub(crate) fn set_shown(&mut self, shown: bool) {
        if shown != self.shown {
            self.shown = shown;
            self.turned = false;
        }
    }

    /// `stands` has +X the way it faces; `speed` across the deck in m/s; `sea` over its feet.
    pub fn show(
        &mut self,
        feet: Vec3,
        stands: Quat,
        figure_move: FigureMove,
        speed: f32,
        sea: f32,
        seconds: f32,
    ) -> FigureFrame {
        self.set_shown(true);
        let rate = if figure_move == FigureMove::Idle && speed < figure_moves::WALK_FROM as f32 {
            TURN_STANDING
        } else {
            TURN_GOING
        };
        self.turn = if self.turned {
            rotate_towards(self.turn, stands, rate * seconds)
        } else {
            stands
        };
        self.turned = true;
        if figure_move != self.figure_move {
            self.figure_move = figure_move;
            if figure_moves::once(figure_move) {
                self.times[figure_move as usize] = 0.0;
            }
        }

        let share = self.want(figure_move, speed);
        let omega = figure_spring::omega(figure_moves::blend(figure_move));
        let mut sum = 0.0;
        for at in 0..FigureMove::COUNT {
            let weight = &mut self.weights[at];
            if self.has[at] {
                weight.step(self.wanted[at], omega, seconds);
                // Come in, it is held there: no tail left to sample.
                if (weight.value - self.wanted[at]).abs() < 1e-4 && weight.rate.abs() < 1e-3 {
                    *weight = Spring::at(self.wanted[at]);
                }
            } else {
                *weight = Spring::at(0.0);
            }
            sum += self.weights[at].value.clamp(0.0, 1.0);
        }

        // Walk and run share one place in their step, as far on as the ground covered.
        let pace = self.pace(share, speed, sum);
        self.stride = repeat(self.stride + (pace * seconds), 1.0);
        for at in 0..FigureMove::COUNT {
            if !self.has[at] {
                continue;
            }

            let of = FigureMove::ALL[at];
            let length = self.lengths[at];
            self.times[at] = match of {
                FigureMove::Walk | FigureMove::Run => self.stride * length,
                FigureMove::Swim => repeat(
                    self.times[at] + (seconds * (speed / 2.2).clamp(0.6, 1.4)),
                    length,
                ),
                // A crawler lying still holds its pose: the clip goes on only as it moves.
                FigureMove::Crawl => repeat(
                    self.times[at] + (seconds * (speed / 1.5).clamp(0.0, 1.5)),
                    length,
                ),
                _ if figure_moves::once(of) => (self.times[at] + seconds).min(hold(of, length)),
                _ => repeat(self.times[at] + seconds, length),
            };
        }

        self.frame(feet, self.turn, sea, sum)
    }

    /// A still at a share of one move's clip, nothing eased: for a picture.
    pub fn pose(
        &mut self,
        feet: Vec3,
        stands: Quat,
        figure_move: FigureMove,
        share: f32,
        sea: f32,
    ) -> FigureFrame {
        self.set_shown(true);
        self.turn = stands;
        self.turned = true;
        self.figure_move = figure_move;
        let mut sum = 0.0;
        for at in 0..FigureMove::COUNT {
            let weight = if self.has[at] && at == figure_move as usize {
                1.0
            } else {
                0.0
            };
            self.weights[at] = Spring::at(weight);
            sum += weight;
            self.times[at] = share * self.lengths[at];
        }

        self.frame(feet, stands, sea, sum)
    }

    /// Before the frame's are made to sum to one.
    fn weight(&self, at: usize) -> f32 {
        self.weights[at].value.clamp(0.0, 1.0)
    }

    fn drawn(&self, at: usize, sum: f32) -> f32 {
        let weight = self.weight(at);
        if self.has[at] && weight >= LEAST_WEIGHT * sum {
            weight
        } else {
            0.0
        }
    }

    /// Returns the run's share of a walk and a run wanted on its feet.
    fn want(&mut self, figure_move: FigureMove, speed: f32) -> f32 {
        self.wanted = [0.0; FigureMove::COUNT];
        let walk_at = FigureMove::Walk as usize;
        let run_at = FigureMove::Run as usize;
        if figure_move != FigureMove::Idle || !self.has[walk_at] || !self.has[run_at] {
            let at = if self.has[figure_move as usize] {
                figure_move as usize
            } else {
                FigureMove::Idle as usize
            };
            self.wanted[at] = 1.0;
            return 0.0;
        }

        let walk = self.walk_stride / WALK_SECONDS;
        let run = self.run_stride / RUN_SECONDS;
        if speed < figure_moves::WALK_FROM as f32 {
            self.wanted[FigureMove::Idle as usize] = 1.0;
            return 0.0;
        }

        let share = inverse_lerp(walk, run, speed);
        self.wanted[walk_at] = 1.0 - share;
        self.wanted[run_at] = share;
        share
    }

    /// Strides a second, each as long as the walk and run mix as drawn (`share` if neither is).
    fn pace(&self, share: f32, speed: f32, sum: f32) -> f32 {
        let walk_at = FigureMove::Walk as usize;
        let run_at = FigureMove::Run as usize;
        if !self.has[walk_at] || !self.has[run_at] {
            return 0.0;
        }

        // Stopping holds the stride: no feet stepping on a body gone still.
        if self.wanted[walk_at] + self.wanted[run_at] <= 0.0 {
            return 0.0;
        }

        let walking = self.drawn(walk_at, sum);
        let running = self.drawn(run_at, sum);
        let going = walking + running;
        let shown = if going > 0.0 { running / going } else { share };
        let walk = self.walk_stride / WALK_SECONDS;
        let stride = self.walk_stride + (self.run_stride - self.walk_stride) * shown;
        speed.max(walk * SLOWEST_WALK) / stride
    }

    fn frame(&self, feet: Vec3, stands: Quat, sea: f32, sum: f32) -> FigureFrame {
        let afloat = matches!(self.figure_move, FigureMove::Swim | FigureMove::Tread);
        let at = if afloat {
            let tread = FigureMove::Tread as usize;
            let kick = if self.has[tread] && self.lengths[tread] > 0.0 {
                let round = self.times[tread] / self.lengths[tread];
                (round * std::f32::consts::TAU).sin() * self.weight(tread) / sum.max(1e-4)
            } else {
                0.0
            };
            let rise = sea - SWIM_LINE - self.collar[self.figure_move as usize]
                + (kick * TREAD_BOB * self.height);
            feet + (stands * Vec3::Y * rise)
        } else {
            feet
        };
        let mut clips = Vec::new();
        let drawn: f32 = (0..FigureMove::COUNT).map(|at| self.drawn(at, sum)).sum();
        for (index, has) in self.has.iter().enumerate() {
            if !has {
                continue;
            }

            let weight = if drawn > 1e-4 {
                self.drawn(index, sum) / drawn
            } else if index == FigureMove::Idle as usize {
                1.0
            } else {
                0.0
            };
            if weight > 0.0 {
                clips.push(ClipPlay {
                    clip: FigureMove::ALL[index],
                    time: self.times[index],
                    weight,
                });
            }
        }

        FigureFrame {
            transform: Mat4::from_scale_rotation_translation(
                Vec3::splat(self.height),
                stands * model_turn(),
                at,
            ),
            clips,
            figure_move: self.figure_move,
            afloat,
            bend: Bend::default(),
        }
    }
}

/// A stagger is held at its recoil, the rest at their end.
fn hold(figure_move: FigureMove, length: f32) -> f32 {
    if figure_move == FigureMove::Stagger {
        length * 0.45
    } else {
        length - (1.0 / 30.0)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// As `assets/manifest.json` has them.
    pub fn clips() -> FigureClips {
        let mut lengths = [Some(1.0); FigureMove::COUNT];
        lengths[FigureMove::Idle as usize] = Some(4.8);
        lengths[FigureMove::Walk as usize] = Some(WALK_SECONDS);
        lengths[FigureMove::Run as usize] = Some(RUN_SECONDS);
        let mut collars = [0.0; FigureMove::COUNT];
        collars[FigureMove::Tread as usize] = 1.4;
        collars[FigureMove::Swim as usize] = 1.2;
        FigureClips { lengths, collars }
    }

    #[test]
    fn a_walk_and_a_run_blend_by_speed_and_their_strides_cover_the_ground() {
        let look = FigureLook::new(0);
        let mut figure = SeatFigure::new(&look, &clips());
        let walk = figure.stride_of(FigureMove::Walk) / WALK_SECONDS;
        let run = figure.stride_of(FigureMove::Run) / RUN_SECONDS;
        let mut frame = figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Idle, 0.0, 0.0, 0.1);
        assert_eq!(frame.clips.len(), 1);
        assert_eq!(frame.clips[0].clip, FigureMove::Idle);
        for _ in 0..30 {
            frame = figure.show(
                Vec3::ZERO,
                Quat::IDENTITY,
                FigureMove::Idle,
                (walk + run) * 0.5,
                0.0,
                0.1,
            );
        }

        let weight = |of: FigureMove| {
            frame
                .clips
                .iter()
                .find(|play| play.clip == of)
                .map_or(0.0, |play| play.weight)
        };
        assert!((weight(FigureMove::Walk) - 0.5).abs() < 1e-3);
        assert!((weight(FigureMove::Run) - 0.5).abs() < 1e-3);
        assert!(weight(FigureMove::Idle) < 1e-3);

        let mut figure = SeatFigure::new(&look, &clips());
        let start = figure.stride;
        figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Idle, walk, 0.0, 0.5);
        let covered = figure.stride - start;
        let stride = figure.stride_of(FigureMove::Walk);
        assert!((covered - (walk * 0.5 / stride)).abs() < 1e-4);
    }

    fn weight_of(frame: &FigureFrame, of: FigureMove) -> f32 {
        frame
            .clips
            .iter()
            .find(|play| play.clip == of)
            .map_or(0.0, |play| play.weight)
    }

    #[test]
    fn a_move_comes_in_eased_its_weights_summing_to_one_and_none_popping() {
        let look = FigureLook::new(4);
        let mut figure = SeatFigure::new(&look, &clips());
        let step = 1.0 / 60.0;
        figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Idle, 0.0, 0.0, step);
        let blend = figure_moves::blend(FigureMove::Fall);
        let mut last = 0.0;
        let mut frames = Vec::new();
        for frame in 0..40 {
            let told = if frame < 6 {
                FigureMove::Fall
            } else {
                FigureMove::Swim
            };
            let shown = figure.show(Vec3::ZERO, Quat::IDENTITY, told, 1.0, 1.0, step);
            let sum: f32 = shown.clips.iter().map(|play| play.weight).sum();
            assert!((sum - 1.0).abs() < 1e-5, "frame {frame}: {sum}");
            frames.push(shown);
        }

        let fall = weight_of(&frames[0], FigureMove::Fall);
        assert!(fall > 0.0 && fall < step / blend, "eased in: {fall}");
        for (frame, shown) in frames.iter().enumerate() {
            let idle = weight_of(shown, FigureMove::Idle);
            assert!(
                (idle - last).abs() < 0.35 || frame == 0,
                "no pop at {frame}"
            );
            last = idle;
        }
        assert_eq!(frames[39].clips.len(), 1, "come in, one clip alone");
        assert_eq!(frames[39].clips[0].clip, FigureMove::Swim);
    }

    #[test]
    fn its_strides_cover_the_ground_while_a_walk_turns_to_a_run() {
        let look = FigureLook::new(0);
        let mut figure = SeatFigure::new(&look, &clips());
        let walk = figure.stride_of(FigureMove::Walk) / WALK_SECONDS;
        let run = figure.stride_of(FigureMove::Run) / RUN_SECONDS;
        for _ in 0..60 {
            figure.show(
                Vec3::ZERO,
                Quat::IDENTITY,
                FigureMove::Idle,
                walk,
                0.0,
                1.0 / 60.0,
            );
        }

        // The mix lags the speed, and the feet go by the mix as drawn.
        for _ in 0..30 {
            let start = figure.stride;
            let step = 1.0 / 60.0;
            let frame = figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Idle, run, 0.0, step);
            let walking = weight_of(&frame, FigureMove::Walk);
            let running = weight_of(&frame, FigureMove::Run);
            let share = running / (walking + running);
            let stride = figure.stride_of(FigureMove::Walk)
                + (figure.stride_of(FigureMove::Run) - figure.stride_of(FigureMove::Walk)) * share;
            let covered = repeat(figure.stride - start, 1.0) * stride;
            assert!(
                (covered - (run * step)).abs() < 1e-4,
                "{covered} m a frame against {} at a run's share of {share}",
                run * step
            );
        }
    }

    #[test]
    fn a_treader_rises_and_sinks_with_its_kicks() {
        let look = FigureLook::new(1);
        let mut figure = SeatFigure::new(&look, &clips());
        let height = |share: f32, figure: &mut SeatFigure| {
            let frame = figure.pose(Vec3::ZERO, Quat::IDENTITY, FigureMove::Tread, share, 1.4);
            frame.transform.w_axis.y
        };
        let middle = height(0.0, &mut figure);
        let up = height(0.25, &mut figure);
        let down = height(0.75, &mut figure);
        let bob = TREAD_BOB * look.height;
        assert!((up - middle - bob).abs() < 1e-4 && (middle - down - bob).abs() < 1e-4);
    }

    #[test]
    fn a_shove_snaps_in_and_a_once_move_holds_its_end() {
        let look = FigureLook::new(1);
        let mut figure = SeatFigure::new(&look, &clips());
        let mut frame = figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Shove, 0.0, 0.0, 0.1);
        assert_eq!(frame.clips.len(), 1, "in within its blend");
        assert_eq!(frame.clips[0].clip, FigureMove::Shove);
        for _ in 0..40 {
            frame = figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Shove, 0.0, 0.0, 0.1);
        }

        assert!((frame.clips[0].time - (1.0 - 1.0 / 30.0)).abs() < 1e-5);
    }

    #[test]
    fn standing_it_turns_at_most_so_fast_and_shown_again_at_once() {
        let look = FigureLook::new(2);
        let mut figure = SeatFigure::new(&look, &clips());
        figure.show(Vec3::ZERO, Quat::IDENTITY, FigureMove::Idle, 0.0, 0.0, 0.1);
        let about = Quat::from_rotation_y(std::f32::consts::PI);
        figure.show(Vec3::ZERO, about, FigureMove::Idle, 0.0, 0.0, 0.25);
        assert!((angle_between(figure.turn, Quat::IDENTITY) - 90.0).abs() < 0.1);
        figure.set_shown(false);
        figure.show(Vec3::ZERO, about, FigureMove::Idle, 0.0, 0.0, 0.01);
        assert!(angle_between(figure.turn, about) < 0.1);
    }

    #[test]
    fn a_swimmer_rides_with_the_sea_at_its_collar() {
        let look = FigureLook::new(1);
        let mut figure = SeatFigure::new(&look, &clips());
        let collar = figure.collar(FigureMove::Tread);
        assert!(
            (collar - 1.4 * look.height).abs() < 1e-6,
            "the file's carried to its height"
        );
        let frame = figure.pose(
            Vec3::new(0.0, -1.0, 0.0),
            Quat::IDENTITY,
            FigureMove::Tread,
            0.5,
            1.4,
        );
        let collar = frame.transform.w_axis.y + collar;
        assert!(
            (collar - (0.4 - SWIM_LINE)).abs() < 1e-5,
            "the collar against the sea, 0.4 m up"
        );
        assert!(frame.afloat);
    }

    #[test]
    fn the_baked_figure_faces_the_way_its_body_does() {
        let look = FigureLook::new(0);
        let mut figure = SeatFigure::new(&look, &clips());
        // A quarter turn to starboard, as the sim turns a yaw: about up by its minus.
        let stands = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        let frame = figure.pose(Vec3::ZERO, stands, FigureMove::Idle, 0.0, 0.0);
        let ahead = frame.transform.transform_vector3(Vec3::Z).normalize();
        assert!(
            (ahead - Vec3::Z).length() < 1e-5,
            "its +Z turned to starboard: {ahead}"
        );
        let left = frame.transform.transform_vector3(Vec3::X).normalize();
        assert!(
            (left - Vec3::X).length() < 1e-5,
            "its left toward her bow: {left}"
        );
    }
}
