//! Her flags, smoke and gulls each frame, in the world (ADR 0162).

use crate::dressing::waterline;
use crate::her_frame::Placed;
use crate::kit::{Finishes, PieceKey};
use drawing::axes;
use drawing::flag_pictures::{self, Picture};
use drawing::flags::{self, Cloth, Weave};
use drawing::gulls::{self, Bird, Perch, Sitting, Wheel};
use drawing::plumes::{self, Draught, Plume};
use drawing::sprites::Sprite;
use glam::{Mat4, Vec3, Vec4};
use shoal_render::{DrawItem, MaterialDesc, MaterialHandle, MeshHandle, Renderer, Shading, Vertex};
use sim::match_config::MatchConfig;
use sim::sinking::ship_fitting::ShipFitting;

/// `ShipPose::lit`: a cell her generators feed.
const BY_GENERATOR: u8 = 2;
/// A perch this near the sea, or leaning over this far, is no place to sit: metres, a cosine.
const PERCH_DRY: f32 = 1.2;
const PERCH_LEVEL: f32 = 0.94;
/// Metres a funnel's foot stands from the end of a line made fast to it.
const FAST_TO: f32 = 2.5;

/// Out of sight but in the list, which keeps its length for the motion's sake (ADR 0037).
const NOWHERE: Mat4 = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(0.0, -2000.0, 0.0, 1.0));

/// Thin: the sun comes some way through it.
const CLOTH: shoal_render::Cloth = shoal_render::Cloth {
    sheen: 0.12,
    sheen_roughness: 0.6,
    sheen_tint: 0.6,
    wrap: 0.4,
    specular: 0.3,
    weave: shoal_render::Weave::NONE,
};

type Parts = Vec<(MeshHandle, MaterialHandle)>;

struct GullMeshes {
    body: Parts,
    /// Each hand's.
    wings: [Parts; 2],
    tips: [Parts; 2],
    perched: Parts,
}

impl GullMeshes {
    fn of(r: &mut Renderer, finishes: &Finishes) -> Option<GullMeshes> {
        let mut made = |part: &str, mirrored: bool| -> Option<Parts> {
            let index = finishes.kit.part(part)?;
            let pieces = &finishes.kit.at(index).pieces;
            Some(
                pieces
                    .iter()
                    .enumerate()
                    .map(|(piece, made_in)| {
                        let (vertices, indices) = finishes.kit.piece_mesh(PieceKey {
                            part: index as u32,
                            piece: piece as u32,
                            mirrored,
                        });
                        let mesh = r.add_mesh_slices(&vertices, &indices);
                        (mesh, finishes.material(made_in.finish, false))
                    })
                    .collect(),
            )
        };
        Some(GullMeshes {
            body: made(gulls::BODY, false)?,
            wings: [made(gulls::WING, false)?, made(gulls::WING, true)?],
            tips: [made(gulls::TIP, false)?, made(gulls::TIP, true)?],
            perched: made(gulls::PERCHED, false)?,
        })
    }

    fn fly(&self, bird: Option<Bird>, items: &mut Vec<DrawItem>) {
        let mut set = |parts: &Parts, at: Mat4| {
            items.extend(
                parts
                    .iter()
                    .map(|&(mesh, paint)| DrawItem::new(mesh, paint, at)),
            );
        };
        set(&self.body, bird.map_or(NOWHERE, |b| b.body));
        for hand in 0..2 {
            set(&self.wings[hand], bird.map_or(NOWHERE, |b| b.wings[hand]));
            set(&self.tips[hand], bird.map_or(NOWHERE, |b| b.tips[hand]));
        }
    }

    fn sit(&self, at: Option<Mat4>, items: &mut Vec<DrawItem>) {
        let at = at.unwrap_or(NOWHERE);
        items.extend(
            self.perched
                .iter()
                .map(|&(mesh, paint)| DrawItem::new(mesh, paint, at)),
        );
    }
}

pub struct When {
    /// The sea's clock.
    pub seconds: f32,
    /// Since the last frame; 0 for a still.
    pub dt: f32,
    pub night: bool,
    /// The wind her own way makes, m/s.
    pub past: Vec3,
}

