//! The GPU side of her sinking: `scene` and `bodies` uploaded, a `Frame` drawn (layers: ADR 0004).

use super::bodies::{Bodies, DeckMeshes};
use super::broken_ice;
use super::coals::Coals;
use super::ice_look::pictured;
use super::scene::Frame;
use super::water::{self, WaterGpu};
use crate::body;
use crate::kit::Finishes;
use drawing::fx_cue::Piece;
use drawing::paint::Finish;
use drawing::{gash_rents, MeshBuilder, ShipPaint};
use glam::{Mat4, Vec3, Vec4};
use shoal_asset::baked::BakedTexture;
use shoal_asset::gpu::upload_texture;
use shoal_jobs::Task;
use shoal_render::{
    lumens_to_candela, srgb_curve, DrawItem, LightKind, LocalLight, LodMaking, MaterialDesc,
    MaterialHandle, MeshHandle, MeshLevels, Renderer, TextureHandle, Vertex, LAYER_INSIDE,
    LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::bonus_kind::BonusKind;
use std::collections::HashMap;
use std::sync::Arc;

/// A warned deck's blink colour and its glow in nits (StructureView's Flash).
pub const FLASH: Vec3 = Vec3::new(1.0, 0.2, 0.1);
const FLASH_GLOW: f32 = 40.0;

type Parts = Vec<(MeshHandle, MaterialHandle)>;

struct RentMaking {
    slot: usize,
    layers: u32,
    blown: bool,
    task: Task<RentMade>,
}

struct RentMade {
    vertices: Vec<drawing::DrawVertex>,
    kept: Vec<(usize, Vec<u32>)>,
    levels: MeshLevels,
}

/// A carved berg and its growlers with their picture, made off-thread (ADR 0085).
pub struct BergMade {
    berg: Option<IceMesh>,
    /// None for an empty one.
    growlers: Vec<Option<IceMesh>>,
    /// Empty where they could not be read: its paint alone.
    pictures: Vec<BakedTexture>,
}

struct IceMesh {
    vertices: Vec<Vertex>,
    order: Vec<u32>,
    levels: MeshLevels,
}

impl IceMesh {
    fn of((vertices, order): (&[drawing::DrawVertex], &[u32]), making: LodMaking) -> Option<Self> {
        if order.is_empty() {
            return None;
        }
        let (vertices, order, levels) =
            broken_ice::levelled(bytemuck::cast_slice(vertices), order, making);
        Some(IceMesh {
            vertices,
            order,
            levels,
        })
    }

    fn uploaded(&self, r: &mut Renderer, look: MaterialHandle) -> Parts {
        r.add_mesh_parts_made(&self.vertices, &[&self.order], &self.levels)
            .into_iter()
            .map(|mesh| (mesh, look))
            .collect()
    }
}

impl BergMade {
    /// Blocks on `berg`'s carving: for a thread of its own.
    pub fn of(berg: Arc<drawing::iceberg::Iceberg>, making: LodMaking) -> Self {
        let growlers = 0..berg.planner().floating().len();
        BergMade {
            berg: IceMesh::of(berg.berg_mesh(), making),
            growlers: growlers
                .map(|index| IceMesh::of(berg.growler_mesh(index), making))
                .collect(),
            pictures: broken_ice::pictures().unwrap_or_else(|why| {
                log::error!("the ice's pictures: {why}");
                Vec::new()
            }),
        }
    }
}

/// A collapsing deck's items, in her ship space (the frame places them).
struct DeckItems {
    rim: Vec<DrawItem>,
    shards: Vec<Vec<DrawItem>>,
    loose: Vec<DrawItem>,
    torn: Vec<DrawItem>,
}

fn funnels_meshes(funnels: &[(Vec<DrawItem>, Vec<DrawItem>)]) -> Vec<shoal_render::MeshHandle> {
    let items = funnels
        .iter()
        .flat_map(|(casing, standing)| casing.iter().chain(standing));
    items.map(|item| item.mesh).collect()
}

fn deck_meshes(deck: &DeckItems) -> Vec<shoal_render::MeshHandle> {
    let items = deck
        .rim
        .iter()
        .chain(deck.shards.iter().flatten())
        .chain(&deck.loose)
        .chain(&deck.torn);
    items.map(|item| item.mesh).collect()
}

/// Bytes of a body uploaded per frame: a hull's tens of megabytes spread instead of stalling one.
const UPLOAD_BUDGET: usize = 6 << 20;

pub struct SinkingGpu {
    paints: Vec<MaterialHandle>,
    flash: MaterialHandle,
    splinter: LooseLook,
    chunk: LooseLook,
    flotsam: [LooseLook; 4],
    ring: Parts,
    bonuses: Vec<LooseLook>,
    bonus_meshes: Vec<MeshHandle>,
    /// In `loose_view::LOOKS`' order.
    props: Vec<LooseLook>,
    prop_meshes: Vec<MeshHandle>,
    /// A watertight door's leaf: a unit box (Unity's StructureView; the kit has no sliding leaf).
    leaf: Parts,
    coals: Coals,
    lip: MaterialHandle,
    hole: MaterialHandle,
    blown: MaterialHandle,
    rents: Vec<Option<(Parts, u32)>>,
    /// Oldest first: uploaded in that order once done (ADR 0085).
    rents_making: std::collections::VecDeque<RentMaking>,
    bodies: Vec<Option<Vec<DrawItem>>>,
    decks: Vec<DeckItems>,
    funnels: Vec<(Vec<DrawItem>, Vec<DrawItem>)>,
    /// Meshes of a half-uploaded piece since replaced, freed at the next upload.
    stale: Vec<shoal_render::MeshHandle>,
    waiting: Option<Bodies>,
    piece_up: Option<(usize, body::Uploading)>,
    /// One a frame; they become `funnels` and `decks` once every one is up.
    funnels_up: Vec<(Vec<DrawItem>, Vec<DrawItem>)>,
    decks_up: Vec<DeckItems>,
    berg: Option<(Parts, Vec<Parts>)>,
    berg_up: Option<BergMade>,
    ice_pictures: Vec<TextureHandle>,
    pub water: WaterGpu,
    own: Vec<MaterialHandle>,
}

impl SinkingGpu {
    /// `paints` in `ShipPaint`'s order; `finishes` the kit bonus models are drawn from.
    pub fn new(
        r: &mut Renderer,
        paints: Vec<MaterialHandle>,
        ring: Option<(f32, f32)>,
        kinds: &[Arc<BonusKind>],
        finishes: Option<&Finishes>,
    ) -> Self {
        let white = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.85, 0.85, 0.82, 1.0),
            roughness: 0.6,
            casts_shadow: false,
            ..Default::default()
        });
        let red = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.6, 0.06, 0.04, 1.0),
            roughness: 0.6,
            casts_shadow: false,
            ..Default::default()
        });
        let steel = gash_rents::BARE_STEEL.map(srgb_curve);
        let lip = r.add_material(&MaterialDesc {
            base_color: Vec4::new(steel[0], steel[1], steel[2], 1.0),
            metallic: 0.6,
            roughness: 0.55,
            emissive: Vec3::from(steel) * gash_rents::LIP_GLOW,
            casts_shadow: false,
            ..Default::default()
        });
        let sea = gash_rents::HOLE_SEA.map(srgb_curve);
        let hole = r.add_material(&MaterialDesc {
            base_color: Vec4::new(sea[0], sea[1], sea[2], 1.0),
            roughness: 1.0 - gash_rents::HOLE_SMOOTHNESS,
            emissive: Vec3::from(sea) * gash_rents::HOLE_GLOW,
            casts_shadow: false,
            ..Default::default()
        });
        // Black water behind plate blown in: the glow that shows a gash from afar lit it blue.
        let blown = r.add_material(&MaterialDesc {
            base_color: Vec4::new(sea[0], sea[1], sea[2], 1.0) * Vec4::new(0.3, 0.3, 0.3, 1.0),
            roughness: 0.5,
            casts_shadow: false,
            ..Default::default()
        });
        let flash = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.4, 0.3, 0.2, 1.0),
            roughness: 0.8,
            emissive: FLASH * FLASH_GLOW,
            ..Default::default()
        });
        let [splinter, chunk, plank, crate_, chair] = wreck_looks(r, finishes, &paints);
        let [.., belt] = drawing::flotsam::meshes();
        let belt = LooseLook {
            parts: upload(r, &belt, &[white, red]),
            fit: Mat4::IDENTITY,
        };
        let flotsam = [plank, crate_, chair, belt];
        // Unity's Lifebuoy and LifebuoyBand materials: sRGB, smoothness 0.35.
        let ring_paint = |r: &mut Renderer, colour: [f32; 3]| {
            let [red, green, blue] = colour.map(srgb_curve);
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(red, green, blue, 1.0),
                roughness: 0.65,
                ..Default::default()
            })
        };
        let ring_white = ring_paint(r, RING_WHITE);
        let ring_band = ring_paint(r, RING_BAND);
        let ring = ring.map_or_else(Vec::new, |(radius, tube)| {
            upload(r, &ring_builder(radius, tube), &[ring_white, ring_band])
        });
        // A bonus is its kind's mark, lit from within by BONUS_GLOW (Unity's LooseView).
        let bonus_coats: Vec<MaterialHandle> = kinds
            .iter()
            .map(|kind| {
                let mark = [kind.mark.x, kind.mark.y, kind.mark.z].map(|c| srgb_curve(c as f32));
                r.add_material(&MaterialDesc {
                    base_color: Vec4::new(mark[0], mark[1], mark[2], 1.0),
                    roughness: 0.5,
                    emissive: Vec3::from(mark) * drawing::loose_view::BONUS_GLOW,
                    ..Default::default()
                })
            })
            .collect();
        let (bonuses, bonus_meshes) = bonus_looks(r, kinds, &bonus_coats, finishes);
        let (props, prop_meshes) = prop_looks(r, finishes);
        let leaf = {
            let mut built = MeshBuilder::new(drawing::paint::ShipPaint::COUNT);
            built.cuboid(
                drawing::paint::ShipPaint::Steel as usize,
                Vec3::splat(-0.5),
                Vec3::splat(0.5),
            );
            upload(r, &built, &paints)
        };
        let coals = Coals::new(r, finishes);
        let mut own = vec![white, red, ring_white, ring_band, blown];
        own.extend_from_slice(&bonus_coats);
        own.extend_from_slice(coals.materials());
        SinkingGpu {
            paints,
            flash,
            splinter,
            chunk,
            flotsam,
            ring,
            bonuses,
            bonus_meshes,
            props,
            prop_meshes,
            leaf,
            coals,
            lip,
            hole,
            blown,
            rents: Vec::new(),
            rents_making: std::collections::VecDeque::new(),
            bodies: Vec::new(),
            decks: Vec::new(),
            funnels: Vec::new(),
            waiting: None,
            piece_up: None,
            funnels_up: Vec::new(),
            decks_up: Vec::new(),
            stale: Vec::new(),
            berg: None,
            berg_up: None,
            ice_pictures: Vec::new(),
            water: WaterGpu::new(r),
            own,
        }
    }

    /// Not her paints, which it was given.
    pub fn free(&mut self, r: &mut Renderer) {
        let mut meshes: Vec<MeshHandle> = Vec::new();
        let parts = |meshes: &mut Vec<MeshHandle>, parts: &Parts| {
            meshes.extend(parts.iter().map(|&(mesh, _)| mesh));
        };
        let items = |meshes: &mut Vec<MeshHandle>, items: &[DrawItem]| {
            meshes.extend(items.iter().map(|item| item.mesh));
        };
        let wreck = [&mut self.splinter, &mut self.chunk].into_iter();
        for look in wreck.chain(&mut self.flotsam) {
            parts(&mut meshes, &std::mem::take(&mut look.parts));
        }
        parts(&mut meshes, &self.ring);
        parts(&mut meshes, &self.leaf);
        meshes.extend(self.coals.take_meshes());
        meshes.append(&mut self.bonus_meshes);
        meshes.append(&mut self.prop_meshes);
        self.props.clear();
        self.bonuses.clear();
        for (each, _) in self.rents.drain(..).flatten() {
            parts(&mut meshes, &each);
        }
        // Rents still on their way are never uploaded: their tasks end on their own.
        self.rents_making.clear();
        for body in self.bodies.drain(..).flatten() {
            items(&mut meshes, &body);
        }
        if let Some((_, up)) = self.piece_up.take() {
            items(&mut meshes, &up.items);
        }
        meshes.append(&mut self.stale);
        let funnels = self.funnels.drain(..).chain(self.funnels_up.drain(..));
        meshes.extend(funnels_meshes(&funnels.collect::<Vec<_>>()));
        for deck in self.decks.drain(..).chain(self.decks_up.drain(..)) {
            meshes.extend(deck_meshes(&deck));
        }
        if let Some((berg, growlers)) = self.berg.take() {
            parts(&mut meshes, &berg);
            for growler in &growlers {
                parts(&mut meshes, growler);
            }
        }
        meshes.sort_unstable();
        meshes.dedup();
        for mesh in meshes {
            r.remove_mesh(mesh);
        }
        self.waiting = None;
        for material in [self.flash, self.lip, self.hole]
            .into_iter()
            .chain(self.own.drain(..))
        {
            r.remove_material(material);
        }
        self.berg_up = None;
        for picture in self.ice_pictures.drain(..) {
            r.remove_texture(picture);
        }
        self.water.free(r);
    }

    /// Uploaded from the next frame on, a piece a frame.
    pub fn take_bodies(&mut self, bodies: Bodies) {
        if let Some((_, up)) = self.piece_up.take() {
            self.stale.extend(up.items.iter().map(|item| item.mesh));
        }
        self.stale
            .extend(funnels_meshes(&std::mem::take(&mut self.funnels_up)));
        let decks = std::mem::take(&mut self.decks_up);
        self.stale.extend(decks.iter().flat_map(deck_meshes));
        self.bodies = bodies.pieces.iter().map(|_| None).collect();
        self.waiting = Some(bodies);
    }

    pub fn bodies_ready(&self) -> bool {
        self.waiting.is_none()
            && self.piece_up.is_none()
            && !self.bodies.is_empty()
            && self.bodies.iter().all(Option::is_some)
    }

    /// Uploaded from the next frame on, a picture a frame and then its meshes.
    pub fn take_iceberg(&mut self, made: BergMade) {
        self.berg_up = Some(made);
    }

    fn upload_iceberg(&mut self, r: &mut Renderer, made: BergMade) {
        if let Some(picture) = made.pictures.get(self.ice_pictures.len()) {
            self.ice_pictures.push(upload_texture(picture, r));
            self.berg_up = Some(made);
            return;
        }
        let [ice, growler_ice] = [false, true].map(|growler| {
            let look = r.add_material(&pictured(growler, &self.ice_pictures));
            self.own.push(look);
            look
        });
        let up = |r: &mut Renderer, mesh: &Option<IceMesh>, look| {
            (mesh.as_ref()).map_or_else(Vec::new, |mesh| mesh.uploaded(r, look))
        };
        let berg = up(r, &made.berg, ice);
        let growlers = made.growlers.iter().map(|each| up(r, each, growler_ice));
        self.berg = Some((berg, growlers.collect()));
    }

    pub fn uploading(&self) -> bool {
        self.waiting.is_some()
            || self.piece_up.is_some()
            || self.berg_up.is_some()
            || !self.rents_making.is_empty()
    }

    /// About `UPLOAD_BUDGET` of a body piece; once all are up, one funnel, then one deck.
    pub fn upload_some(&mut self, r: &mut Renderer) {
        for mesh in self.stale.drain(..) {
            r.remove_mesh(mesh);
        }
        if let Some(made) = self.berg_up.take() {
            return self.upload_iceberg(r, made);
        }
        if let Some((piece, up)) = &mut self.piece_up {
            if up.step(r, Mat4::IDENTITY, &self.paints, UPLOAD_BUDGET) {
                let piece = *piece;
                if let Some((_, mut up)) = self.piece_up.take() {
                    self.bodies[piece] = Some(up.take_items());
                }
            }
            return;
        }
        let Some(mut waiting) = self.waiting.take() else {
            return;
        };
        if let Some(body) = waiting.pieces.pop() {
            self.piece_up = Some((body.piece as usize, body::Uploading::new(body.chunked)));
            self.waiting = Some(waiting);
            return self.upload_some(r);
        }
        if let Some(funnel) = waiting.funnels.get(self.funnels_up.len()) {
            let casing = funnel
                .casing
                .as_ref()
                .map(|casing| body::upload_painted(r, casing, Mat4::IDENTITY, &self.paints))
                .unwrap_or_default();
            let standing = if funnel.standing.is_empty() {
                Vec::new()
            } else {
                body::upload_painted(r, &funnel.standing, Mat4::IDENTITY, &self.paints)
            };
            self.funnels_up.push((casing, standing));
        } else if let Some(deck) = waiting.decks.get(self.decks_up.len()) {
            let items = self.deck_items(r, deck);
            self.decks_up.push(items);
        }
        if self.funnels_up.len() < waiting.funnels.len()
            || self.decks_up.len() < waiting.decks.len()
        {
            self.waiting = Some(waiting);
            return;
        }
        let funnels = std::mem::replace(&mut self.funnels, std::mem::take(&mut self.funnels_up));
        let decks = std::mem::replace(&mut self.decks, std::mem::take(&mut self.decks_up));
        self.stale.extend(funnels_meshes(&funnels));
        self.stale.extend(decks.iter().flat_map(deck_meshes));
    }

    fn deck_items(&self, r: &mut Renderer, deck: &DeckMeshes) -> DeckItems {
        let mut painted = |built: &MeshBuilder| {
            if built.is_empty() && built.indoor.as_ref().is_none_or(|b| b.is_empty()) {
                return Vec::new();
            }
            body::upload_painted(r, built, Mat4::IDENTITY, &self.paints)
        };
        DeckItems {
            rim: painted(&deck.rim),
            shards: deck.shards.iter().map(&mut painted).collect(),
            loose: deck.loose.as_ref().map(&mut painted).unwrap_or_default(),
            torn: deck.torn.as_ref().map(&mut painted).unwrap_or_default(),
        }
    }

    /// A rent shows a few frames after torn; no frame waits on it (~25 ms on Titanic; ADR 0085).
    pub fn lay_rents(&mut self, r: &mut Renderer, rents: &gash_rents::GashRents, laid: &[usize]) {
        for &slot in laid {
            let Some(rent) = rents.torn().get(slot) else {
                continue;
            };
            let layers = if rent.inside {
                LAYER_INSIDE
                    | if rent.kept_from_sea() {
                        LAYER_NO_SEA
                    } else {
                        0
                    }
            } else {
                LAYER_OPEN_AIR
            };
            let (tear, making) = (rent.tear, r.lod_making());
            let task = Task::spawn("rent levels", move || {
                let (vertices, triangles) = tear.mesh().to_mesh();
                let kept: Vec<(usize, Vec<u32>)> = triangles
                    .into_iter()
                    .enumerate()
                    .filter(|(_, t)| !t.is_empty())
                    .collect();
                let levels = {
                    let parts: Vec<&[u32]> = kept.iter().map(|(_, t)| t.as_slice()).collect();
                    MeshLevels::of(bytemuck::cast_slice(&vertices), &parts, making)
                };
                RentMade {
                    vertices,
                    kept,
                    levels,
                }
            });
            self.rents_making.push_back(RentMaking {
                slot,
                layers,
                blown: rent.inside && tear.blown,
                task,
            });
        }
        // In the order they were laid, so a slot laid twice ends as its last.
        while self.rents_making.front().is_some_and(|m| m.task.is_done()) {
            let Some(making) = self.rents_making.pop_front() else {
                break;
            };
            let RentMaking {
                slot,
                layers,
                blown,
                task,
            } = making;
            let Some(Ok(made)) = task.take() else {
                continue;
            };
            if self.rents.len() <= slot {
                self.rents.resize_with(slot + 1, || None);
            }
            // A slot laid again drops its old meshes (ADR 0016).
            if let Some((old, _)) = self.rents[slot].take() {
                for (mesh, _) in old {
                    r.remove_mesh(mesh);
                }
            }
            let mut materials = [self.lip; gash_rents::PAINTS];
            materials[gash_rents::HOLE] = if blown { self.blown } else { self.hole };
            materials[gash_rents::PLATE] = self.lip;
            let parts: Vec<&[u32]> = made.kept.iter().map(|(_, t)| t.as_slice()).collect();
            let meshes = if made.vertices.is_empty() {
                Vec::new()
            } else {
                r.add_mesh_parts_made(bytemuck::cast_slice(&made.vertices), &parts, &made.levels)
            };
            let parts = meshes
                .into_iter()
                .zip(&made.kept)
                .map(|(mesh, (paint, _))| (mesh, materials[(*paint).min(materials.len() - 1)]))
                .collect();
            self.rents[slot] = Some((parts, layers));
        }
    }

    pub fn items(&self, frame: &Frame, out: &mut Vec<DrawItem>, lights: &mut Vec<LocalLight>) {
        if self.bodies_ready() {
            for &(piece, matrix) in &frame.pieces {
                if let Some(Some(items)) = self.bodies.get(piece as usize) {
                    out.extend(items.iter().map(|item| DrawItem {
                        transform: matrix,
                        wet: water::sea_wet(item.layers),
                        ..*item
                    }));
                }
            }
            for shown in &frame.decks {
                let Some(deck) = self.decks.get(shown.deck) else {
                    continue;
                };
                let flash = |item: &DrawItem, transform: Mat4| DrawItem {
                    transform,
                    material: if shown.lit { self.flash } else { item.material },
                    ..*item
                };
                if shown.rim {
                    out.extend(deck.rim.iter().map(|item| flash(item, shown.node)));
                }
                for (shard, place) in deck.shards.iter().zip(&shown.shards) {
                    out.extend(shard.iter().map(|item| flash(item, shown.node * *place)));
                }
                if shown.loose {
                    out.extend(deck.loose.iter().map(|item| flash(item, shown.node)));
                }
                if shown.torn {
                    out.extend(deck.torn.iter().map(|item| flash(item, shown.piece)));
                }
            }
            for shown in &frame.funnels {
                let Some((casing, standing)) = self.funnels.get(shown.funnel) else {
                    continue;
                };
                let at = |transform: Mat4| move |item: &DrawItem| DrawItem { transform, ..*item };
                out.extend(casing.iter().map(at(shown.piece)));
                out.extend(standing.iter().map(at(shown.standing)));
            }
        }

        let place =
            |out: &mut Vec<DrawItem>, parts: &Parts, at: Mat4, layers: u32| {
                out.extend(parts.iter().map(|&(mesh, material)| {
                    DrawItem::new(mesh, material, at).with_layers(layers)
                }));
            };
        for &at in &frame.splinters {
            let look = &self.splinter;
            place(out, &look.parts, at * look.fit, LAYER_OPEN_AIR);
        }
        for &at in &frame.chunks {
            let look = &self.chunk;
            let layers = LAYER_OPEN_AIR | LAYER_INSIDE;
            place(out, &look.parts, at * look.fit, layers);
        }
        for &(slot, at) in &frame.rents {
            if let Some(Some((parts, layers))) = self.rents.get(slot) {
                place(out, parts, at, *layers);
            }
        }
        for &(piece, at) in &frame.flotsam {
            let look = &self.flotsam[flotsam_index(piece)];
            place(out, &look.parts, at * look.fit, LAYER_OPEN_AIR);
        }
        for &(at, inside) in &frame.rings {
            place(out, &self.ring, at, crate::draw_layers::layers(inside));
        }
        for &(at, kind, inside) in &frame.props {
            if let Some(look) = self.props.get(kind) {
                let layers = crate::draw_layers::layers(inside);
                place(out, &look.parts, at * look.fit, layers);
            }
        }
        for &(at, inside) in &frame.leaves {
            place(out, &self.leaf, at, crate::draw_layers::layers(inside));
        }
        for &(at, kind, inside) in &frame.bonuses {
            if let Some(look) = self.bonuses.get(kind) {
                place(
                    out,
                    &look.parts,
                    at * look.fit,
                    crate::draw_layers::layers(inside),
                );
            }
        }
        if let (Some((at, growlers)), Some((berg, kept))) = (&frame.iceberg, &self.berg) {
            place(out, berg, *at, LAYER_OPEN_AIR);
            for (parts, at) in kept.iter().zip(growlers) {
                place(out, parts, *at, LAYER_OPEN_AIR);
            }
        }

        self.coals.items(&frame.fires, out);
        lights.extend(fire_lights(frame));
    }
}

