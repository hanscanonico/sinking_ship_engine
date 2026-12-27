//! The seats' figures posed on the CPU each frame, side by side; no GPU in it.

use super::holds::HOLD_TAKEN;
use super::posing::{Poise, Posing, Walls};
use super::stands::{Head, Stand, HEAD};
use crate::bones::{globals_into, Bones, Marks, COLLAR};
use crate::skirt_cloth::SkirtCloth;
use crate::worn_parts::worn_parts;
use drawing::figure_detail::{self, Detail, Eye};
use drawing::figure_look::FigureLook;
use drawing::figure_move::FigureMove;
use drawing::figure_sway::{self, Around};
use drawing::people_fx::{self, Body, State};
use drawing::seat_figure::{FigureClips, FigureFrame};
use drawing::seat_figures::{Footing, PosedParts, SeatFigures};
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Mat4, Vec3};
use shoal_asset::figure::Figure;
use shoal_jobs::JobPool;
use shoal_render::BodyShape;
use sim::brawl_rules::BrawlRules;
use sim::snapshot_field::field;
use std::sync::Arc;

const BEAT_SAMPLES: usize = 48;

/// Shares of the Swim and Tread clips (`people_fx::beat`); left at 0, right at 0.5 if unknown.
fn beats_of(figure: &Figure, bones: &Bones) -> [[f32; 2]; 2] {
    let mut beats = [[0.0, 0.5]; 2];
    let (Some(neck), [Some(left), Some(right)]) = (bones.neck, bones.hands) else {
        return beats;
    };
    let mut pose = Vec::new();
    let mut globals = Vec::new();
    let mut posed = |clip: &shoal_asset::figure::Clip, t: f32, globals: &mut Vec<Mat4>| {
        pose.clear();
        pose.extend_from_slice(&figure.skeleton.rest);
        clip.sample(t, true, &mut pose);
        globals_into(&figure.skeleton, &pose, globals);
    };
    for (at, figure_move) in [FigureMove::Swim, FigureMove::Tread]
        .into_iter()
        .enumerate()
    {
        let Some(clip) = figure.clip(figure_move.name()) else {
            continue;
        };
        posed(clip, clip.duration * 0.5, &mut globals);
        let collar = globals[neck].w_axis.y;
        let mut heights = [Vec::new(), Vec::new()];
        for sample in 0..BEAT_SAMPLES {
            posed(
                clip,
                clip.duration * sample as f32 / BEAT_SAMPLES as f32,
                &mut globals,
            );
            for (hand, node) in [left, right].into_iter().enumerate() {
                heights[hand].push(globals[node].w_axis.y - collar);
            }
        }
        beats[at] = [people_fx::beat(&heights[0]), people_fx::beat(&heights[1])];
    }
    beats
}

pub(super) fn clips_of(figure: &Figure) -> FigureClips {
    let neck = figure
        .skeleton
        .names
        .iter()
        .find(|name| name.to_lowercase().contains("neck"))
        .cloned();
    let mut lengths = [None; FigureMove::COUNT];
    let mut collars = [COLLAR; FigureMove::COUNT];
    for (index, figure_move) in FigureMove::ALL.iter().enumerate() {
        let Some(clip) = figure.clip(figure_move.name()) else {
            continue;
        };
        lengths[index] = Some(clip.duration);
        if let Some(neck) = &neck {
            let mut pose = figure.skeleton.rest_pose();
            clip.sample(clip.duration * 0.5, true, &mut pose);
            if let Some(at) = figure.skeleton.global_of(&pose, neck) {
                collars[index] = at.w_axis.y;
            }
        }
    }
    FigureClips { lengths, collars }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub seat: usize,
    pub detail: Detail,
    pub transform: Mat4,
    pub palette_offset: u32,
    pub inside: bool,
    /// As `Stand::own`.
    pub own: bool,
}

