//! One seat, drawn (Unity's `SeatFigure`): the person of the kit dressed as its look has it,
//! standing where it is put and posed by the move it is told — every clip of the figure under
//! one mixer, the move told brought in over the one before; its strides as long as the ground it
//! covers, a walk and a run in step with each other and blended by how fast it goes. Nothing of
//! a clip moves it: the sim owns where a body is, and the figure only stands there.
//!
//! Unity's played the clips through a `PlayableGraph` on an `Animator`; here is the mixer's own
//! state — each clip's weight and time, the turn it stands at — and `FigureFrame` is what the
//! client samples (`shoal_asset::Clip::sample` at each clip's time, blended by its weight) and
//! skins. Which meshes it wears, their tints and its face are `FigureLook`'s; its sea-excluder
//! copies are not made (ADR 0004: `LAYER_NO_SEA`).
//!
//! Unity's mixer moved each weight in a straight line; here each is drawn after the weight it is
//! wanted at by a critically damped spring (`figure_spring`), so a move comes in eased — off
//! slowly, on without a knock — and one told mid-way through another is taken up from wherever
//! the mix stands, never popped. The weights still sum to one (the springs are alike and their
//! targets do), and the feet go on by the walk and run as they are shown, not as wanted, so a
//! stride covers its ground at every mix of them.

use crate::figure_look::FigureLook;
use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::figure_spring::{self, Spring};
use crate::figure_sway::Bend;
use glam::{Mat4, Quat, Vec3};

/// The ground a stride of the library's walk and of its run covers, in metres, as the
/// library's own figure walks them: a figure's are these carried over by the two humanoids'
/// scales (LIBRARY_SCALES) and its look's height.
pub(crate) const WALK_STRIDE: f32 = 1.2;
pub(crate) const RUN_STRIDE: f32 = 4.2;

/// Seconds the library's walk and run take a stride in.
pub(crate) const WALK_SECONDS: f32 = 1.3333;
pub(crate) const RUN_SECONDS: f32 = 0.9333;

/// A walk is never played slower than this share of its own pace: under it the feet would hang.
pub(crate) const SLOWEST_WALK: f32 = 0.6;

/// How far under the sea's face a swimmer's collar rides: the sea at its collar, its head and
/// the tops of its shoulders out.
pub(crate) const SWIM_LINE: f32 = 0.03;

/// Degrees a second a figure turns at, at most, toward the way the sim has it facing: standing,
/// a person turns on the spot in about half a second; going, at once.
pub(crate) const TURN_STANDING: f32 = 360.0;
pub(crate) const TURN_GOING: f32 = 900.0;

/// The share of the window's height a figure stands under when it is drawn in its thinned
/// meshes (PART_LOD1): about seven metres off.
pub(crate) const FAR_AT: f32 = 0.22;

/// A clip weighed in under this is not drawn (nor sampled): a spring's tail, a hair of a pose.
pub(crate) const LEAST_WEIGHT: f32 = 0.01;

/// How far a treader rises and sinks with each kick of its tread, in metres of its height.
pub(crate) const TREAD_BOB: f32 = 0.025;

/// How tall the library's figure stands against each figure of `figure_look::FIGURES`
/// (Unity's `FigureKit.libraryScales`, from the two humanoids' scales): its strides are that
/// much longer than this one's.
pub(crate) const LIBRARY_SCALES: [f32; 7] = [
    1.0618004, 1.0875026, 1.0637131, 1.067432, 1.0635875, 1.0862017, 1.0893475,
];

/// The baked figure's turn into a standing body's frame: it faces +Z at rest (ADR 0003), and a
/// body facing nowhere faces her bow, +X.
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

/// Unity's `Quaternion.RotateTowards`: at most so many degrees from one turn toward another.
pub(crate) fn rotate_towards(from: Quat, to: Quat, max_degrees: f32) -> Quat {
    let angle = angle_between(from, to);
    if angle == 0.0 {
        return to;
    }

    let share = (max_degrees / angle).min(1.0);
    let to = if from.dot(to) < 0.0 { -to } else { to };
    from.slerp(to, share).normalize()
}

/// One clip of the figure as it is drawn this frame: sample it at `time` seconds and blend it
/// in at `weight` (the weights of a frame sum to one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipPlay {
    pub clip: FigureMove,
    pub time: f32,
    pub weight: f32,
}

/// A figure as drawn this frame: where it stands — its root, in the space its feet were given
/// in, the baked figure's rest frame turned to face the way it faces and scaled to its height
/// —, the clips to blend, whether its skirt hangs as a swimmer's (`skirt_hang::hang`), and
/// what is bent into its pose over the clips (`figure_sway`; none from `SeatFigure` alone).
#[derive(Clone, Debug, PartialEq)]
pub struct FigureFrame {
    pub transform: Mat4,
    pub clips: Vec<ClipPlay>,
    pub figure_move: FigureMove,
    pub afloat: bool,
    pub bend: Bend,
}