/// Spots: one out of each mouth, a wash back onto its front, and a beam where a door is open.
pub fn fire_lights(frame: &Frame) -> impl Iterator<Item = LocalLight> + '_ {
    use drawing::furnace_fires::*;
    use drawing::machinery_fittings::FIRED_FRONT;
    frame.fires.iter().flat_map(|fire| {
        let open = fire.front.filter(|&(_, part)| part == FIRED_FRONT);
        let spot = |outer_deg: f32| {
            let outer = (outer_deg * 0.5).to_radians();
            LightKind::Spot {
                inner_cos: (outer * 0.2).cos(),
                outer_cos: outer.cos(),
            }
        };
        let beam = open.map(|(front, _)| LocalLight {
            id: crate::her_lights::ids::fire_beam(fire.fire),
            kind: spot(BEAM_ANGLE),
            position: fire.mouth,
            direction: (fire.out - front.y_axis.truncate().normalize_or(Vec3::Y) * BEAM_DOWN)
                .normalize_or(fire.out),
            color: COLOUR,
            intensity: lumens_to_candela(BEAM_LUMENS * fire.level),
            range: BEAM_RANGE,
            radius: 0.3,
            shadow: None,
            layers: LAYER_INSIDE,
            bounces: true,
        });
        [
            LocalLight {
                id: crate::her_lights::ids::fire(fire.fire, false),
                kind: spot(ANGLE),
                position: fire.mouth,
                direction: fire.out,
                color: COLOUR,
                intensity: lumens_to_candela(LUMENS * fire.level),
                range: RANGE,
                radius: 0.3,
                shadow: None,
                layers: LAYER_INSIDE,
                bounces: true,
            },
            LocalLight {
                id: crate::her_lights::ids::fire(fire.fire, true),
                kind: spot(WASH_ANGLE),
                position: fire.wash,
                direction: -fire.out,
                color: COLOUR,
                intensity: lumens_to_candela(WASH_LUMENS * fire.level),
                range: WASH_RANGE,
                radius: 0.2,
                shadow: None,
                layers: LAYER_INSIDE,
                bounces: true,
            },
        ]
        .into_iter()
        .chain(beam)
    })
}

