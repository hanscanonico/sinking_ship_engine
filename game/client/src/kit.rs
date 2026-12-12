//! The models her fittings are drawn with: every mesh of `assets/models` (ADR 0003), named
//! `PART.FINISH` under its part's node, indexed by part, a piece to each finish. [`ModelKit::load`]
//! reads the baked cache for the game; [`ModelKit::read`] the glTF files, for the CPU and tests.

use drawing::fittings::Kit;
use drawing::paint::Finish;
use glam::{Mat4, Vec2, Vec3, Vec4};
use shoal_asset::bake::{self, AssetLibrary, BakeOptions, BakedTexture, ImageSource, TexRole};
use shoal_asset::AssetError;
use shoal_render::{
    MaterialDesc, MaterialHandle, MeshHandle, MeshLevels, Renderer, Surface, TextureHandle, Vertex,
    Wear, Window,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One mesh of a part: the finish it is modelled in, and its corners in the part's own space
/// (glTF's axes: across +X, up +Y, out of its wall +Z).
#[derive(Clone, Debug)]
pub struct Piece {
    pub finish: Finish,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// The corners' points and normals apart, as `fittings::stretched` reads them, and their
    /// places on the wear picture (`Vertex::uv1`, 0 to 1 across it).
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub baked: Vec<Vec2>,
}

impl Piece {
    fn new(finish: Finish, vertices: Vec<Vertex>, indices: Vec<u32>) -> Piece {
        Piece {
            finish,
            points: vertices.iter().map(|v| Vec3::from(v.pos)).collect(),
            normals: vertices.iter().map(|v| Vec3::from(v.normal)).collect(),
            baked: vertices.iter().map(|v| Vec2::from(v.uv1_f32())).collect(),
            vertices,
            indices,
        }
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// The piece as drawn mirrored (a placement whose determinant is negative): each triangle
    /// wound the other way, so its front stays the front once the mirror turns it inside out,
    /// and each tangent's hand turned, so its bitangent comes out the way the picture runs.
    pub fn mirrored(&self) -> (Vec<Vertex>, Vec<u32>) {
        let vertices = self
            .vertices
            .iter()
            .map(|v| Vertex {
                tangent: [v.tangent[0], v.tangent[1], v.tangent[2], -v.tangent[3]],
                // The rest as modelled, its place on the wear picture too.
                ..*v
            })
            .collect();
        let indices = self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|t| [t[0], t[2], t[1]])
            .collect();
        (vertices, indices)
    }
}

/// A part of the kit: its pieces, a finish each, and its box in its own space.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub pieces: Vec<Piece>,
    pub min: Vec3,
    pub max: Vec3,
}

/// A finish's look as the models carry it: the factors of the first material named for it, and
/// its baked textures' keys (none when read from the glTF files alone).
#[derive(Clone, Debug)]
pub struct FinishLook {
    pub desc: MaterialDesc,
    pub base_color: Option<u64>,
    pub normal: Option<u64>,
    pub orm: Option<u64>,
}

/// The models' parts by name, and each finish's look.
pub struct ModelKit {
    parts: Vec<Part>,
    index: HashMap<String, usize>,
    looks: Vec<Option<FinishLook>>,
    /// The baked textures the looks use, by key: uploaded by [`KitGpu::new`].
    textures: HashMap<u64, BakedTexture>,
    /// The models' wear picture ([`WEAR_PICTURE`]) baked, where the file is there; uploaded
    /// by [`KitGpu::new`]. None when read from the glTF alone.
    wear: Option<BakedTexture>,
    /// The meshes not named PART.FINISH (a figure's, an iceberg's own names): not parts.
    pub unnamed: Vec<String>,
}

/// `assets/models` ([`crate::asset_path`]).
pub fn models_dir() -> PathBuf {
    crate::asset_path("models")
}

/// A mesh's part and finish from its node's name, `PART.FINISH`.
pub fn part_and_finish(node: &str) -> Option<(&str, Finish)> {
    let dot = node.rfind('.')?;
    if dot == 0 {
        return None;
    }
    Some((&node[..dot], Finish::named(&node[dot + 1..])?))
}

/// One mesh read off a model, before it is filed: what `add` takes from either way in.
struct Read<'a> {
    node: &'a str,
    vertices: &'a [Vertex],
    indices: &'a [u32],
    transform: Mat4,
}

impl ModelKit {
    fn empty() -> ModelKit {
        ModelKit {
            parts: Vec::new(),
            index: HashMap::new(),
            looks: vec![None; Finish::COUNT],
            textures: HashMap::new(),
            wear: None,
            unnamed: Vec::new(),
        }
    }

    /// Every model of `dir` from the baked cache (`target/asset-cache`), baking first whatever is
    /// missing or stale (ADR 0003), with the textures its finishes' looks use and the models'
    /// wear picture where there is one. On any thread.
    pub fn load(dir: &Path) -> Result<ModelKit, AssetError> {
        let glbs = bake::find_models(dir);
        let cache = bake::default_cache_dir();
        let (library, _) = bake::load_or_bake(&glbs, &cache, BakeOptions::default())?;
        let mut kit = Self::from_library(library);
        kit.wear = baked_wear(&wear_picture(), &cache, BakeOptions::default())?;
        Ok(kit)
    }

    /// The kit of a baked library: its models' meshes, and the textures its looks use.
    pub fn from_library(library: AssetLibrary) -> ModelKit {
        let mut kit = ModelKit::empty();
        for model in &library.models {
            for part in &model.parts {
                kit.add(Read {
                    node: &part.node_name,
                    vertices: model.vertices(part),
                    indices: model.indices(part),
                    transform: part.transform,
                });
            }
            for material in &model.materials {
                let key = |i: Option<usize>| i.map(|i| model.textures[i].key);
                kit.look(
                    &material.name,
                    FinishLook {
                        desc: material.desc.into(),
                        base_color: key(material.base_color),
                        normal: key(material.normal),
                        orm: key(material.orm),
                    },
                );
            }
        }
        let AssetLibrary { mut textures, .. } = library;
        let used: Vec<u64> = kit
            .looks
            .iter()
            .flatten()
            .flat_map(|l| [l.base_color, l.normal, l.orm])
            .flatten()
            .collect();
        kit.textures = used
            .into_iter()
            .filter_map(|k| textures.remove(&k).map(|t| (k, t)))
            .collect();
        kit.done();
        kit
    }

