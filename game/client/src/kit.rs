//! The models her fittings are drawn with: meshes named PART.FINISH under their part (ADR 0003).

use drawing::fittings::Faces;
use drawing::paint::Finish;
use drawing::part_kit::Kit;
use glam::{Mat4, Vec2, Vec3, Vec4};
use shoal_asset::bake::{self, AssetLibrary, BakeOptions, ImageSource};
use shoal_asset::baked::{BakedTexture, TexRole};
use shoal_asset::{gpu, AssetError};
use shoal_jobs::JobPool;
use shoal_render::{
    LodMaking, MaterialDesc, MaterialHandle, MeshHandle, MeshLevels, Renderer, Surface,
    TextureHandle, Vertex, Wear, Window,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Metres: a mirror's glass is a slab no thicker, its lesser side at least `GLASS_LEAST`.
const GLASS_THIN: f32 = 0.02;
const GLASS_LEAST: f32 = 0.15;

/// A flat mirror's face: its middle, the way it faces, half its diagonal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub middle: Vec3,
    pub facing: Vec3,
    pub radius: f32,
}

impl Glass {
    pub fn placed(&self, place: Mat4) -> Glass {
        let turned = place.inverse().transpose();
        Glass {
            middle: place.transform_point3(self.middle),
            facing: turned.transform_vector3(self.facing).normalize_or_zero(),
            radius: self.radius * place.transform_vector3(Vec3::ONE).abs().max_element(),
        }
    }
}

/// Corners in the part's own space, glTF's axes: across +X, up +Y, out of its wall +Z.
#[derive(Clone, Debug)]
pub struct Piece {
    pub finish: Finish,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// As `fittings::stretched` reads them; `baked` is `Vertex::uv1`, 0 to 1.
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub laid: Vec<Vec2>,
    pub baked: Vec<Vec2>,
}

impl Piece {
    fn new(finish: Finish, vertices: Vec<Vertex>, indices: Vec<u32>) -> Piece {
        Piece {
            finish,
            points: vertices.iter().map(|v| Vec3::from(v.pos)).collect(),
            normals: vertices.iter().map(|v| Vec3::from(v.normal)).collect(),
            laid: vertices.iter().map(|v| Vec2::from(v.uv)).collect(),
            baked: vertices.iter().map(|v| Vec2::from(v.uv1_f32())).collect(),
            vertices,
            indices,
        }
    }