const BONUS_SIDES: usize = 24;

struct LooseLook {
    parts: Parts,
    /// From the bonus's foot (`loose_view::bonus_fit` or `cylinder_fit`).
    fit: Mat4,
}

/// The icon's kit part, its Glow in the kind's coat, else a plain cylinder; a part uploaded once.
fn bonus_looks(
    r: &mut Renderer,
    kinds: &[Arc<BonusKind>],
    coats: &[MaterialHandle],
    finishes: Option<&Finishes>,
) -> (Vec<LooseLook>, Vec<MeshHandle>) {
    use drawing::loose_view::{bonus_fit, bonus_part, cylinder_fit};
    let mut meshes = Vec::new();
    let mut pieces: HashMap<usize, Vec<(Finish, MeshHandle)>> = HashMap::new();
    let mut cylinder = None;
    let mut looks = Vec::with_capacity(kinds.len());
    for (kind, &coat) in kinds.iter().zip(coats) {
        let (radius, height) = (kind.radius as f32, kind.height as f32);
        let modelled = finishes.and_then(|f| Some((f, f.kit.part(&bonus_part(kind))?)));
        let Some((finishes, index)) = modelled else {
            let mesh = *cylinder.get_or_insert_with(|| {
                let mut built = MeshBuilder::new(1);
                built.cylinder(0, Vec3::new(0.0, -0.5, 0.0), 1.0, 1.0, BONUS_SIDES, false);
                let mesh = upload(r, &built, &[coat])[0].0;
                meshes.push(mesh);
                mesh
            });
            looks.push(LooseLook {
                parts: vec![(mesh, coat)],
                fit: cylinder_fit(radius, height),
            });
            continue;
        };
        let part = finishes.kit.at(index);
        let uploaded = pieces.entry(index).or_insert_with(|| {
            let pieces = finishes.kit.pieces(index, false);
            let up = pieces.map(|(key, finish)| (finish, finishes.kit.upload(r, key)));
            let up: Vec<_> = up.collect();
            meshes.extend(up.iter().map(|&(_, mesh)| mesh));
            up
        });
        let paint = |finish: Finish| match finish {
            Finish::Glow => coat,
            _ => finishes.material(finish, true),
        };
        looks.push(LooseLook {
            parts: uploaded.iter().map(|&(f, mesh)| (mesh, paint(f))).collect(),
            fit: bonus_fit(part.min, part.max, radius, height),
        });
    }
    (looks, meshes)
}