    /// Every model of `dir` read straight from its glTF: corners and material factors, no
    /// picture (`shoal_asset::load_gltf_meshes`). For the tests.
    #[cfg(test)]
    pub fn read(dir: &Path) -> Result<ModelKit, AssetError> {
        let glbs = bake::find_models(dir);
        let models = std::thread::scope(|s| {
            let jobs: Vec<_> = glbs
                .iter()
                .map(|g| s.spawn(move || shoal_asset::load_gltf_meshes(g)))
                .collect();
            jobs.into_iter()
                .map(|j| j.join().expect("a model read"))
                .collect::<Result<Vec<_>, _>>()
        })?;
        let mut kit = ModelKit::empty();
        for model in &models {
            for part in &model.parts {
                kit.add(Read {
                    node: &part.node_name,
                    vertices: &part.mesh.vertices,
                    indices: &part.mesh.indices,
                    transform: part.transform,
                });
            }
            for material in &model.materials {
                kit.look(
                    &material.name,
                    FinishLook {
                        desc: material.desc.into(),
                        base_color: None,
                        normal: None,
                        orm: None,
                    },
                );
            }
        }
        kit.done();
        Ok(kit)
    }

    /// A mesh filed under its part, in the part's space (its node's transform baked in: the
    /// conventions make it the identity, but a model that strays is still drawn right).
    fn add(&mut self, read: Read) {
        let Some((part, finish)) = part_and_finish(read.node) else {
            self.unnamed.push(read.node.to_owned());
            return;
        };
        let vertices: Vec<Vertex> = if read.transform == Mat4::IDENTITY {
            read.vertices.to_vec()
        } else {
            let turned = read.transform.inverse().transpose();
            read.vertices
                .iter()
                .map(|v| {
                    let t = read
                        .transform
                        .transform_vector3(Vec3::from_slice(&v.tangent[..3]));
                    Vertex {
                        pos: read.transform.transform_point3(Vec3::from(v.pos)).into(),
                        normal: turned
                            .transform_vector3(Vec3::from(v.normal))
                            .normalize_or(Vec3::Y)
                            .into(),
                        tangent: t.normalize_or(Vec3::X).extend(v.tangent[3]).into(),
                        uv: v.uv,
                        uv1: v.uv1,
                    }
                })
                .collect()
        };
        let index = match self.index.get(part) {
            Some(&i) => i,
            None => {
                self.parts.push(Part {
                    name: part.to_owned(),
                    pieces: Vec::new(),
                    min: Vec3::splat(f32::MAX),
                    max: Vec3::splat(f32::MIN),
                });
                self.index.insert(part.to_owned(), self.parts.len() - 1);
                self.parts.len() - 1
            }
        };
        let into = &mut self.parts[index];
        for v in &vertices {
            into.min = into.min.min(Vec3::from(v.pos));
            into.max = into.max.max(Vec3::from(v.pos));
        }
        // One piece to each finish: a second mesh of the same finish joins the first.
        match into.pieces.iter_mut().find(|p| p.finish == finish) {
            Some(piece) => {
                let first = piece.vertices.len() as u32;
                let mut joined = std::mem::take(&mut piece.vertices);
                joined.extend(vertices);
                let mut indices = std::mem::take(&mut piece.indices);
                indices.extend(read.indices.iter().map(|i| i + first));
                *piece = Piece::new(finish, joined, indices);
            }
            None => into
                .pieces
                .push(Piece::new(finish, vertices, read.indices.to_vec())),
        }
    }

    /// A material's factors and textures kept as its finish's look, the first of each name.
    fn look(&mut self, name: &str, look: FinishLook) {
        if let Some(finish) = Finish::named(name) {
            self.looks[finish as usize].get_or_insert(look);
        }
    }

    /// Its parts' pieces in the order of the finishes, so a part is gathered alike whichever
    /// order its file had them in.
    fn done(&mut self) {
        for part in &mut self.parts {
            part.pieces.sort_by_key(|p| p.finish);
        }
    }

    /// A part's index by name, or None where no model has it.
    pub fn part(&self, name: &str) -> Option<usize> {
        self.index.get(name).copied()
    }

    #[cfg(test)]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// A part by index.
    pub fn at(&self, part: usize) -> &Part {
        &self.parts[part]
    }

    /// A piece's corners and triangles as it is uploaded: as modelled, or mirrored.
    pub fn piece_mesh(&self, key: PieceKey) -> (Cow<'_, [Vertex]>, Cow<'_, [u32]>) {
        let piece = &self.at(key.part as usize).pieces[key.piece as usize];
        if key.mirrored {
            let (vertices, indices) = piece.mirrored();
            (Cow::Owned(vertices), Cow::Owned(indices))
        } else {
            (
                Cow::Borrowed(&piece.vertices),
                Cow::Borrowed(&piece.indices),
            )
        }
    }

    /// A finish's look as the models carry it, if any model has a material of its name.
    pub fn finish_look(&self, finish: Finish) -> Option<&FinishLook> {
        self.looks[finish as usize].as_ref()
    }

    /// How many baked textures the looks use (none when read from the glTF alone).
    #[cfg(test)]
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// Whether the models' wear picture was there to read ([`WEAR_PICTURE`]).
    pub fn has_wear(&self) -> bool {
        self.wear.is_some()
    }
}

impl Kit for ModelKit {
    fn has(&self, part: &str) -> bool {
        self.index.contains_key(part)
    }
}

// ---------------------------------------------------------------------------------------------
// The finishes' looks

/// What her panes' glass lets through of the day (ADR 0034): old ship's glass, a little green.
/// From inside her, a pane on the day shows the sky beyond it; one on the dark only mirrors.
pub const PANE_THROUGH: Vec3 = Vec3::new(0.78, 0.82, 0.8);