/// Posed on the CPU each frame: no GPU in it.
pub struct Crowd {
    /// Shared with `readied_figures`: never a copy a match.
    pub(super) figures: Arc<Vec<Figure>>,
    pub(super) bones: Vec<Bones>,
    /// By figure: none a man's.
    skirts: Vec<Option<SkirtCloth>>,
    /// By figure, as `beats_of`.
    pub(super) beats: Vec<[[f32; 2]; 2]>,
    pub(super) seats: SeatFigures,
    kept: Vec<Kept>,
    rules: BrawlRules,
    pub(super) frame: u64,
    shoving: Vec<(usize, Vec3)>,
    placed: Vec<Placed>,
    palette: Vec<Mat4>,
    posed: usize,
    bodies: Vec<Body>,
    pub(super) shapes: Vec<BodyShape>,
}

/// What is kept of a seat from one frame to the next.
pub(super) struct Kept {
    look: FigureLook,
    /// The parts it wears, seen near and far.
    near: Vec<usize>,
    far: Vec<usize>,
    detail: Detail,
    standing: bool,
    /// Where the others look at it, in the world.
    head: Option<Vec3>,
    /// The share of its hold a climber's hands have taken since it began.
    pub climbing: f32,
    pub poise: Poise,
    pub marks: Option<Marks>,
    palette: Vec<Mat4>,
    /// World: feet, ahead +X, up +Y, right +Z; what its charge flies in (`seat_charge`).
    pub holder: Mat4,
}

impl Kept {
    fn new(seat: usize, figures: &[Figure]) -> Kept {
        let look = FigureLook::new(seat as i32);
        let (near, far) = worn_parts(&figures[look.figure.min(figures.len() - 1)], &look);
        Kept {
            look,
            near,
            far,
            detail: Detail::Gone,
            standing: false,
            head: None,
            climbing: 0.0,
            poise: Poise::default(),
            marks: None,
            palette: Vec::new(),
            holder: Mat4::IDENTITY,
        }
    }
}

/// A seat that is drawn this frame.
pub(super) struct Shown {
    /// Its place among the stands.
    pub stand: usize,
    pub frame: FigureFrame,
    pub detail: Detail,
}

/// Colours as shares of white on the screen: a spark at its hottest a little under white.
pub fn charge_sprites(
    charge: &drawing::seat_charge::SeatCharge,
    holder: Mat4,
    inside: bool,
    out: &mut Vec<Sprite>,
) {
    use drawing::seat_charge::{SHRINKING, SPARKS_BRIGHT, SWELLING};
    let flying = [
        (
            &charge.sparks,
            &SHRINKING,
            charge.sparks_scale,
            charge.sparks_colour,
        ),
        (
            &charge.lines,
            &SWELLING,
            charge.lines_scale,
            charge.lines_colour,
        ),
    ];
    for (particles, curve, scale, colour) in flying {
        let colour = (colour.truncate() / SPARKS_BRIGHT).extend(1.0);
        for particle in particles {
            let size = particle.size(curve);
            if size <= 0.0 {
                continue;
            }
            let way = holder
                .transform_vector3(particle.velocity)
                .normalize_or_zero();
            let length = particle.streak(scale).max(size);
            out.push(Sprite {
                at: holder.transform_point3(particle.position),
                size,
                rotation: 0.0,
                colour,
                fade: 1.0,
                look: SpriteLook::Spark,
                stretch: (way != Vec3::ZERO).then_some(way * length),
                lying: None,
                frame: None,
                inside,
            });
        }
    }
}