pub struct Aloft {
    cloths: Vec<Cloth>,
    weave: Weave,
    /// Rewritten each frame; none on a ship with no flag.
    woven: Option<(MeshHandle, MaterialHandle)>,
    plumes: Vec<(Plume, Draught)>,
    gulls: Option<GullMeshes>,
    wheels: Vec<Wheel>,
    perches: Vec<(Perch, Sitting)>,
    /// Her highest at rest over the sea, by a few points of her own; how far it has risen.
    heads: Vec<Vec3>,
    rest: f32,
    lift: f32,
    /// Where her gulls cried this frame, in the world (ADR 0188).
    pub cries: Vec<Vec3>,
}

impl Aloft {
    /// What it adds is freed with her dressing.
    pub fn new(r: &mut Renderer, config: &MatchConfig, finishes: &Finishes) -> Aloft {
        let layout = &config.ship;
        let indoors = drawing::ship_drawing::indoors(layout);
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(Vec3) -> bool);
        let cloths = flags::cloths(layout, sorting);
        let woven = (!cloths.is_empty()).then(|| {
            let size = flag_pictures::SIZE as u32;
            let picture = flag_pictures::picture().concat();
            let picture = r.add_texture_rgba8(size, size, &picture, true);
            let cloth = r.add_material(&MaterialDesc {
                base_color_tex: Some(picture),
                alpha_cutoff: 0.5,
                roughness: 0.85,
                shading: Shading::Cloth(CLOTH),
                ..MaterialDesc::default()
            });
            let corner = Vertex {
                pos: NOWHERE.w_axis.truncate().to_array(),
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: Picture::RedEnsign.uv(glam::Vec2::ZERO).to_array(),
                uv1: [0, 0],
            };
            (r.add_mesh_slices(&[corner; 3], &[0, 1, 2]), cloth)
        });
        let waterline = waterline(layout);
        let heads = heads(layout);
        let rest = heads.iter().map(|at| at.y).fold(0.0, f32::max) - waterline;
        let aloft = Aloft {
            cloths,
            weave: Weave::default(),
            woven,
            plumes: plumes::plumes(layout)
                .into_iter()
                .map(|plume| (plume, Draught::default()))
                .collect(),
            gulls: GullMeshes::of(r, finishes),
            wheels: gulls::wheeling(layout, waterline),
            perches: gulls::perches(layout, config.rules.railing_height)
                .into_iter()
                .map(|perch| (perch, Sitting::default()))
                .collect(),
            heads,
            rest,
            lift: 0.0,
            cries: Vec::new(),
        };
        log::info!(
            "aloft: {} cloths, {} funnels smoking, {} gulls and {} on her rails",
            aloft.cloths.len(),
            aloft.plumes.len(),
            aloft.wheels.len(),
            aloft.perches.len()
        );
        aloft
    }

    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        self.lift = 0.0;
        for (_, draught) in &mut self.plumes {
            *draught = Draught::default();
        }
        for (_, sitting) in &mut self.perches {
            *sitting = Sitting::default();
        }
    }

    /// `stands` tells whether a span of her railings does.
    pub fn frame(
        &mut self,
        r: &mut Renderer,
        at: &Placed,
        when: &When,
        stands: &dyn Fn(usize) -> bool,
        items: &mut Vec<DrawItem>,
        grains: &mut Vec<Sprite>,
    ) {
        self.wave(r, at, when, items);
        self.smoke(at, when, grains);
        self.fly(at, when, stands, items);
    }

    fn wave(&mut self, r: &mut Renderer, at: &Placed, when: &When, items: &mut Vec<DrawItem>) {
        let Some((mesh, material)) = self.woven else {
            return;
        };
        let felled = down(at);
        let fallen = |x: f32| {
            felled
                .iter()
                .any(|funnel| (funnel.base.x as f32 - x).abs() < FAST_TO)
        };
        let wind = (flags::wind() * plumes::DRIFT + when.past).normalize_or(Vec3::X);
        self.weave.clear();
        for cloth in &self.cloths {
            let [from, to] = cloth.held;
            let parted =
                from != to && (at.piece(from) != at.piece(to) || fallen(from) || fallen(to));
            let held = if parted { NOWHERE } else { at.piece(from) };
            let edge = cloth.edge.map(|end| held.transform_point3(end));
            self.weave.add(cloth, edge, wind, when.seconds);
        }
        let vertices: &[Vertex] = bytemuck::cast_slice(&self.weave.vertices);
        r.update_mesh_slices(mesh, vertices, &self.weave.triangles);
        items.push(DrawItem::new(mesh, material, Mat4::IDENTITY));
    }

    fn smoke(&mut self, at: &Placed, when: &When, grains: &mut Vec<Sprite>) {
        let pose = at.game.map(|game| &*game.now.pose);
        let powered =
            pose.is_none_or(|pose| pose.lit.is_empty() || pose.lit.contains(&BY_GENERATOR));
        let fallen = down(at);
        for (plume, draught) in &mut self.plumes {
            let felled = fallen
                .iter()
                .any(|funnel| plume.funnel.as_ref() == Some(&funnel.name));
            let mouth = at.piece(plume.mouth.x).transform_point3(plume.mouth);
            let strength = draught.step(when.dt, powered && mouth.y > 0.5, felled);
            plume.puffs(mouth, when.past, (when.seconds, strength), grains);
        }
    }

    fn fly(
        &mut self,
        at: &Placed,
        when: &When,
        stands: &dyn Fn(usize) -> bool,
        items: &mut Vec<DrawItem>,
    ) {
        let Some(gulls) = &self.gulls else {
            return;
        };
        let highest = self
            .heads
            .iter()
            .map(|&head| at.piece(head.x).transform_point3(head).y)
            .fold(f32::MIN, f32::max);
        // Up at once with what rises, down again at its ease.
        let wanted = (highest - self.rest).max(0.0);
        self.lift = wanted.max(self.lift - 1.5 * when.dt);
        self.cries.clear();
        for wheel in &self.wheels {
            let bird = (!when.night).then(|| wheel.bird(when.seconds, self.lift));
            gulls.fly(bird, items);
            if !when.night {
                let then = when.seconds - when.dt;
                self.cries
                    .extend(wheel.cries(then, when.seconds, self.lift));
            }
        }
        let seats = at.game.map_or(&[][..], |game| game.now.seats.as_slice());
        for (perch, sitting) in &mut self.perches {
            let piece = at.piece(perch.feet.x);
            let nearest = seats
                .iter()
                .map(|seat| axes::point(seat.feet).distance(perch.feet))
                .fold(f32::MAX, f32::min);
            let sound = stands(perch.railing as usize)
                && piece.y_axis.y > PERCH_LEVEL
                && piece.transform_point3(perch.feet).y > PERCH_DRY;
            let was = *sitting;
            *sitting = perch.step(was, when.dt, nearest, sound);
            if was == Sitting::Still && *sitting != Sitting::Still {
                // Put up from her rail, it goes with a cry.
                self.cries.push(piece.transform_point3(perch.feet));
            }
            let seen = perch.seen(piece, *sitting, when.seconds);
            gulls.sit(seen.perched, items);
            gulls.fly(seen.flying, items);
        }
    }
}

/// Her funnels that fall or lie, not those only warned of.
pub fn down<'a>(at: &Placed<'a>) -> Vec<&'a ShipFitting> {
    at.game.map_or(Vec::new(), |game| {
        let tick = game.now.tick;
        let falls = game.now.pose.falls.iter();
        falls
            .filter(|fall| tick >= fall.falls_at)
            .map(|fall| &fall.fitting)
            .collect()
    })
}

/// Her ends' decks and her highest spar.
fn heads(layout: &sim::ship_layout::ShipLayout) -> Vec<Vec3> {
    let decks = layout.platforms.iter().flat_map(|p| {
        let z = p.area.get_center().y;
        [p.area.position.x, p.area.end().x].map(|x| axes::point_of(x, p.height, z))
    });
    let bow = decks.clone().max_by(|a, b| a.x.total_cmp(&b.x));
    let stern = decks.min_by(|a, b| a.x.total_cmp(&b.x));
    let spar = layout
        .blockers
        .iter()
        .max_by(|a, b| a.top.total_cmp(&b.top))
        .map(|b| {
            let middle = b.area.get_center();
            axes::point_of(middle.x, b.top, middle.y)
        });
    [bow, stern, spar].into_iter().flatten().collect()
}