/// What the eye whose exposure is set for her lamp-lit room sees of the day through a pane:
/// kept as it is up to PANE_KNEE (pre-exposed, 1 white), and over it PANE_KEEP of each stop, so
/// a sky some eight stops over the room still shows its gradient, its horizon and its clouds.
pub const PANE_KNEE: f32 = 0.25;
pub const PANE_KEEP: f32 = 0.3;

/// How far the waves of her old glass turn the view through it, radians; and the share of the
/// day on its outer face that the salt on it scatters into the view.
pub const PANE_WAVE: f32 = 0.006;
pub const PANE_HAZE: f32 = 0.03;

/// A pane that shows the day.
pub const PANE: Window = Window {
    through: PANE_THROUGH,
    knee: PANE_KNEE,
    keep: PANE_KEEP,
    wave: PANE_WAVE,
    haze: PANE_HAZE,
};

/// A pane with the dark behind it: it only mirrors.
pub const DARK_PANE: Window = Window {
    through: Vec3::ZERO,
    ..PANE
};

/// What is left of glass's own colour once drawn opaque: her panes are fittings on a wall with no
/// hole cut behind them, so Shoal's see-through glass (ADR 0028) would show the wall; a pane is
/// drawn as dark polished glass, its reflections its look.
pub const GLASS_SHOWS: f32 = 0.08;

/// A house's pane with no room of her data's behind it (Finish::Curtained, ADR 0043): the dark
/// of a room, a little warm, under what the glass mirrors; and the blind drawn behind it
/// (Finish::Blind), a buff holland as seen through the glass. Linear.
pub const CURTAINED: [f32; 3] = [0.028, 0.022, 0.016];
pub const BLIND: [f32; 3] = [0.36, 0.3, 0.21];

/// How bright a house's pane and its blind glow, against a lit port of her shell
/// (`paints::port_glow`), as her ports are lit (`paints::ports_lit`): the room's dark through the
/// glass, the blind lit from behind.
pub const CURTAINED_GLOW: f32 = 0.35;
pub const BLIND_GLOW: f32 = 0.9;

/// How bright a deck lamp's glass glows, in nits, lit (Finish::DeckLamp): a filament lamp in a
/// well glass.
pub const DECK_LAMP_NITS: f32 = 2500.0;

/// The finishes that glow as her ports are lit (ADR 0043), and their glow lit (linear RGB, nits):
/// the client writes each's material's emission as `paints::ports_lit` times it.
pub fn lit_with_her_ports() -> [(Finish, Vec3); 3] {
    let port = crate::paints::port_glow();
    let filament = shoal_render::kelvin(drawing::ship_lamps::KELVIN);
    [
        (Finish::Curtained, port * CURTAINED_GLOW),
        (Finish::Blind, port * BLIND_GLOW),
        (Finish::DeckLamp, filament * DECK_LAMP_NITS),
    ]
}

/// A finish's look where no model carries a material of its name (Unity's
/// `Assets/Art/Materials`): base colour (linear), metallic, roughness, and emission in nits.
fn plain(finish: Finish) -> ([f32; 3], f32, f32, [f32; 3]) {
    const NONE: [f32; 3] = [0.0; 3];
    match finish {
        Finish::Iron => ([0.04, 0.04, 0.045], 0.0, 0.45, NONE),
        Finish::White => ([0.8, 0.79, 0.74], 0.0, 0.45, NONE),
        Finish::Brass => ([0.71, 0.34, 0.064], 1.0, 0.22, NONE),
        Finish::Glass => ([0.82, 0.92, 0.88], 0.0, 0.03, NONE),
        Finish::Opal => ([0.86, 0.84, 0.78], 0.0, 0.15, NONE),
        Finish::Glow => ([1.0, 1.0, 1.0], 0.0, 0.5, NONE),
        Finish::Wood => ([0.34, 0.27, 0.23], 0.0, 0.35, NONE),
        Finish::Tread => ([0.69, 0.6, 0.52], 0.0, 0.8, NONE),
        Finish::Dark => ([0.012, 0.016, 0.02], 0.0, 0.04, NONE),
        Finish::Plate => ([0.52, 0.52, 0.52], 1.0, 0.45, NONE),
        Finish::Canvas => ([0.71, 0.64, 0.45], 0.0, 0.9, NONE),
        Finish::Ice => ([0.86, 0.93, 1.0], 0.0, 0.3, NONE),
        Finish::Linen => ([1.0, 0.977, 0.89], 0.0, 0.8, NONE),
        Finish::Baize => ([0.015, 0.107, 0.025], 0.0, 0.95, NONE),
        Finish::Upholstery => ([0.147, 0.006, 0.007], 0.0, 0.9, NONE),
        Finish::Leather => ([0.107, 0.03, 0.012], 0.0, 0.55, NONE),
        Finish::Bore => ([0.006, 0.007, 0.008], 0.0, 0.9, NONE),
        Finish::Shard => ([0.66, 0.84, 0.78], 0.0, 0.03, NONE),
        Finish::Bright => ([0.52, 0.52, 0.53], 1.0, 0.5, NONE),
        Finish::Coal => ([0.018, 0.018, 0.02], 0.0, 0.55, NONE),
        Finish::Fire => ([0.3, 0.09, 0.012], 0.0, 0.9, [8.0, 0.586, 0.0248]),
        Finish::Signal => ([0.42, 0.035, 0.03], 0.0, 0.45, NONE),
        Finish::Lane => ([0.78, 0.64, 0.06], 0.0, 0.65, NONE),
        Finish::Mirror => ([0.9, 0.9, 0.88], 1.0, 0.04, NONE),
        Finish::Serge => ([0.02, 0.025, 0.06], 0.0, 0.9, NONE),
        Finish::Letters => ([0.035, 0.04, 0.06], 0.0, 0.45, NONE),
        Finish::Faience => ([0.1, 0.25, 0.5], 0.0, 0.15, NONE),
        Finish::Celadon => ([0.4, 0.55, 0.45], 0.0, 0.15, NONE),
        Finish::Daylight => ([0.012, 0.016, 0.02], 0.0, 0.04, NONE),
        Finish::RedLetters => ([0.5, 0.04, 0.035], 0.0, 0.45, NONE),
        Finish::Tarpaulin => ([0.3, 0.3, 0.25], 0.0, 0.8, NONE),
        Finish::Damask => ([1.0, 0.99, 0.96], 0.0, 0.6, NONE),
        Finish::Lamplit => ([0.012, 0.016, 0.02], 0.0, 0.04, [35.0, 5.65, 0.53]),
        Finish::Curtained => (CURTAINED, 0.0, 0.04, NONE),
        Finish::Blind => (BLIND, 0.0, 0.7, NONE),
        Finish::DeckLamp => ([0.86, 0.84, 0.78], 0.0, 0.15, NONE),
    }
}