    pub fn faces(&self) -> Faces<'_> {
        Faces {
            points: &self.points,
            normals: &self.normals,
            laid: &self.laid,
            baked: &self.baked,
            corners: &self.indices,
        }
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// A thin slab's face out of its wall, the model's back standing at zero; none for a bowl.
    pub fn flat_glass(&self) -> Option<Glass> {
        let low = self.points.iter().copied().reduce(Vec3::min)?;
        let high = self.points.iter().copied().reduce(Vec3::max)?;
        let size = high - low;
        let thin = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b]))?;
        let mut face = size;
        face[thin] = 0.0;
        if size[thin] > GLASS_THIN || face.max_element() - face.length() > -GLASS_LEAST {
            return None;
        }
        let front = if high[thin].abs() >= low[thin].abs() {
            high[thin]
        } else {
            low[thin]
        };
        let mut middle = (low + high) * 0.5;
        middle[thin] = front;
        let mut facing = Vec3::ZERO;
        facing[thin] = if front < 0.0 { -1.0 } else { 1.0 };
        Some(Glass {
            middle,
            facing,
            radius: face.length() * 0.5,
        })
    }

    /// For a placement whose determinant is negative: winding and tangents' hand turned.
    pub fn mirrored(&self) -> (Vec<Vertex>, Vec<u32>) {
        let vertices = self
            .vertices
            .iter()
            .map(|v| Vertex {
                tangent: [v.tangent[0], v.tangent[1], v.tangent[2], -v.tangent[3]],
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

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub pieces: Vec<Piece>,
    pub min: Vec3,
    pub max: Vec3,
}

/// The first material named for a finish; no texture keys when read from the glTF alone.
#[derive(Clone, Debug)]
struct FinishLook {
    pub desc: MaterialDesc,
    pub base_color: Option<u64>,
    pub normal: Option<u64>,
    pub orm: Option<u64>,
}

pub struct ModelKit {
    parts: Vec<Part>,
    index: HashMap<String, usize>,
    looks: Vec<Option<FinishLook>>,
    textures: HashMap<u64, BakedTexture>,
    /// None when read from the glTF alone or the file is missing.
    wear: Option<BakedTexture>,
    /// Meshes not named PART.FINISH (a figure's, an iceberg's).
    pub unnamed: Vec<String>,
    /// Of the pieces drawn apart from her fittings: made anew at each match, they froze its start.
    levels: Mutex<HashMap<PieceKey, Arc<MeshLevels>>>,
}

pub fn models_dir() -> PathBuf {
    crate::asset_path("models")
}

fn part_and_finish(node: &str) -> Option<(&str, Finish)> {
    let dot = node.rfind('.')?;
    if dot == 0 {
        return None;
    }
    Some((&node[..dot], Finish::named(&node[dot + 1..])?))
}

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
            levels: Mutex::default(),
        }
    }

    /// From the baked cache, baking what is missing or stale first (ADR 0003). On any thread.
    pub fn load(dir: &Path) -> Result<ModelKit, AssetError> {
        let glbs = bake::find_models(dir);
        let cache = bake::default_cache_dir();
        let (library, _) = bake::load_or_bake(&glbs, &cache, BakeOptions::default())?;
        let mut kit = Self::from_library(library);
        kit.wear = baked_wear(&wear_picture(), &cache, BakeOptions::default())?;
        Ok(kit)
    }

    fn from_library(library: AssetLibrary) -> ModelKit {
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

    /// Straight from the glTF, no pictures. For the tests.
    #[cfg(test)]
    pub fn read(dir: &Path) -> Result<ModelKit, AssetError> {
        let glbs = bake::find_models(dir);
        let models = shoal_os::thread::scope(|s| {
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

    /// Its node's transform baked in: the identity by convention, but a stray model draws right.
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

    /// The first material of each finish's name wins.
    fn look(&mut self, name: &str, look: FinishLook) {
        if let Some(finish) = Finish::named(name) {
            self.looks[finish as usize].get_or_insert(look);
        }
    }

    /// Pieces sorted by finish, so a part gathers alike whatever order its file had them in.
    fn done(&mut self) {
        for part in &mut self.parts {
            part.pieces.sort_by_key(|p| p.finish);
        }
    }

    pub fn part(&self, name: &str) -> Option<usize> {
        self.index.get(name).copied()
    }

    #[cfg(test)]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn at(&self, part: usize) -> &Part {
        &self.parts[part]
    }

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

    /// All of a part's, in their order.
    pub fn pieces(&self, part: usize, mirrored: bool) -> impl Iterator<Item = (PieceKey, Finish)> {
        let pieces = self.at(part).pieces.iter().enumerate();
        let keys = pieces.map(move |(piece, made)| {
            let key = PieceKey {
                part: part as u32,
                piece: piece as u32,
                mirrored,
            };
            (key, made.finish)
        });
        keys.collect::<Vec<_>>().into_iter()
    }

    /// Once a process, on any thread.
    fn levels_of(&self, key: PieceKey, making: LodMaking) -> Arc<MeshLevels> {
        let held = || self.levels.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(levels) = held().get(&key) {
            return Arc::clone(levels);
        }
        let (vertices, indices) = self.piece_mesh(key);
        let levels = Arc::new(MeshLevels::of_one(&vertices, &indices, making));
        Arc::clone(held().entry(key).or_insert(levels))
    }

    /// Those `named` made ahead, as they stand and mirrored, for `upload` on the window's thread.
    pub fn ready_levels(&self, named: &[String], making: LodMaking, pool: &JobPool) {
        let parts: BTreeSet<usize> = named.iter().filter_map(|name| self.part(name)).collect();
        let keys: Vec<PieceKey> = (parts.into_iter())
            .flat_map(|part| [false, true].map(|mirrored| self.pieces(part, mirrored)))
            .flatten()
            .map(|(key, _)| key)
            .collect();
        pool.par_map(&keys, 1, |&key| {
            self.levels_of(key, making);
        });
    }

    /// A mesh of its own, the caller's to free.
    pub fn upload(&self, r: &mut Renderer, key: PieceKey) -> MeshHandle {
        let (vertices, indices) = self.piece_mesh(key);
        let levels = self.levels_of(key, r.lod_making());
        r.add_mesh_slices_made(&vertices, &indices, &levels)
    }

    fn finish_look(&self, finish: Finish) -> Option<&FinishLook> {
        self.looks[finish as usize].as_ref()
    }

    #[cfg(test)]
    fn texture_count(&self) -> usize {
        self.textures.len()
    }

    pub fn has_wear(&self) -> bool {
        self.wear.is_some()
    }
}

impl Kit for ModelKit {
    fn has(&self, part: &str) -> bool {
        self.index.contains_key(part)
    }
}

/// Old ship's glass, a little green (ADR 0034).
const PANE_THROUGH: Vec3 = Vec3::new(0.78, 0.82, 0.8);

/// Day kept to PANE_KNEE, then PANE_KEEP a stop: a sky 8 stops over her room still shows clouds.
const PANE_KNEE: f32 = 0.25;
const PANE_KEEP: f32 = 0.4;

/// Radians her old glass's waves turn the view; PANE_HAZE the share of day its salt scatters.
const PANE_WAVE: f32 = 0.002;
const PANE_HAZE: f32 = 0.03;

const PANE: Window = Window {
    through: PANE_THROUGH,
    knee: PANE_KNEE,
    keep: PANE_KEEP,
    wave: PANE_WAVE,
    haze: PANE_HAZE,
};

const DARK_PANE: Window = Window {
    through: Vec3::ZERO,
    ..PANE
};

/// Milk glass: it scatters half the day on it into her, warmed so a blue sky leaves it white.
const MILK_PANE: Window = Window {
    through: Vec3::new(0.078, 0.057, 0.041),
    knee: 0.5,
    haze: 10.0,
    ..PANE
};

/// The smoking room's stained glass: each colour lets its own share of the day through.
const fn stained(through: Vec3) -> Window {
    Window {
        through,
        knee: 0.4,
        haze: 6.0,
        ..PANE
    }
}

const PALE_PANE: Window = stained(Vec3::new(0.085, 0.066, 0.036));
const AMBER_PANE: Window = stained(Vec3::new(0.095, 0.034, 0.005));
const SEA_PANE: Window = stained(Vec3::new(0.010, 0.038, 0.040));

/// Panes are opaque (no hole behind them for ADR 0028's glass): drawn as dark polished glass.
const GLASS_SHOWS: f32 = 0.08;
/// How much of what is behind a pane in a hole its salt and dust cover.
const CLEAR_COVERS: f32 = 0.05;

/// A house's pane with no room behind it (ADR 0043), and its buff holland blind. Linear.
pub const CURTAINED: [f32; 3] = [0.028, 0.022, 0.016];
const BLIND: [f32; 3] = [0.36, 0.3, 0.21];

/// Unity's `Assets/Art/Materials`: linear base colour, metallic, roughness, emission in nits.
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
        Finish::Hemp => ([0.32, 0.19, 0.08], 0.0, 0.95, NONE),
        Finish::Painting => ([0.2, 0.18, 0.14], 0.0, 0.8, NONE),
        Finish::Tapestry => ([0.26, 0.26, 0.2], 0.0, 0.95, NONE),
        // Not all metal: the rooms' probes are dim, and silver would stand black in them.
        Finish::Silver => ([0.9, 0.87, 0.81], 0.85, 0.16, NONE),
        Finish::Daylight => ([0.012, 0.016, 0.02], 0.0, 0.04, NONE),
        Finish::RedLetters => ([0.5, 0.04, 0.035], 0.0, 0.45, NONE),
        Finish::Tarpaulin => ([0.3, 0.3, 0.25], 0.0, 0.8, NONE),
        Finish::Damask => ([1.0, 0.99, 0.96], 0.0, 0.6, NONE),
        Finish::Lamplit => ([0.012, 0.016, 0.02], 0.0, 0.04, [35.0, 5.65, 0.53]),
        Finish::Curtained => (CURTAINED, 0.0, 0.04, NONE),
        Finish::Blind => (BLIND, 0.0, 0.7, NONE),
        Finish::DeckLamp => ([0.86, 0.84, 0.78], 0.0, 0.15, NONE),
        Finish::Clear => ([0.82, 0.92, 0.88], 0.0, 0.03, NONE),
        Finish::Oak => ([0.4, 0.2, 0.08], 0.0, 0.4, NONE),
        Finish::Lino => ([0.62, 0.55, 0.42], 0.0, 0.5, NONE),
        // Not all metal, as silver is not.
        Finish::Bronze => ([0.2, 0.115, 0.055], 0.6, 0.38, NONE),
        Finish::Milk => ([0.7, 0.69, 0.65], 0.0, 0.35, NONE),
        Finish::Brocade => ([0.52, 0.42, 0.28], 0.0, 0.8, NONE),
        Finish::PaleGlass => ([0.5, 0.44, 0.3], 0.0, 0.2, NONE),
        Finish::AmberGlass => ([0.42, 0.17, 0.03], 0.0, 0.2, NONE),
        Finish::SeaGlass => ([0.05, 0.19, 0.22], 0.0, 0.2, NONE),
        Finish::RoseSilk => ([0.71, 0.32, 0.25], 0.0, 0.75, NONE),
        Finish::Varnish => ([0.3, 0.1, 0.03], 0.0, 0.32, NONE),
    }
}

