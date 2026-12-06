//! The seats as people (C5's SeatFigures, its client glue): the seven baked figures of
//! `assets/figures` loaded once (from the asset cache after the first time), each seat dressed
//! as its look has it (`FigureLook::wears`), stood where the snapshots have its feet, its clips
//! chosen and weighed by `SeatFigures::show`, sampled and blended here, and drawn on Shoal's
//! skinned path, lit by her lamps when it stands inside her.

use crate::match_loop::Seen;
use crate::view;
use drawing::figure_look::{self, FigureLook};
use drawing::figure_move::FigureMove;
use drawing::seat_figure::FigureClips;
use drawing::seat_figures::SeatFigures;
use drawing::seat_place;
use glam::Mat4;
use shoal_asset::bake::{default_cache_dir, load_or_bake_figures, BakeOptions};
use shoal_asset::figure::{Figure, GpuFigure, Trs};
use shoal_render::{
    MaterialHandle, Renderer, SkinnedItem, LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::brawl_rules::BrawlRules;
use sim::match_state::MatchState;
use sim::player_state::PlayerBody;
use sim::snapshot_field::field;

/// How high a figure's collar stands over its feet where its file has no neck to read it off.
const COLLAR: f32 = 1.45;

pub struct People {
    figures: Vec<Figure>,
    gpu: Vec<GpuFigure>,
    looks: Vec<FigureLook>,
    /// Each seat's material for each part of its figure: the figure's own, or a copy in the
    /// seat's colours where the material is a tinted slot.
    dress: Vec<Vec<MaterialHandle>>,
    seats: SeatFigures,
    rules: BrawlRules,
    /// Scratch, kept between frames.
    pose: Vec<Trs>,
    blended: Vec<Trs>,
    palette: Vec<Mat4>,
    joints: Vec<Mat4>,
}

/// What of a figure's file the mixer needs: each move's clip's length, and its collar.
fn clips_of(figure: &Figure) -> FigureClips {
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

/// The figures' files, `assets/figures` ([`crate::asset_path`]), in `figure_look::FIGURES`'s
/// order.
pub fn figure_paths() -> Vec<std::path::PathBuf> {
    let root = crate::asset_path("figures");
    figure_look::FIGURES
        .iter()
        .map(|name| root.join(format!("{name}.glb")))
        .collect()
}

impl People {
    pub fn new(r: &mut Renderer, seats: usize, rules: BrawlRules) -> Self {
        let made = std::time::Instant::now();
        let (library, _) = load_or_bake_figures(
            &figure_paths(),
            &default_cache_dir(),
            BakeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("the figures: {e:?}"));
        let gpu = library.upload(r, |_, _| true);
        let figures: Vec<Figure> = library.figures.into_iter().map(|f| f.figure).collect();
        let clips = figures.iter().map(clips_of).collect();
        let looks: Vec<FigureLook> = (0..seats as i32).map(FigureLook::new).collect();
        let dress = looks
            .iter()
            .map(|look| dress(r, look, &figures, &gpu))
            .collect();
        println!(
            "{} figures, {} parts, in {:?}",
            figures.len(),
            gpu.iter().map(|g| g.parts.len()).sum::<usize>(),
            made.elapsed()
        );
        Self {
            figures,
            gpu,
            looks,
            dress,
            seats: SeatFigures::new(clips, seats, rules.clone()),
            rules,
            pose: Vec::new(),
            blended: Vec::new(),
            palette: Vec::new(),
            joints: Vec::new(),
        }
    }

    /// Every seat still in the match but `hidden`, posed for this frame, into Shoal's skinned
    /// items and their joints.
    pub fn draw(
        &mut self,
        r: &mut Renderer,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        hidden: Option<usize>,
        seconds: f32,
    ) {
        let mut items = Vec::new();
        self.palette.clear();
        let entries = field(&now.snapshot, "seats").as_records().clone();
        for seat in 0..now.seats.len().min(then.seats.len()) {
            let shown = &now.seats[seat];
            let entry = MatchState::entry_of(&entries, seat as i32);
            let (Some(entry), false) =
                (entry, Some(seat) == hidden || shown.body == PlayerBody::Out)
            else {
                self.seats.hide(seat);
                continue;
            };
            let (at, turn) = view::place(then, now, shown.piece, alpha);
            let (feet, facing) = view::seat_between(then, now, seat, alpha);
            let piece_pose = now.pose.of_piece(shown.piece);
            let sim_feet = sim::Vec3::new(feet.x, feet.y, feet.z);
            let sea = seat_place::sea_over(
                &piece_pose,
                shown.up,
                sim_feet,
                self.rules.swim_depth,
                self.rules.body_height,
            );
            let frame = self.seats.show(
                seat,
                feet.as_vec3(),
                seat_place::stands(shown.up, facing),
                &entry,
                false,
                sea,
                seconds,
            );
            let look = &self.looks[seat];
            let which = look.figure.min(self.figures.len() - 1);
            let figure = &self.figures[which];
            blend(figure, &frame.clips, &mut self.pose, &mut self.blended);
            figure.skeleton.palette(&self.blended, &mut self.joints);
            let offset = self.palette.len() as u32;
            self.palette.extend_from_slice(&self.joints);
            let inside = piece_pose.cell_at(sim_feet) >= 0;
            let layers = if inside {
                LAYER_INSIDE | LAYER_NO_SEA
            } else {
                LAYER_OPEN_AIR
            };
            let transform = view::matrix(at, turn) * frame.transform;
            let dressed = &self.dress[seat];
            for (part, (name, mesh, _)) in self.gpu[which].parts.iter().enumerate() {
                if !look.wears(name) || name.ends_with(figure_look::FAR) {
                    continue;
                }
                items.push(SkinnedItem {
                    mesh: *mesh,
                    material: dressed[part],
                    transform,
                    palette_offset: offset,
                    layers,
                });
            }
        }
        r.set_skinned(&items, &self.palette);
    }
}

/// A seat's materials for its figure's parts, in its colours: a tinted slot's base colour
/// times the look's tint for it (`FigureLook::tint`, written in gamma like Unity's colours, so
/// made linear as glTF's base colour is).
fn dress(
    r: &mut Renderer,
    look: &FigureLook,
    figures: &[Figure],
    gpu: &[GpuFigure],
) -> Vec<MaterialHandle> {
    let which = look.figure.min(figures.len() - 1);
    let figure = &figures[which];
    let mut made: Vec<Option<MaterialHandle>> = vec![None; figure.materials.len()];
    figure
        .parts
        .iter()
        .zip(&gpu[which].parts)
        .map(|(part, (_, _, own))| {
            let Some(index) = part.material else {
                return *own;
            };
            let Some(slot) = figure.materials[index].look.tint_slot.as_deref() else {
                return *own;
            };
            *made[index].get_or_insert_with(|| {
                let tint = figure_look::linear(look.tint(slot));
                let mut desc = r.material_desc(*own).clone();
                desc.base_color *= glam::Vec4::new(tint.x, tint.y, tint.z, 1.0);
                r.add_material(&desc)
            })
        })
        .collect()
}

/// The figure's pose of the clips given, each sampled at its time and weighed in.
fn blend(
    figure: &Figure,
    clips: &[drawing::seat_figure::ClipPlay],
    pose: &mut Vec<Trs>,
    blended: &mut Vec<Trs>,
) {
    let rest = &figure.skeleton.rest;
    blended.clear();
    blended.extend_from_slice(rest);
    let mut weighed = 0.0;
    for play in clips {
        if play.weight <= 0.0 {
            continue;
        }
        let Some(clip) = figure.clip(play.clip.name()) else {
            continue;
        };
        pose.clear();
        pose.extend_from_slice(rest);
        clip.sample(play.time, true, pose);
        weighed += play.weight;
        let share = play.weight / weighed;
        for (into, from) in blended.iter_mut().zip(pose.iter()) {
            *into = into.lerp(from, share);
        }
    }
}