/// The finish whose textures a finish never a model's own borrows, tinted its own colour: a
/// hatch's tarred tarpaulin is canvas, a laid table's damask linen.
fn borrows(finish: Finish) -> Option<Finish> {
    match finish {
        Finish::Tarpaulin => Some(Finish::Canvas),
        Finish::Damask => Some(Finish::Linen),
        _ => None,
    }
}

/// A finish's material (textures apart, which [`KitGpu`] fills in from [`textures_of`]): the
/// models' own where they carry one, else its plain look; glass drawn as dark polished glass
/// casting no shadow; casting a shadow as told.
pub fn finish_desc(kit: &ModelKit, finish: Finish, casts: bool) -> MaterialDesc {
    let (rgb, metallic, roughness, emissive) = plain(finish);
    let own = kit.finish_look(finish);
    let borrowed = borrows(finish).and_then(|f| kit.finish_look(f));
    let mut desc = match (own, borrowed) {
        (Some(look), _) => look.desc.clone(),
        (None, Some(look)) => MaterialDesc {
            base_color: Vec4::new(rgb[0], rgb[1], rgb[2], 1.0),
            ..look.desc.clone()
        },
        (None, None) => MaterialDesc {
            base_color: Vec4::new(rgb[0], rgb[1], rgb[2], 1.0),
            metallic,
            roughness,
            ..MaterialDesc::default()
        },
    };
    if emissive != [0.0; 3] {
        desc.emissive = Vec3::from(emissive);
    }
    let glass = finish == Finish::Glass || finish == Finish::Shard;
    if glass {
        let tint = desc.base_color.truncate() * GLASS_SHOWS;
        desc.base_color = tint.extend(1.0);
        desc.metallic = 0.0;
        desc.roughness = 0.03;
        desc.alpha_cutoff = 0.0;
    }
    desc.casts_shadow = casts && !glass;
    desc.surface = match finish {
        Finish::Daylight => Surface::Window(PANE),
        Finish::Dark | Finish::Lamplit | Finish::Curtained => Surface::Window(DARK_PANE),
        _ => desc.surface,
    };
    desc
}

/// The baked textures a finish is drawn with (base colour, normal, ORM): its own look's, or
/// those of the finish it borrows from; glass none.
pub fn textures_of(kit: &ModelKit, finish: Finish) -> [Option<u64>; 3] {
    match kit
        .finish_look(finish)
        .or_else(|| borrows(finish).and_then(|f| kit.finish_look(f)))
    {
        Some(l) if finish != Finish::Glass && finish != Finish::Shard => {
            [l.base_color, l.normal, l.orm]
        }
        _ => [None; 3],
    }
}

// ---------------------------------------------------------------------------------------------
// The finishes' wear

/// The models' wear picture, under `assets` ([`crate::asset_path`]): one atlas baked for all of
/// them, which their second UVs lie on (`TEXCOORD_1`). Linear data, as `shoal_render::Wear`
/// reads it: occlusion in R, edge wear in G, grime in B; its top-left corner holds none.
pub const WEAR_PICTURE: &str = "textures/fittings_wear/wear.png";

/// Where [`WEAR_PICTURE`] is looked for.
pub fn wear_picture() -> PathBuf {
    crate::asset_path(WEAR_PICTURE)
}

/// The wear picture `picture` from the cache, baked first where missing or stale (linear data:
/// BC7, linear mips); None where there is no such file, and her fittings are drawn unworn.
fn baked_wear(
    picture: &Path,
    cache: &Path,
    options: BakeOptions,
) -> Result<Option<BakedTexture>, AssetError> {
    if !picture.is_file() {
        return Ok(None);
    }
    let source = ImageSource::new(picture, TexRole::Orm);
    Ok(bake::load_or_bake_images(&[source], cache, options)?.pop())
}

/// How a finish wears (`shoal_render::Wear`, its picture apart). Colours are linear RGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishWear {
    /// How much of the picture's occlusion is taken, 0 to 1.
    pub occlusion: f32,
    /// How readily its edges wear: 0 never, 1 a sharp edge wholly, more wider.
    pub wears: f32,
    /// What a worn edge shows, and how metallic and how rough it is.
    pub edge: [f32; 3],
    pub edge_metallic: f32,
    pub edge_roughness: f32,
    /// What its hollows are stained by (the base colour times it), and how rough they get.
    pub grime: [f32; 3],
    pub grime_roughness: f32,
}

impl FinishWear {
    /// Read from the picture `map`.
    pub fn on(&self, map: TextureHandle) -> Wear {
        Wear {
            map,
            occlusion: self.occlusion,
            wears: self.wears,
            edge: Vec3::from(self.edge),
            edge_metallic: self.edge_metallic,
            edge_roughness: self.edge_roughness,
            grime: Vec3::from(self.grime),
            grime_roughness: self.grime_roughness,
        }
    }
}

/// A finish whose edges wear: occlusion taken; how readily it wears, what a worn edge shows, its
/// metallic and roughness; what its hollows are stained by, and their roughness.
const fn worn(
    occlusion: f32,
    wears: f32,
    edge: [f32; 3],
    edge_metallic: f32,
    edge_roughness: f32,
    grime: [f32; 3],
    grime_roughness: f32,
) -> Option<FinishWear> {
    Some(FinishWear {
        occlusion,
        wears,
        edge,
        edge_metallic,
        edge_roughness,
        grime,
        grime_roughness,
    })
}