impl Crowd {
    pub fn new(figures: impl Into<Arc<Vec<Figure>>>, seats: usize, rules: BrawlRules) -> Crowd {
        let figures: Arc<Vec<Figure>> = figures.into();
        assert!(!figures.is_empty(), "no figures");
        let clips = figures.iter().map(clips_of).collect();
        let bones: Vec<Bones> = figures.iter().map(|f| Bones::of(&f.skeleton)).collect();
        let beats = figures.iter().zip(&bones);
        Crowd {
            beats: beats
                .map(|(figure, bones)| beats_of(figure, bones))
                .collect(),
            seats: SeatFigures::new(clips, seats, rules.clone()),
            kept: (0..seats).map(|seat| Kept::new(seat, &figures)).collect(),
            rules,
            bones,
            skirts: figures.iter().map(SkirtCloth::of).collect(),
            figures,
            frame: 0,
            shoving: Vec::new(),
            placed: Vec::new(),
            palette: Vec::new(),
            posed: 0,
            bodies: Vec::new(),
            shapes: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.kept.len()
    }

    pub fn figures(&self) -> &[Figure] {
        &self.figures
    }

    pub fn look(&self, seat: usize) -> &FigureLook {
        &self.kept[seat].look
    }

    pub fn figure_of(&self, seat: usize) -> usize {
        self.look(seat).figure.min(self.figures.len() - 1)
    }

    pub(super) fn built(&self, seat: usize) -> (&Figure, &Bones) {
        let which = self.figure_of(seat);
        (&self.figures[which], &self.bones[which])
    }

    pub(super) fn skirt(&self, seat: usize) -> Option<&SkirtCloth> {
        self.skirts[self.figure_of(seat)].as_ref()
    }

    pub(super) fn kept(&self, seat: usize) -> &Kept {
        &self.kept[seat]
    }

    #[cfg(test)]
    pub(super) fn kept_mut(&mut self, seat: usize) -> &mut Kept {
        &mut self.kept[seat]
    }

    pub(super) fn rules(&self) -> &BrawlRules {
        &self.rules
    }

    pub fn parts(&self, seat: usize, detail: Detail) -> &[usize] {
        if detail.thinned() {
            &self.kept[seat].far
        } else {
            &self.kept[seat].near
        }
    }

    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    /// From `eye`, the chest of the nearest figure a shove `ahead` would land on.
    pub fn chest_ahead(&self, eye: Vec3, ahead: Vec3) -> Option<Vec3> {
        let reach = (self.rules.shove_reach + self.rules.body_radius * 2.0) as f32;
        let cone = (self.rules.shove_cone_deg as f32).to_radians();
        let level = ahead.with_y(0.0);
        self.placed
            .iter()
            .filter(|placed| !placed.own)
            .filter_map(|placed| {
                let chest = self.kept[placed.seat].marks?.chest;
                Some(placed.transform.transform_point3(chest) - eye)
            })
            .filter(|chest| {
                let flat = chest.with_y(0.0);
                flat.length() < reach && chest.y.abs() < 1.0 && flat.angle_between(level) < cone
            })
            .min_by(|a, b| a.length().total_cmp(&b.length()))
    }

    pub fn palette(&self) -> &[Mat4] {
        &self.palette
    }

    /// Only the figures near the eye, for their water and breath.
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    /// Posed anew this frame.
    pub fn posed(&self) -> usize {
        self.posed
    }

    pub fn triangles(&self) -> usize {
        self.placed
            .iter()
            .map(|placed| {
                let (figure, _) = self.built(placed.seat);
                self.parts(placed.seat, placed.detail)
                    .iter()
                    .map(|&part| figure.parts[part].indices.len() / 3)
                    .sum::<usize>()
            })
            .sum()
    }

    /// [`Crowd::pose_on`] on this thread alone.
    #[cfg(test)]
    pub fn pose(&mut self, stands: &[Stand], heads: &[Head], eye: Option<&Eye>, seconds: f32) {
        self.pose_on(stands, heads, eye, seconds, None, None);
    }

    /// Seats not given are not drawn; a `pool` poses side by side, to the same result (ADR 0044).
    pub fn pose_on(
        &mut self,
        stands: &[Stand],
        heads: &[Head],
        eye: Option<&Eye>,
        seconds: f32,
        pool: Option<&JobPool>,
        walls: Option<&Walls>,
    ) {
        self.frame += 1;
        self.look_about(heads);
        self.let_go(stands, seconds);
        let (shown, due) = self.show(stands, eye, seconds, walls);
        self.posed = due.len();
        let posing = Posing {
            crowd: self,
            stands,
            walls,
            seconds,
        };
        let pose_one = |&at: &usize| posing.pose(&shown[at]);
        let posed = match pool {
            Some(pool) if due.len() > 1 => pool.par_map(&due, 1, pose_one),
            _ => due.iter().map(pose_one).collect(),
        };
        for posed in posed {
            let kept = &mut self.kept[posed.seat];
            (kept.palette, kept.poise) = (posed.palette, posed.poise);
            kept.marks = Some(posed.marks);
        }
        self.place(stands, shown, eye);
    }

    /// Where each has its head, for the others to look at, and who shoves.
    fn look_about(&mut self, heads: &[Head]) {
        for kept in &mut self.kept {
            kept.head = None;
        }
        self.shoving.clear();
        for head in heads {
            if let Some(kept) = self.kept.get_mut(head.seat) {
                kept.head = Some(head.at);
            }
            if head.shoving {
                self.shoving.push((head.seat, head.at));
            }
        }
    }

    /// Those who stand no more are gone, and a climber's hands take their hold by degrees.
    fn let_go(&mut self, stands: &[Stand], seconds: f32) {
        for kept in &mut self.kept {
            kept.standing = false;
        }
        for stand in stands {
            let kept = &mut self.kept[stand.seat];
            kept.standing = true;
            kept.climbing = match &stand.climbs {
                Some(_) => (kept.climbing + (seconds / HOLD_TAKEN)).min(1.0),
                None => 0.0,
            };
        }
        for (seat, kept) in self.kept.iter_mut().enumerate() {
            if !kept.standing {
                self.seats.hide(seat);
                kept.detail = Detail::Gone;
            }
        }
    }

    /// Each seat drawn, by its clips, and which of these are due to be posed anew.
    fn show(
        &mut self,
        stands: &[Stand],
        eye: Option<&Eye>,
        seconds: f32,
        walls: Option<&Walls>,
    ) -> (Vec<Shown>, Vec<usize>) {
        let mut shown = Vec::with_capacity(stands.len());
        let mut due = Vec::new();
        for (at, stand) in stands.iter().enumerate() {
            let seat = stand.seat;
            let around = self.around(stand);
            let footing = Footing {
                feet: stand.feet,
                stands: stand.stands,
                crawling: self.crawling(stand, walls),
                sea: stand.sea,
            };
            let frame = self
                .seats
                .show(seat, footing, &stand.entry, &around, seconds);
            let kept = &mut self.kept[seat];
            let was = kept.detail;
            kept.detail = eye.map_or(Detail::Near, |eye| {
                let middle = Vec3::Y * figure_detail::MIDDLE;
                let middle = frame.transform.transform_point3(middle);
                let middle = stand.piece.transform_point3(middle);
                figure_detail::detail(eye, middle, kept.look.height, was)
            });
            if !kept.detail.drawn() {
                continue;
            }
            if kept.detail.poses(seat, self.frame, was) || kept.palette.is_empty() {
                due.push(shown.len());
            }
            shown.push(Shown {
                stand: at,
                frame,
                detail: kept.detail,
            });
        }
        (shown, due)
    }

    /// Each where it is drawn, its charge about it, its water and breath by it.
    fn place(&mut self, stands: &[Stand], shown: Vec<Shown>, eye: Option<&Eye>) {
        self.placed.clear();
        self.palette.clear();
        self.bodies.clear();
        self.shapes.clear();
        for shown in shown {
            let stand = &stands[shown.stand];
            let seat = stand.seat;
            let which = self.figure_of(seat);
            let kept = &mut self.kept[seat];
            let piece = stand.piece * Mat4::from_translation(kept.poise.backed);
            let transform = piece * shown.frame.transform;
            self.placed.push(Placed {
                seat,
                detail: shown.detail,
                transform,
                palette_offset: self.palette.len() as u32,
                inside: stand.inside,
                own: stand.own,
            });
            self.palette.extend_from_slice(&kept.palette);
            if let Some(marks) = kept.marks {
                let skirted = self.bones[which].skirt.is_some();
                self.shapes.push(marks.shape(transform, skirted));
            }
            // Its charge, bands and breath are its arms' (`arms::Arms`), before the eye.
            if stand.own {
                continue;
            }
            kept.holder = piece * Mat4::from_rotation_translation(stand.stands, stand.feet);
            let Some(marks) = kept.marks else {
                continue;
            };
            let into = kept.holder.inverse() * transform;
            let charged = [marks.hands, marks.shoulders].concat();
            let parts = PosedParts {
                points: charged
                    .iter()
                    .map(|&point| into.transform_point3(point))
                    .collect(),
                chest: Some(into.transform_point3(marks.chest)),
            };
            self.seats.charge(seat, &parts);

            let root = transform.w_axis.truncate();
            let distance = eye.map_or(0.0, |eye| eye.position.distance(root));
            if distance <= people_fx::WATER_RANGE.max(people_fx::BREATH_RANGE) {
                let told = shown.frame.figure_move;
                let body = self.body_near(stand, told, &marks, transform, distance);
                self.bodies.push(body);
            }
        }
    }

    fn body_near(
        &self,
        stand: &Stand,
        figure_move: FigureMove,
        marks: &Marks,
        transform: Mat4,
        distance: f32,
    ) -> Body {
        let beats = self.beats[self.figure_of(stand.seat)];
        let (mouth, breathes) = people_fx::mouth(marks.head, marks.head_turn);
        let velocity = drawing::axes::point(field(&stand.entry, "vel").as_vec3());
        Body {
            seat: stand.seat,
            distance,
            inside: stand.inside,
            figure_move,
            phase: self.seats.seat(stand.seat).figure.phase(figure_move),
            beats: match figure_move {
                FigureMove::Swim => beats[0],
                FigureMove::Tread => beats[1],
                _ => [0.0, 0.5],
            },
            collar: transform.transform_point3(marks.neck),
            hands: marks.hands.map(|hand| transform.transform_point3(hand)),
            mouth: transform.transform_point3(mouth),
            breathes: transform.transform_vector3(breathes).normalize_or(Vec3::X),
            velocity: stand.piece.transform_vector3(velocity),
            state: State::of(&stand.entry, &self.rules),
        }
    }

    /// Unity's `SeatCharge`.
    pub fn charge_grains(&self, out: &mut Vec<Sprite>) {
        for placed in self.placed.iter().filter(|placed| !placed.own) {
            let charge = &self.seats.seat(placed.seat).charge;
            charge_sprites(charge, self.kept[placed.seat].holder, placed.inside, out);
        }
    }

    /// Too low over it to stand, as the sim finds it (`BrawlRules::height_at`) when it slows a crawler.
    pub(super) fn crawling(&self, stand: &Stand, walls: Option<&Walls>) -> bool {
        stand.held
            && walls.is_some_and(|walls| {
                let feet = drawing::axes::to_sim(stand.feet);
                self.rules.height_at(walls.surfaces, feet) < self.rules.body_height
            })
    }

    /// In its piece's space.
    fn around(&self, stand: &Stand) -> Around {
        let feet = stand.piece.transform_point3(stand.feet);
        let eyes = feet + (Vec3::Y * HEAD);
        let ahead = stand.piece.transform_vector3(stand.stands * Vec3::X);
        let others = self.shoving.iter().filter(|(seat, _)| *seat != stand.seat);
        let regard = figure_sway::regard(eyes, ahead, others.map(|(_, at)| *at));
        let by = field(&stand.entry, "last_hit_by").as_i32();
        let hitter = usize::try_from(by)
            .ok()
            .filter(|&by| by != stand.seat)
            .and_then(|by| self.kept.get(by)?.head);
        let into = if regard.is_some() || hitter.is_some() {
            stand.piece.inverse()
        } else {
            Mat4::IDENTITY
        };
        Around {
            up: stand.up,
            regard: regard.map(|at| into.transform_point3(at)),
            hitter: hitter.map(|at| into.transform_point3(at)),
        }
    }
}