/// Textures borrowed and tinted its own colour: tarred tarpaulin is canvas, damask linen.
fn borrows(finish: Finish) -> Option<Finish> {
    match finish {
        Finish::Tarpaulin => Some(Finish::Canvas),
        Finish::Damask => Some(Finish::Linen),
        _ => None,
    }
}

/// Textures apart ([`textures_of`]); glass is dark polished glass casting no shadow.
fn finish_desc(kit: &ModelKit, finish: Finish, casts: bool) -> MaterialDesc {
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
    let glass = drawing::fittings::Coats::is_glass(finish);
    if glass {
        let tint = desc.base_color.truncate();
        desc.base_color = match finish {
            Finish::Clear => tint.extend(CLEAR_COVERS),
            _ => (tint * GLASS_SHOWS).extend(1.0),
        };
        desc.metallic = 0.0;
        desc.roughness = 0.03;
        desc.alpha_cutoff = 0.0;
    }
    desc.casts_shadow = casts && !glass;
    desc.surface = match finish {
        Finish::Daylight => Surface::Window(PANE),
        Finish::Dark | Finish::Lamplit | Finish::Curtained => Surface::Window(DARK_PANE),
        Finish::Milk => Surface::Window(MILK_PANE),
        Finish::PaleGlass => Surface::Window(PALE_PANE),
        Finish::AmberGlass => Surface::Window(AMBER_PANE),
        Finish::SeaGlass => Surface::Window(SEA_PANE),
        Finish::Clear => Surface::Glass,
        _ => desc.surface,
    };
    desc
}