/// What of a baked figure the mixer needs, read once off its file by the client: how long
/// each move's clip lasts (`None` where the figure has none: `shoal_asset::Figure::clip(
/// move.name())`'s duration), and how high its neck bone stands over its root in the middle of
/// the clips of the afloat moves (Tread, Swim), in the file's own metres — Unity read that off
/// the figure posed as it was made: what rides a swimmer's collar at the sea's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigureClips {
    pub lengths: [Option<f32>; FigureMove::COUNT],
    pub collars: [f32; FigureMove::COUNT],
}

/// One seat's figure: its clips' mixer and the turn it stands at.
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
    /// A figure of a look, of its figure's clips.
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

    /// The turn it stands at now: toward the way it is told to face, at most so fast.
    pub fn turn(&self) -> Quat {
        self.turn
    }

    /// Its height, in metres.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// The move it was last shown in.
    pub fn figure_move(&self) -> FigureMove {
        self.figure_move
    }

    /// The ground a stride of its walk or its run covers on this figure, in metres.
    pub fn stride_of(&self, figure_move: FigureMove) -> f32 {
        if figure_move == FigureMove::Run {
            self.run_stride
        } else {
            self.walk_stride
        }
    }

    /// How high its collar stands over its origin as it treads water or swims, in metres.
    pub fn collar(&self, figure_move: FigureMove) -> f32 {
        self.collar[figure_move as usize]
    }

    /// How far through a move's clip it is drawn now, 0 to under 1 (none for a move it has no
    /// clip of): what a swimmer's strokes are timed by (`people_fx`).
    pub fn phase(&self, figure_move: FigureMove) -> f32 {
        let at = figure_move as usize;
        if !self.has[at] || self.lengths[at] <= 0.0 {
            return 0.0;
        }
        (self.times[at] / self.lengths[at]).rem_euclid(1.0)
    }

    /// Whether it was drawn last; a figure hidden and shown again turns at once.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Whether it is drawn at all: a seat that is out, or the one looked out of, is not.
    pub(crate) fn set_shown(&mut self, shown: bool) {
        if shown != self.shown {
            self.shown = shown;
            self.turned = false;
        }
    }

    /// Stands it with its feet at a place, turned as given (a standing body's turn: +X the way
    /// it faces, `Faces`' frame and her piece's turn in it), and moves it on a frame: the move
    /// told comes in, and its clips go on by the ground it covers at a speed across the deck,
    /// m/s. A swimmer rides with the sea's face that far over its feet.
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

        // The strides: a walk's and a run's at one place in their step, as far on as the ground
        // covered — each stride as long as the mix of theirs as it is shown.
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

    /// Stands it as `show` does, in one move's pose at a share of the way through its clip,
    /// with nothing brought in or gone on: a still, for a picture.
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

    /// The weight a clip is drawn at now, before the frame's are made to sum to one.
    fn weight(&self, at: usize) -> f32 {
        self.weights[at].value.clamp(0.0, 1.0)
    }

    /// The weight a clip is drawn at of weights summing to `sum`: none where it would be under
    /// `LEAST_WEIGHT` of them.
    fn drawn(&self, at: usize, sum: f32) -> f32 {
        let weight = self.weight(at);
        if self.has[at] && weight >= LEAST_WEIGHT * sum {
            weight
        } else {
            0.0
        }
    }

    /// The weight each clip is wanted at for a move, and the run's share of a walk and a run
    /// wanted on its feet (none off them).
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

        // Between a walk's pace and a run's, both at once.
        let share = inverse_lerp(walk, run, speed);
        self.wanted[walk_at] = 1.0 - share;
        self.wanted[run_at] = share;
        share
    }

    /// How many strides a second the feet take at a speed: each stride as long as the mix of a
    /// walk's and a run's as they are drawn now, of weights summing to `sum` (the wanted
    /// `share` where neither is yet).
    fn pace(&self, share: f32, speed: f32, sum: f32) -> f32 {
        let walk_at = FigureMove::Walk as usize;
        let run_at = FigureMove::Run as usize;
        if !self.has[walk_at] || !self.has[run_at] {
            return 0.0;
        }

        // Stopping, a stride is held where it is as the walk goes out: no feet stepping on a
        // body gone still.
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
            // A treader rises with each kick of its tread, as far as it treads.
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

/// Where a once-played move's clip is held: a stagger at its recoil, the rest at their end.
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

    /// The person's clips, as `assets/manifest.json` has them.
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

        // A second at the walk's pace covers a stride's share of the clip, walk and run in step.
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
        // Into a fall, and told a swim half-way through: each taken up from where it stands.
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

        // Breaking into a run: the mix lags the speed, and the feet go by the mix as drawn.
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
        // Facing a quarter turn toward starboard, as the sim turns a yaw: about up by its minus.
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