/// `loose_view::LOOKS`' parts in their finishes; a part the kit has not is not drawn.
fn prop_looks(r: &mut Renderer, finishes: Option<&Finishes>) -> (Vec<LooseLook>, Vec<MeshHandle>) {
    let mut meshes = Vec::new();
    let looks = drawing::loose_view::LOOKS
        .iter()
        .map(|look| {
            let found = finishes.and_then(|f| Some((f, f.kit.part(look.part)?)));
            let Some((finishes, index)) = found else {
                log::warn!("sinking: no {} in the kit to draw", look.part);
                return LooseLook {
                    parts: Vec::new(),
                    fit: Mat4::IDENTITY,
                };
            };
            let kit = &finishes.kit;
            let part = kit.at(index);
            let laid = look.laid.and_then(|laid| kit.part(laid));
            let parts: Parts = (kit.pieces(index, false))
                .chain(laid.into_iter().flat_map(|at| kit.pieces(at, false)))
                .map(|(key, finish)| (kit.upload(r, key), finishes.material(finish, true)))
                .collect();
            meshes.extend(parts.iter().map(|&(mesh, _)| mesh));
            LooseLook {
                parts,
                fit: drawing::loose_view::prop_fit(part.min, part.max),
            }
        })
        .collect();
    (looks, meshes)
}