/// Base colour, normal, ORM; glass none.
fn textures_of(kit: &ModelKit, finish: Finish) -> [Option<u64>; 3] {
    match kit
        .finish_look(finish)
        .or_else(|| borrows(finish).and_then(|f| kit.finish_look(f)))
    {
        Some(l) if !drawing::fittings::Coats::is_glass(finish) => [l.base_color, l.normal, l.orm],
        _ => [None; 3],
    }
}

/// One atlas on the models' second UVs, linear: occlusion R, edge wear G, grime B; none top-left.
pub const WEAR_PICTURE: &str = "textures/fittings_wear/wear.png";

fn wear_picture() -> PathBuf {
    crate::asset_path(WEAR_PICTURE)
}

/// Linear data (BC7, linear mips); None where the file is missing: her fittings drawn unworn.
fn baked_wear(
    picture: &Path,
    cache: &Path,
    options: BakeOptions,
) -> Result<Option<BakedTexture>, AssetError> {
    if !shoal_os::is_file(picture) {
        return Ok(None);
    }
    let source = ImageSource::new(picture, TexRole::Orm);
    Ok(bake::load_or_bake_images(&[source], cache, options)?.pop())
}

/// `shoal_render::Wear` without its picture. Colours linear RGB.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FinishWear {
    /// 0 to 1.
    pub occlusion: f32,
    /// 0 never, 1 a sharp edge wholly, more wider.
    pub wears: f32,
    pub edge: [f32; 3],
    pub edge_metallic: f32,
    pub edge_roughness: f32,
    /// Times the base colour in its hollows.
    pub grime: [f32; 3],
    pub grime_roughness: f32,
}