/// A finish with no edge to wear (cloth, glaze, coal): occlusion taken, and a light grime.
const fn soft(occlusion: f32, grime: [f32; 3], grime_roughness: f32) -> Option<FinishWear> {
    worn(occlusion, 0.0, [0.0; 3], 0.0, 0.0, grime, grime_roughness)
}

/// How each finish wears, or None for one drawn as it is: a line a finish, to tune by eye.
/// `worn(occlusion, wears, edge RGB, edge metallic, edge roughness, grime RGB, grime
/// roughness)`, or `soft(occlusion, grime RGB, grime roughness)` for one with no edge to wear.
#[rustfmt::skip]
pub fn finish_wear(finish: Finish) -> Option<FinishWear> {
    match finish {
        // Dark painted iron: wears readily to bare metal.
        Finish::Iron       => worn(1.0, 1.2, [0.30, 0.29, 0.28], 0.9, 0.35, [0.55, 0.48, 0.40], 0.9),
        // Paint over primer and steel.
        Finish::White      => worn(1.0, 0.8, [0.22, 0.19, 0.17], 0.5, 0.50, [0.62, 0.54, 0.44], 0.9),
        Finish::Signal     => worn(1.0, 0.8, [0.22, 0.19, 0.17], 0.5, 0.50, [0.62, 0.54, 0.44], 0.9),
        Finish::Lane       => worn(1.0, 0.8, [0.22, 0.19, 0.17], 0.5, 0.50, [0.62, 0.54, 0.44], 0.9),
        // Brass polished where hands and ropes go, tarnished in its hollows.
        Finish::Brass      => worn(1.0, 0.8, [1.00, 0.78, 0.34], 1.0, 0.15, [0.35, 0.33, 0.25], 0.7),
        // Bare steel.
        Finish::Bright     => worn(1.0, 0.8, [0.75, 0.75, 0.76], 1.0, 0.25, [0.40, 0.37, 0.33], 0.8),
        Finish::Plate      => worn(1.0, 0.8, [0.75, 0.75, 0.76], 1.0, 0.25, [0.40, 0.37, 0.33], 0.8),
        // Varnished wood: wears little, to the pale wood under it.
        Finish::Wood       => worn(1.0, 0.4, [0.45, 0.33, 0.22], 0.0, 0.75, [0.50, 0.45, 0.40], 0.9),
        Finish::Tread      => worn(1.0, 0.4, [0.45, 0.33, 0.22], 0.0, 0.75, [0.50, 0.45, 0.40], 0.9),
        // Cloth, hide, glaze and coal: no edge to wear.
        Finish::Canvas     => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Linen      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Baize      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Upholstery => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Leather    => soft(1.0, [0.80, 0.76, 0.70], 0.7),
        Finish::Serge      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Tarpaulin  => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Damask     => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Coal       => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Opal       => soft(1.0, [0.80, 0.76, 0.70], 0.5),
        Finish::Faience    => soft(1.0, [0.80, 0.76, 0.70], 0.5),
        Finish::Celadon    => soft(1.0, [0.80, 0.76, 0.70], 0.5),
        Finish::Bore       => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        // Glass and panes, what glows, letters and ice: as they are.
        Finish::Glass | Finish::Shard | Finish::Dark | Finish::Daylight => None,
        Finish::Lamplit | Finish::Curtained | Finish::Blind | Finish::DeckLamp => None,
        Finish::Glow | Finish::Fire | Finish::Mirror => None,
        Finish::Letters | Finish::RedLetters | Finish::Ice => None,
    }
}

/// A finish's material as the GPU draws it: [`finish_desc`] with its textures from `textures`
/// and, where the wear picture is there (`wear`) and the finish wears, its wear read from it.
fn textured(
    kit: &ModelKit,
    textures: &BTreeMap<u64, TextureHandle>,
    wear: Option<TextureHandle>,
    finish: Finish,
    casts: bool,
) -> MaterialDesc {
    let [base, normal, orm] = textures_of(kit, finish);
    let tex = |k: Option<u64>| k.and_then(|k| textures.get(&k).copied());
    let mut desc = finish_desc(kit, finish, casts);
    desc.base_color_tex = tex(base);
    desc.normal_tex = tex(normal);
    desc.orm_tex = tex(orm);
    desc.wear = wear.zip(finish_wear(finish)).map(|(map, w)| w.on(map));
    desc
}

// ---------------------------------------------------------------------------------------------
// On the GPU

/// A piece of a part as uploaded: as modelled, or mirrored (Unity's `MeshShare` for the pieces
/// themselves — one mesh to each, however many times it is set down).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PieceKey {
    pub part: u32,
    pub piece: u32,
    pub mirrored: bool,
}

/// A piece of a part drawn to a size its model does not have (`fittings::stretched`): its part's
/// space scaled by `scale`, as bits, the first negative where mirrored. Shared by every placement
/// of that size, each turning and moving it by a rigid place of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeKey {
    pub part: u32,
    pub piece: u32,
    pub scale: [u32; 3],
}

impl ShapeKey {
    /// The scale it is laid out at, as a place in the part's own space.
    pub fn place(&self) -> Mat4 {
        Mat4::from_scale(Vec3::from(self.scale.map(f32::from_bits)))
    }
}

/// What an instance of her fittings draws: a piece as modelled, or one at a shape's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MeshKey {
    Piece(PieceKey),
    Shape(ShapeKey),
}

/// The kit on the GPU: a material to each finish, casting a shadow or not; a mesh to each piece
/// and shape, uploaded when first asked for; and her stretches' gathered meshes, by what they hold.
pub struct KitGpu {
    materials: Vec<[MaterialHandle; 2]>,
    textures: BTreeMap<u64, TextureHandle>,
    /// The models' wear picture, where the kit has it.
    wear: Option<TextureHandle>,
    meshes: HashMap<PieceKey, MeshHandle>,
    shapes: HashMap<ShapeKey, MeshHandle>,
    pub chunks: drawing::mesh_share::MeshShare<Vec<(Finish, MeshHandle)>>,
    /// Levels of detail made ahead of the uploads, off the window's thread (ADR 0085): a mesh
    /// with none here has them made as it is uploaded.
    pub made: Levels,
}