/// The kit's parts drawn of her sinking, for their levels to be made ahead of a match.
pub fn kit_parts(kinds: &[Arc<BonusKind>]) -> Vec<String> {
    let props = drawing::loose_view::LOOKS.iter();
    let props = props
        .flat_map(|look| [Some(look.part), look.laid])
        .flatten();
    let named = props
        .chain([BOARD_SHORT, BOARD, CRATE, CHAIR])
        .chain(super::lifts::MOVING)
        .chain(super::coals::FRONTS);
    let bonuses = kinds
        .iter()
        .map(|kind| drawing::loose_view::bonus_part(kind));
    named.map(str::to_owned).chain(bonuses).collect()
}

const BOARD_SHORT: &str = "broken_board_short";
const BOARD: &str = "broken_board";
const CRATE: &str = "stores_crate";
const CHAIR: &str = "steamer_chair";

/// Splinter, falling plank, and afloat a plank, a crate and a chair: the kit's, else plain boards.
fn wreck_looks(
    r: &mut Renderer,
    finishes: Option<&Finishes>,
    paints: &[MaterialHandle],
) -> [LooseLook; 5] {
    use drawing::deck_debris::DeckDebris;
    let [plank, crate_, chair, _] = drawing::flotsam::meshes();
    let made = [
        (BOARD_SHORT, DeckDebris::piece_mesh(), None),
        (BOARD, DeckDebris::chunk_mesh(), None),
        (BOARD_SHORT, plank, None),
        (CRATE, crate_, None),
        (CHAIR, chair, Some(drawing::flotsam::CHAIR)),
    ];
    made.map(|(part, boards, room)| {
        let found = finishes.and_then(|f| Some((f, f.kit.part(part)?)));
        let Some((finishes, index)) = found else {
            log::warn!("sinking: no {part} in the kit to draw");
            return LooseLook {
                parts: upload(r, &boards, &[paints[ShipPaint::Tread as usize]]),
                fit: Mat4::IDENTITY,
            };
        };
        let [low, high] = room.unwrap_or_else(|| {
            let corners = boards.to_mesh().0.into_iter().map(|v| Vec3::from(v.pos));
            corners.fold([Vec3::MAX, Vec3::MIN], |[low, high], at| {
                [low.min(at), high.max(at)]
            })
        });
        let part = finishes.kit.at(index);
        let scale = (high - low) / (part.max - part.min).max(Vec3::splat(1e-3));
        let pieces = finishes.kit.pieces(index, false);
        let pieces =
            pieces.map(|(key, of)| (finishes.kit.upload(r, key), finishes.material(of, false)));
        LooseLook {
            parts: pieces.collect(),
            fit: Mat4::from_translation(low)
                * Mat4::from_scale(scale)
                * Mat4::from_translation(-part.min),
        }
    })
}