impl FinishWear {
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

/// No edge to wear (cloth, glaze, coal).
const fn soft(occlusion: f32, grime: [f32; 3], grime_roughness: f32) -> Option<FinishWear> {
    worn(occlusion, 0.0, [0.0; 3], 0.0, 0.0, grime, grime_roughness)
}

/// None for a finish drawn as it is; tuned by eye.
#[rustfmt::skip]
fn finish_wear(finish: Finish) -> Option<FinishWear> {
    match finish {
        // Dark painted iron: wears readily to bare metal.
        Finish::Iron       => worn(1.0, 1.2, [0.30, 0.29, 0.28], 0.9, 0.35, [0.55, 0.48, 0.40], 0.9),
        // Paint over primer and steel.
        Finish::White      => worn(1.0, 0.8, [0.22, 0.19, 0.17], 0.5, 0.50, [0.62, 0.54, 0.44], 0.9),
        Finish::Signal     => worn(1.0, 0.8, [0.22, 0.19, 0.17], 0.5, 0.50, [0.62, 0.54, 0.44], 0.9),
        Finish::Lane       => worn(1.0, 0.8, [0.22, 0.19, 0.17], 0.5, 0.50, [0.62, 0.54, 0.44], 0.9),
        // Polished where hands and ropes go, tarnished in its hollows.
        Finish::Brass      => worn(1.0, 0.8, [1.00, 0.78, 0.34], 1.0, 0.15, [0.35, 0.33, 0.25], 0.7),
        Finish::Bright     => worn(1.0, 0.8, [0.75, 0.75, 0.76], 1.0, 0.25, [0.40, 0.37, 0.33], 0.8),
        Finish::Plate      => worn(1.0, 0.8, [0.75, 0.75, 0.76], 1.0, 0.25, [0.40, 0.37, 0.33], 0.8),
        // Varnished: wears little, to the pale wood under it.
        Finish::Wood       => worn(1.0, 0.4, [0.45, 0.33, 0.22], 0.0, 0.75, [0.50, 0.45, 0.40], 0.9),
        Finish::Tread      => worn(1.0, 0.4, [0.45, 0.33, 0.22], 0.0, 0.75, [0.50, 0.45, 0.40], 0.9),
        Finish::Oak        => worn(1.0, 0.3, [0.62, 0.45, 0.28], 0.0, 0.7, [0.42, 0.34, 0.27], 0.85),
        Finish::Bronze     => worn(1.0, 0.6, [0.62, 0.40, 0.20], 0.8, 0.30, [0.30, 0.33, 0.26], 0.8),
        Finish::Lino       => soft(1.0, [0.74, 0.68, 0.60], 0.75),
        Finish::Canvas    => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Linen      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Baize      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Upholstery => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Leather    => soft(1.0, [0.80, 0.76, 0.70], 0.7),
        Finish::Serge      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Tarpaulin  => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Damask     => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Brocade    => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Coal      => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Opal       => soft(1.0, [0.80, 0.76, 0.70], 0.5),
        Finish::Faience    => soft(1.0, [0.80, 0.76, 0.70], 0.5),
        Finish::Celadon    => soft(1.0, [0.80, 0.76, 0.70], 0.5),
        Finish::Hemp       => soft(1.0, [0.70, 0.64, 0.56], 0.95),
        Finish::Bore       => soft(1.0, [0.80, 0.76, 0.70], 0.9),
        Finish::Glass | Finish::Shard | Finish::Dark | Finish::Daylight => None,
        Finish::Lamplit | Finish::Curtained | Finish::Blind | Finish::DeckLamp => None,
        Finish::Glow | Finish::Fire | Finish::Mirror | Finish::Clear | Finish::Milk => None,
        Finish::PaleGlass | Finish::AmberGlass | Finish::SeaGlass => None,
        Finish::Letters | Finish::RedLetters | Finish::Ice | Finish::Silver => None,
        Finish::Painting | Finish::Tapestry | Finish::RoseSilk | Finish::Varnish => None,
    }
}

/// Worn only where the picture is there (`wear`) and the finish wears.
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

/// Read once a process, baked into the asset cache the first time; who else asks meanwhile waits.
pub fn model_kit() -> Result<Arc<ModelKit>, String> {
    static KIT: Mutex<Option<Arc<ModelKit>>> = Mutex::new(None);
    let mut held = KIT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(kit) = &*held {
        return Ok(Arc::clone(kit));
    }
    let t = shoal_os::time::Instant::now();
    let kit = ModelKit::load(&models_dir()).map_err(|e| format!("her fittings' models: {e:?}"))?;
    let wear = if kit.has_wear() { "with" } else { "without" };
    log::info!(
        "the model kit read in {:?}, {wear} its wear picture ({WEAR_PICTURE})",
        t.elapsed()
    );
    Ok(Arc::clone(held.insert(Arc::new(kit))))
}

/// Unity's `MeshShare` for the pieces: one mesh each, however many times it is set down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PieceKey {
    pub part: u32,
    pub piece: u32,
    pub mirrored: bool,
}