/// The levels of detail of a dressing's meshes, made before they are uploaded: her kit's
/// pieces', her shapes' and her gathered stretches' (by what they hold, `Chunk::share_key`).
#[derive(Debug, Default, PartialEq)]
pub struct Levels {
    pub pieces: HashMap<PieceKey, MeshLevels>,
    pub shapes: HashMap<ShapeKey, MeshLevels>,
    pub chunks: HashMap<drawing::mesh_share::Key, MeshLevels>,
}

impl Levels {
    /// How many meshes' levels it holds.
    pub fn len(&self) -> usize {
        self.pieces.len() + self.shapes.len() + self.chunks.len()
    }
}

impl KitGpu {
    /// The finishes' materials made, and the textures they use uploaded, the wear picture among
    /// them where the kit has it. On the render thread.
    pub fn new(r: &mut Renderer, kit: &ModelKit) -> KitGpu {
        let mut keys: Vec<u64> = kit.textures.keys().copied().collect();
        keys.sort_unstable();
        let textures: BTreeMap<u64, TextureHandle> = keys
            .into_iter()
            .map(|k| (k, bake::upload_texture(&kit.textures[&k], r)))
            .collect();
        let wear = kit.wear.as_ref().map(|t| bake::upload_texture(t, r));
        let materials = Finish::ALL
            .iter()
            .map(|&finish| {
                [false, true]
                    .map(|casts| r.add_material(&textured(kit, &textures, wear, finish, casts)))
            })
            .collect();
        KitGpu {
            materials,
            textures,
            wear,
            meshes: HashMap::new(),
            shapes: HashMap::new(),
            chunks: Default::default(),
            made: Levels::default(),
        }
    }

    /// A shape's mesh, uploaded from its corners the first time it is asked for.
    pub fn shape(
        &mut self,
        r: &mut Renderer,
        key: ShapeKey,
        vertices: &[Vertex],
        indices: &[u32],
    ) -> MeshHandle {
        let made = self.made.shapes.get(&key);
        *self.shapes.entry(key).or_insert_with(|| match made {
            Some(levels) => r.add_mesh_slices_made(vertices, indices, levels),
            None => r.add_mesh_slices(vertices, indices),
        })
    }

    /// A finish's material, casting a shadow or not.
    pub fn material(&self, finish: Finish, casts: bool) -> MaterialHandle {
        self.materials[finish as usize][casts as usize]
    }

    /// The materials that glow as her ports are lit (`lit_with_her_ports`), each with its glow
    /// lit: casting a shadow and not.
    pub fn lit_with_her_ports(&self) -> Vec<(MaterialHandle, Vec3)> {
        lit_with_her_ports()
            .into_iter()
            .flat_map(|(finish, glow)| {
                [false, true].map(|casts| (self.material(finish, casts), glow))
            })
            .collect()
    }

    /// A finish's material, casting no shadow, glowing so bright (nits, linear RGB): a lamp's
    /// opal lit. Made anew each time asked.
    pub fn glowing(
        &self,
        r: &mut Renderer,
        kit: &ModelKit,
        finish: Finish,
        emissive: Vec3,
    ) -> MaterialHandle {
        let mut desc = textured(kit, &self.textures, self.wear, finish, false);
        desc.emissive = emissive;
        r.add_material(&desc)
    }

    /// A piece's mesh, uploaded the first time it is asked for.
    pub fn mesh(&mut self, r: &mut Renderer, kit: &ModelKit, key: PieceKey) -> MeshHandle {
        let made = self.made.pieces.get(&key);
        *self.meshes.entry(key).or_insert_with(|| {
            let (vertices, indices) = kit.piece_mesh(key);
            match made {
                Some(levels) => r.add_mesh_slices_made(&vertices, &indices, levels),
                None => r.add_mesh_slices(&vertices, &indices),
            }
        })
    }

    /// How many pieces' and shapes' meshes were uploaded.
    pub fn meshes(&self) -> usize {
        self.meshes.len() + self.shapes.len()
    }

    /// Its finishes' materials, with the kit they were made from: what draws a part apart from
    /// her fittings (a bonus aboard).
    pub fn finishes(&self, kit: Arc<ModelKit>) -> Finishes {
        Finishes {
            kit,
            materials: self.materials.clone(),
        }
    }
}

/// The kit and its finishes' materials as a ship's dressing made them ([`KitGpu::finishes`]):
/// freed with her, so held no longer than she is worn.
#[derive(Clone)]
pub struct Finishes {
    pub kit: Arc<ModelKit>,
    materials: Vec<[MaterialHandle; 2]>,
}