/// A lifebuoy's two paints (Unity's `Lifebuoy` and `LifebuoyBand`), sRGB.
const RING_WHITE: [f32; 3] = [0.86, 0.85, 0.8];
const RING_BAND: [f32; 3] = [0.7, 0.1, 0.07];

/// Ring radius is the prop's radius less its height, the tube its height (Unity's `LooseView`).
pub fn ring_size(layout: &sim::ship_layout::ShipLayout) -> Option<(f32, f32)> {
    layout
        .props
        .iter()
        .find(|prop| prop.kind == drawing::ship_drawing::LIFEBUOY)
        .map(|prop| ((prop.radius - prop.height) as f32, prop.height as f32))
}

fn ring_builder(radius: f32, tube: f32) -> MeshBuilder {
    let (points, normals, bands) = drawing::loose_view::ring_mesh(radius, tube);
    let mut built = MeshBuilder::new(2);
    for (paint, band) in bands.iter().enumerate() {
        for triangle in band.chunks(3) {
            let corner = |k: usize| triangle[k] as usize;
            built.curved(
                paint,
                [0, 1, 2].map(|k| points[corner(k)]),
                [0, 1, 2].map(|k| normals[corner(k)]),
                [glam::Vec2::ZERO; 3],
            );
        }
    }
    built
}

fn flotsam_index(piece: Piece) -> usize {
    match piece {
        Piece::Plank => 0,
        Piece::Crate => 1,
        Piece::Chair => 2,
        Piece::Lifebelt => 3,
    }
}

fn upload(r: &mut Renderer, built: &MeshBuilder, materials: &[MaterialHandle]) -> Parts {
    let (vertices, triangles) = built.to_mesh();
    if vertices.is_empty() {
        return Vec::new();
    }
    let vertices: &[Vertex] = bytemuck::cast_slice(&vertices);
    let kept: Vec<(usize, &[u32])> = triangles
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.is_empty())
        .map(|(paint, t)| (paint, t.as_slice()))
        .collect();
    let parts: Vec<&[u32]> = kept.iter().map(|(_, t)| *t).collect();
    r.add_mesh_parts(vertices, &parts)
        .into_iter()
        .zip(&kept)
        .map(|(mesh, (paint, _))| (mesh, materials[(*paint).min(materials.len() - 1)]))
        .collect()
}