/// A piece at a size its model lacks: `scale` as bits, the first negative where mirrored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeKey {
    pub part: u32,
    pub piece: u32,
    pub scale: [u32; 3],
}

impl ShapeKey {
    pub fn place(&self) -> Mat4 {
        Mat4::from_scale(Vec3::from(self.scale.map(f32::from_bits)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MeshKey {
    Piece(PieceKey),
    Shape(ShapeKey),
}

pub struct KitGpu {
    materials: Vec<[MaterialHandle; 2]>,
    textures: BTreeMap<u64, TextureHandle>,
    wear: Option<TextureHandle>,
    meshes: HashMap<PieceKey, MeshHandle>,
    shapes: HashMap<ShapeKey, MeshHandle>,
    pub chunks: drawing::mesh_share::MeshShare<Vec<(Finish, MeshHandle)>>,
    /// Made off the window's thread (ADR 0085); a mesh with none has them made as uploaded.
    pub made: Levels,
}

/// Made before upload; chunks by what they hold (`Chunk::share_key`).
#[derive(Debug, Default, PartialEq)]
pub struct Levels {
    pub pieces: HashMap<PieceKey, MeshLevels>,
    pub shapes: HashMap<ShapeKey, MeshLevels>,
    pub chunks: HashMap<drawing::mesh_share::Key, MeshLevels>,
}

impl Levels {
    pub fn len(&self) -> usize {
        self.pieces.len() + self.shapes.len() + self.chunks.len()
    }
}

impl KitGpu {
    /// On the render thread.
    pub fn new(r: &mut Renderer, kit: &ModelKit) -> KitGpu {
        let mut keys: Vec<u64> = kit.textures.keys().copied().collect();
        keys.sort_unstable();
        let textures: BTreeMap<u64, TextureHandle> = keys
            .into_iter()
            .map(|k| (k, gpu::upload_texture(&kit.textures[&k], r)))
            .collect();
        let wear = kit.wear.as_ref().map(|t| gpu::upload_texture(t, r));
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

    pub fn material(&self, finish: Finish, casts: bool) -> MaterialHandle {
        self.materials[finish as usize][casts as usize]
    }

    pub fn lit_with_her_ports(&self) -> Vec<(MaterialHandle, Vec3)> {
        crate::photometry::with_her_ports()
            .into_iter()
            .flat_map(|(finish, glow)| {
                [false, true].map(|casts| (self.material(finish, casts), glow))
            })
            .collect()
    }

    /// A lamp's opal lit (nits, linear RGB), casting no shadow; made anew each call.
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

    pub fn meshes(&self) -> usize {
        self.meshes.len() + self.shapes.len()
    }

    /// What draws a part apart from her fittings (a bonus aboard).
    pub fn finishes(&self, kit: Arc<ModelKit>) -> Finishes {
        Finishes {
            iron: textured(&kit, &self.textures, self.wear, Finish::Iron, true),
            kit,
            materials: self.materials.clone(),
        }
    }
}

/// Freed with her dressing: held no longer than she is worn.
#[derive(Clone)]
pub struct Finishes {
    pub kit: Arc<ModelKit>,
    materials: Vec<[MaterialHandle; 2]>,
    /// Its paint, to be blackened.
    pub iron: MaterialDesc,
}

impl Finishes {
    pub fn material(&self, finish: Finish, casts: bool) -> MaterialHandle {
        self.materials[finish as usize][casts as usize]
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Read once: a kit is some 150 MB, and the tests run side by side.
    pub(crate) fn kit() -> &'static ModelKit {
        static KIT: std::sync::OnceLock<ModelKit> = std::sync::OnceLock::new();
        KIT.get_or_init(|| ModelKit::read(&models_dir()).expect("the models"))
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
        assert_eq!(kinds, 12, "the twelve kinds of data/bonuses");
    }

    #[test]
    fn what_is_laid_on_a_loose_prop_stands_on_its_top() {
        let kit = kit();
        let part = |name: &str| kit.at(kit.part(name).unwrap_or_else(|| panic!("no {name}")));
        for look in drawing::loose_view::LOOKS {
            let under = part(look.part);
            let Some(laid) = look.laid else { continue };
            let on = part(laid);
            let off = on.min.y - under.max.y;
            assert!(off.abs() < 0.02, "{laid}: {off} off its top");
            for (on, under) in [(on.max.x, under.max.x), (on.max.z, under.max.z)] {
                assert!(on < under + 0.02, "{laid}: over its edge");
            }
        }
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
        for finish in [Finish::Iron, Finish::Brass, Finish::Wood, Finish::White] {
            assert!(kit.finish_look(finish).is_some(), "{finish:?}");
        }
        assert!(!kit.has("no_such_part"));
    }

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
        assert!(vertices
            .iter()
            .zip(&piece.vertices)
            .all(|(m, v)| m.uv1 == v.uv1));
        assert_eq!(vertices[2].uv1, [2000, 65535]);
        assert_eq!(piece.baked[2], Vec2::new(2000.0 / 65535.0, 1.0));
        let mirror = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let p: Vec<Vec3> = indices
            .iter()
            .map(|&i| mirror.transform_point3(Vec3::from(vertices[i as usize].pos)))
            .collect();
        let face = (p[1] - p[0]).cross(p[2] - p[0]);
        let normal = mirror.inverse().transpose().transform_vector3(Vec3::Z);
        assert!(face.dot(normal) > 0.0, "front stays front");
    }

    #[test]
    fn every_finish_wears_or_is_left_as_it_is() {
        use Finish::*;
        let none = [
            Glass, Shard, Dark, Daylight, Lamplit, Curtained, Blind, DeckLamp, Glow, Fire, Mirror,
            Milk, Letters, RedLetters, Ice, Painting, Silver, Clear, PaleGlass, AmberGlass,
            SeaGlass, Tapestry, RoseSilk, Varnish,
        ];
        let soft = [
            Canvas, Linen, Baize, Upholstery, Leather, Serge, Tarpaulin, Damask, Coal, Opal,
            Faience, Celadon, Hemp, Bore, Lino, Brocade,
        ];
        let edged = [
            Iron, White, Signal, Lane, Brass, Bright, Plate, Wood, Oak, Tread, Bronze,
        ];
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
            let map = TextureHandle::placeholder(7);
            let wear = w.on(map);
            assert_eq!((wear.map, wear.wears), (map, w.wears));
            assert_eq!(wear.edge, Vec3::from(w.edge));
            assert_eq!(wear.grime, Vec3::from(w.grime));
        }
        let wears = |f| finish_wear(f).expect("wears").wears;
        assert!(wears(Iron) > wears(White) && wears(White) > wears(Wood));
        assert_eq!(finish_wear(Brass).expect("brass").edge_metallic, 1.0);
    }

    #[test]
    fn a_finish_is_worn_only_where_the_picture_is_there() {
        let kit = kit();
        assert!(!kit.has_wear(), "read without pictures");
        let textures = BTreeMap::new();
        let map = TextureHandle::placeholder(5);
        for finish in Finish::ALL {
            for casts in [false, true] {
                let bare = textured(kit, &textures, None, finish, casts);
                assert_eq!(bare.wear, None, "{finish:?}");
                let plain = finish_desc(kit, finish, casts);
                assert_eq!(format!("{bare:?}"), format!("{plain:?}"), "{finish:?}");
                let worn = textured(kit, &textures, Some(map), finish, casts);
                assert_eq!(worn.wear, finish_wear(finish).map(|w| w.on(map)));
                assert_eq!(worn.casts_shadow, plain.casts_shadow);
            }
        }
    }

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
        // Its top-left corner none of each; one texel shut, on an edge and in a hollow.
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
            let desc = finish_desc(kit, finish, true);
            assert!(desc.base_color.is_finite(), "{finish:?}");
            assert!((0.0..=1.0).contains(&desc.roughness), "{finish:?}");
            assert!((0.0..=1.0).contains(&desc.metallic), "{finish:?}");
            let glass = matches!(finish, Finish::Glass | Finish::Shard | Finish::Clear);
            assert_eq!(desc.casts_shadow, !glass, "{finish:?}");
            assert_eq!(desc.surface.see_through(), finish == Finish::Clear);
            assert!(!finish_desc(kit, finish, false).casts_shadow);
        }
        assert!(finish_desc(kit, Finish::Lamplit, false).emissive.x > 1.0);
        assert_eq!(
            finish_desc(kit, Finish::Daylight, false).surface,
            Surface::Window(PANE)
        );
        assert_eq!(
            finish_desc(kit, Finish::Daylight, false).emissive,
            Vec3::ZERO
        );
        for dark in [Finish::Dark, Finish::Lamplit, Finish::Curtained] {
            assert_eq!(
                finish_desc(kit, dark, false).surface,
                Surface::Window(DARK_PANE)
            );
        }
        assert!(!finish_desc(kit, Finish::Daylight, false)
            .surface
            .see_through());
        assert!(finish_desc(kit, Finish::Glass, false).base_color.x < 0.1);
        // Dark till her ports are lit.
        for (finish, _) in crate::photometry::with_her_ports() {
            assert_eq!(finish_desc(kit, finish, false).emissive, Vec3::ZERO);
        }
        // Read without textures; a tarpaulin borrows canvas's factors.
        assert!(Finish::ALL
            .iter()
            .all(|&f| textures_of(kit, f) == [None; 3]));
        let tarpaulin = finish_desc(kit, Finish::Tarpaulin, false);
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