impl Finishes {
    /// A finish's material, casting a shadow or not.
    pub fn material(&self, finish: Finish, casts: bool) -> MaterialHandle {
        self.materials[finish as usize][casts as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn kit() -> ModelKit {
        ModelKit::read(&models_dir()).expect("the models")
    }

    #[test]
    fn a_mesh_is_named_part_dot_finish() {
        assert_eq!(
            part_and_finish("stowed_anchor.Iron"),
            Some(("stowed_anchor", Finish::Iron))
        );
        assert_eq!(part_and_finish("a.b.Brass"), Some(("a.b", Finish::Brass)));
        assert_eq!(part_and_finish("Body"), None);
        assert_eq!(part_and_finish(".Iron"), None);
        assert_eq!(part_and_finish("door.Gold"), None);
    }

    #[test]
    fn every_kind_of_bonus_has_a_model_with_its_colour_on_it() {
        let kit = kit();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/bonuses");
        let mut kinds = 0;
        for entry in std::fs::read_dir(&folder).expect("data/bonuses") {
            let path = entry.expect("a file").path();
            let file: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
            let kind = sim::bonus_kind::BonusKind {
                icon: file["icon"].as_str().expect("an icon").to_owned(),
                ..Default::default()
            };
            let name = drawing::loose_view::bonus_part(&kind);
            let part = kit.at(kit
                .part(&name)
                .unwrap_or_else(|| panic!("{path:?}: no {name}")));
            assert!(
                part.pieces.iter().any(|p| p.finish == Finish::Glow),
                "{name}: no Glow piece to wear its kind's mark"
            );
            let size = part.max - part.min;
            assert!(
                size.min_element() > 0.05 && size.max_element() < 0.5,
                "{name}: {size} is no bonus's size"
            );
            kinds += 1;
        }
        assert_eq!(kinds, 11, "the eleven kinds of data/bonuses");
    }

    #[test]
    fn the_kit_has_every_model_part_of_the_manifest() {
        let kit = kit();
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(models_dir().join("../manifest.json")).expect("manifest"),
        )
        .expect("manifest json");
        let mut meshes = 0;
        for (name, model) in manifest["models"].as_object().expect("models") {
            for mesh in model["meshes"].as_array().expect("meshes") {
                let node = mesh["node"].as_str().expect("node");
                let parent = mesh["parent"].as_str().expect("parent");
                let (part, finish) = part_and_finish(node).expect("PART.FINISH");
                assert_eq!(part, parent, "{name}: {node} under its part");
                let at = kit.part(part).unwrap_or_else(|| panic!("{name}: {part}"));
                assert!(
                    kit.at(at).pieces.iter().any(|p| p.finish == finish),
                    "{name}: {node}"
                );
                meshes += 1;
            }
        }
        assert!(meshes > 300, "{meshes} meshes");
        assert!(kit.unnamed.is_empty(), "{:?}", kit.unnamed);
        // Every piece's triangles index its own corners.
        for part in kit.parts() {
            for piece in &part.pieces {
                assert_eq!(piece.indices.len() % 3, 0);
                assert!(piece
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < piece.vertices.len()));
            }
            assert!(part.min.cmple(part.max).all(), "{} has a box", part.name);
        }
        // Materials are named for their finishes: the common ones carry the models' own look.
        for finish in [Finish::Iron, Finish::Brass, Finish::Wood, Finish::White] {
            assert!(kit.finish_look(finish).is_some(), "{finish:?}");
        }
        assert!(!kit.has("no_such_part"));
    }

    /// The game's way in, the baked cache, gives the glTF's own pieces and the textures its
    /// finishes use (one small model, baked uncompressed into a cache of its own).
    #[test]
    fn the_baked_kit_is_the_read_one_with_its_textures() {
        let glb = models_dir().join("anchors.glb");
        let cache = std::env::temp_dir().join(format!("kit-test-{}", std::process::id()));
        let options = BakeOptions {
            compress: false,
            ..BakeOptions::default()
        };
        let (library, _) =
            bake::load_or_bake(std::slice::from_ref(&glb), &cache, options).expect("baked");
        let baked = ModelKit::from_library(library);
        let _ = std::fs::remove_dir_all(&cache);
        let read = kit();
        let part = baked.at(baked.part("stowed_anchor").expect("an anchor"));
        let same = read.at(read.part("stowed_anchor").expect("an anchor"));
        assert_eq!(part.pieces.len(), same.pieces.len());
        for (a, b) in part.pieces.iter().zip(&same.pieces) {
            assert_eq!(a.finish, b.finish);
            assert_eq!(a.indices, b.indices);
            assert_eq!(a.points, b.points);
        }
        // Painted iron carries its set's three maps, which the kit keeps for the GPU.
        let iron = baked.finish_look(Finish::Iron).expect("iron");
        assert!(iron.base_color.is_some() && iron.orm.is_some() && iron.normal.is_some());
        assert_eq!(
            textures_of(&baked, Finish::Iron),
            [iron.base_color, iron.normal, iron.orm]
        );
        assert!(baked.texture_count() >= 3);
    }

    #[test]
    fn a_mirrored_piece_winds_the_other_way() {
        let piece = Piece::new(
            Finish::Iron,
            (0..3)
                .map(|i| Vertex {
                    pos: [i as f32, (i == 2) as u8 as f32, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [0.0, 0.0],
                    uv1: [1000 * i as u16, 65535],
                })
                .collect(),
            vec![0, 1, 2],
        );
        let (vertices, indices) = piece.mirrored();
        assert_eq!(indices, vec![0, 2, 1]);
        assert!(vertices.iter().all(|v| v.tangent[3] == -1.0));
        // Each corner is where it was on the wear picture, which the piece keeps as floats too.
        assert!(vertices
            .iter()
            .zip(&piece.vertices)
            .all(|(m, v)| m.uv1 == v.uv1));
        assert_eq!(vertices[2].uv1, [2000, 65535]);
        assert_eq!(piece.baked[2], Vec2::new(2000.0 / 65535.0, 1.0));
        // Mirrored by a placement, the mirrored copy's face looks the way its normal does.
        let mirror = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let p: Vec<Vec3> = indices
            .iter()
            .map(|&i| mirror.transform_point3(Vec3::from(vertices[i as usize].pos)))
            .collect();
        let face = (p[1] - p[0]).cross(p[2] - p[0]);
        let normal = mirror.inverse().transpose().transform_vector3(Vec3::Z);
        assert!(face.dot(normal) > 0.0, "front stays front");
    }

    /// Every finish wears as told or is left as it is: what glows, what is glass and her
    /// letters have none; what has no edge to wear is only shaded and stained.
    #[test]
    fn every_finish_wears_or_is_left_as_it_is() {
        use Finish::*;
        let none = [
            Glass, Shard, Dark, Daylight, Lamplit, Curtained, Blind, DeckLamp, Glow, Fire, Mirror,
            Letters, RedLetters, Ice,
        ];
        let soft = [
            Canvas, Linen, Baize, Upholstery, Leather, Serge, Tarpaulin, Damask, Coal, Opal,
            Faience, Celadon, Bore,
        ];
        let edged = [Iron, White, Signal, Lane, Brass, Bright, Plate, Wood, Tread];
        assert_eq!(none.len() + soft.len() + edged.len(), Finish::COUNT);
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        for finish in Finish::ALL {
            let Some(w) = finish_wear(finish) else {
                assert!(none.contains(&finish), "{finish:?} has no wear");
                continue;
            };
            assert!(!none.contains(&finish), "{finish:?} wears");
            assert_eq!(w.wears > 0.0, edged.contains(&finish), "{finish:?}");
            assert_eq!(w.wears == 0.0, soft.contains(&finish), "{finish:?}");
            assert!(unit(w.occlusion) && w.occlusion > 0.0, "{finish:?}");
            assert!(
                unit(w.edge_metallic) && unit(w.edge_roughness),
                "{finish:?}"
            );
            assert!(unit(w.grime_roughness) && w.wears <= 2.0, "{finish:?}");
            assert!(
                w.edge.iter().chain(&w.grime).all(|&c| unit(c)),
                "{finish:?}"
            );
            // A stain darkens; it never whitens or blackens what it lies on.
            assert!(w.grime.iter().all(|&c| c > 0.2 && c < 1.0), "{finish:?}");
            // As the renderer takes it, read from a picture.
            let map = TextureHandle::placeholder(7);
            let wear = w.on(map);
            assert_eq!((wear.map, wear.wears), (map, w.wears));
            assert_eq!(wear.edge, Vec3::from(w.edge));
            assert_eq!(wear.grime, Vec3::from(w.grime));
        }
        // Iron wears most readily, wood least of what wears.
        let wears = |f| finish_wear(f).expect("wears").wears;
        assert!(wears(Iron) > wears(White) && wears(White) > wears(Wood));
        assert_eq!(finish_wear(Brass).expect("brass").edge_metallic, 1.0);
    }

    /// With no wear picture (read from the glTF, or the file not there) no finish's material
    /// has any, and with one only the finishes that wear have it, read from that picture.
    #[test]
    fn a_finish_is_worn_only_where_the_picture_is_there() {
        let kit = kit();
        assert!(!kit.has_wear(), "read without pictures");
        let textures = BTreeMap::new();
        let map = TextureHandle::placeholder(5);
        for finish in Finish::ALL {
            for casts in [false, true] {
                let bare = textured(&kit, &textures, None, finish, casts);
                assert_eq!(bare.wear, None, "{finish:?}");
                let plain = finish_desc(&kit, finish, casts);
                assert_eq!(format!("{bare:?}"), format!("{plain:?}"), "{finish:?}");
                let worn = textured(&kit, &textures, Some(map), finish, casts);
                assert_eq!(worn.wear, finish_wear(finish).map(|w| w.on(map)));
                assert_eq!(worn.casts_shadow, plain.casts_shadow);
            }
        }
    }

    /// The wear picture bakes as linear data, its three channels as painted, with its mips; no
    /// file, no wear (and no error).
    #[test]
    fn the_wear_picture_is_baked_as_painted_or_left_out() {
        let dir = std::env::temp_dir().join(format!("kit-wear-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let (file, cache) = (dir.join("wear.png"), dir.join("cache"));
        let raw = BakeOptions {
            compress: false,
            ..BakeOptions::default()
        };
        assert!(baked_wear(&file, &cache, raw).expect("no file").is_none());
        // Its top-left corner none of each, one texel shut, on an edge and in a hollow.
        let mut picture = image::RgbImage::from_pixel(8, 8, image::Rgb([255, 0, 0]));
        picture.put_pixel(6, 5, image::Rgb([64, 200, 128]));
        picture.save(&file).expect("the picture written");
        let wear = baked_wear(&file, &cache, raw)
            .expect("baked")
            .expect("a picture");
        let again = baked_wear(&file, &cache, raw).expect("read").expect("it");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((wear.width, wear.height, wear.mip_count()), (8, 8, 4));
        assert_eq!(wear.format, shoal_asset::bc::TexFormat::Rgba8Unorm);
        let texels = wear.decode_rgba8(0);
        assert_eq!(texels[..3], [255, 0, 0], "none at the corner");
        assert_eq!(texels[(5 * 8 + 6) * 4..][..3], [64, 200, 128]);
        assert_eq!(again.key, wear.key);
        assert_eq!(again.decode_rgba8(0), texels);
        assert!(wear_picture().ends_with("assets/textures/fittings_wear/wear.png"));
    }

    #[test]
    fn every_finish_has_a_sensible_material() {
        let kit = kit();
        for finish in Finish::ALL {
            let desc = finish_desc(&kit, finish, true);
            assert!(desc.base_color.is_finite(), "{finish:?}");
            assert!((0.0..=1.0).contains(&desc.roughness), "{finish:?}");
            assert!((0.0..=1.0).contains(&desc.metallic), "{finish:?}");
            let glass = finish == Finish::Glass || finish == Finish::Shard;
            assert_eq!(desc.casts_shadow, !glass, "{finish:?}");
            assert!(!finish_desc(&kit, finish, false).casts_shadow);
        }
        assert!(finish_desc(&kit, Finish::Lamplit, false).emissive.x > 1.0);
        // Her panes are windows: one shows the day beyond it, the others only mirror.
        assert_eq!(
            finish_desc(&kit, Finish::Daylight, false).surface,
            Surface::Window(PANE)
        );
        assert_eq!(
            finish_desc(&kit, Finish::Daylight, false).emissive,
            Vec3::ZERO
        );
        for dark in [Finish::Dark, Finish::Lamplit, Finish::Curtained] {
            assert_eq!(
                finish_desc(&kit, dark, false).surface,
                Surface::Window(DARK_PANE)
            );
        }
        assert!(!finish_desc(&kit, Finish::Daylight, false)
            .surface
            .see_through());
        assert!(finish_desc(&kit, Finish::Glass, false).base_color.x < 0.1);
        // A house's pane, blind and lamp are dark till her ports are lit, and glow warm lit.
        for (finish, glow) in lit_with_her_ports() {
            assert_eq!(finish_desc(&kit, finish, false).emissive, Vec3::ZERO);
            assert!(glow.x > glow.z && glow.z > 0.0, "{finish:?}");
        }
        // Read without textures, no finish names one; a tarpaulin borrows canvas's factors.
        assert!(Finish::ALL
            .iter()
            .all(|&f| textures_of(&kit, f) == [None; 3]));
        let tarpaulin = finish_desc(&kit, Finish::Tarpaulin, false);
        assert_eq!(tarpaulin.base_color, Vec4::new(0.3, 0.3, 0.25, 1.0));
        assert_eq!(
            tarpaulin.uv_scale,
            kit.finish_look(Finish::Canvas)
                .expect("canvas")
                .desc
                .uv_scale
        );
    }
}
