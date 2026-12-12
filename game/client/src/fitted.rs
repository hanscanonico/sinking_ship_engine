//! Her fittings (C2's `Fittings`) as draw items in her ship space. What can share a mesh is an
//! instanced item of it: as modelled, stretched uncut, a wire (ADR 0025), a hinged leaf (apart, to
//! swing). The rest is baked per stretch of her and way of drawing, kept by what it holds.

use crate::kit::{KitGpu, MeshKey, ModelKit, Part, PieceKey, ShapeKey};
use drawing::fittings::{self, Coats, Corner, Fittings, Placement, Quad, Stretch};
use drawing::hinge_swing::Hinge;
use drawing::hull_shape::HullShape;
use drawing::mesh_share::{Hasher, Key};
use drawing::paint::Finish;
use drawing::ship_drawing;
use drawing::ship_fittings::{self, Family};
use glam::{Mat4, Vec3};
use shoal_jobs::JobPool;
use shoal_render::{
    DrawItem, LodMaking, MeshHandle, MeshLevels, Renderer, Vertex, LAYER_INSIDE, LAYER_NO_SEA,
    LAYER_OPEN_AIR,
};
use sim::brawl_rules::BrawlRules;
use sim::ship_layout::ShipLayout;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How long and how high a stretch of her baked fittings is, in metres: her body's.
pub const STRETCH_ALONG: f32 = 16.0;
pub const STRETCH_UP: f32 = 6.0;

/// How far off its own size a placement's even scale may be and still share its piece's mesh.
pub const SCALE_KEPT: f32 = 1e-3;

/// How many triangles a shape must spare the card, drawn shared rather than baked once for each
/// placement of it, to be worth a mesh and a draw call of its own: a boiler's front shared by
/// her 24 boilers of a size is, a frame bar of a length found twice is not.
pub const SHARE_SAVING: usize = 1000;

/// How far from square a placement's axes may be and its shape still be shared.
const SQUARE: f32 = 1e-4;

/// A brought-in point onto her shell (`ship_drawing::fitted`), shared by the gathering.
pub type Fit<'a> = &'a (dyn Fn(Vec3) -> Vec3 + Sync);

/// The layers an item inside her or in the open air is drawn on (ADR 0004).
pub fn layers(inside: bool) -> u32 {
    if inside {
        LAYER_INSIDE | LAYER_NO_SEA
    } else {
        LAYER_OPEN_AIR
    }
}

/// A piece drawn with a shared mesh where it was placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub mesh: MeshKey,
    pub finish: Finish,
    pub casts: bool,
    pub inside: bool,
    pub place: Mat4,
    /// Drawn as a wire (`fittings::WIRES`).
    pub wire: bool,
    /// The hinge it swings on, drawn turned about it (`Placement::hinge`).
    pub hinge: Option<Hinge>,
}

/// A stretch of her baked fittings and the way it is drawn (Unity's gathering key).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkKey {
    pub inside: bool,
    pub glass: bool,
    pub casts: bool,
    pub along: i32,
    pub up: i32,
}

impl ChunkKey {
    fn of(at: Vec3, inside: bool, glass: bool, casts: bool) -> ChunkKey {
        ChunkKey {
            inside,
            glass,
            casts,
            along: (at.x / STRETCH_ALONG).floor() as i32,
            up: (at.y / STRETCH_UP).floor() as i32,
        }
    }
}

/// Corners in her ship space, and their triangles by finish.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    pub vertices: Vec<Vertex>,
    pub finishes: BTreeMap<Finish, Vec<u32>>,
}

fn bytes(v: &[Vertex]) -> &[u8] {
    bytemuck::cast_slice(v)
}

/// Alike to the bit: what gathering the same fittings twice must give.
impl PartialEq for Chunk {
    fn eq(&self, other: &Chunk) -> bool {
        self.finishes == other.finishes && bytes(&self.vertices) == bytes(&other.vertices)
    }
}

impl Chunk {
    /// Corners appended, and triangles over them numbered from the first.
    fn append(&mut self, finish: Finish, corners: impl Iterator<Item = Vertex>, triangles: &[u32]) {
        let first = self.vertices.len() as u32;
        self.vertices.extend(corners);
        if !triangles.is_empty() {
            self.finishes
                .entry(finish)
                .or_default()
                .extend(triangles.iter().map(|t| t + first));
        }
    }

    pub fn triangles(&self) -> usize {
        self.finishes.values().map(|t| t.len() / 3).sum()
    }

    /// What it holds, told apart (Unity's `Gathered.Key`): every number of its corners in
    /// order, then each finish's triangles.
    pub fn share_key(&self) -> Key {
        let mut hash = Hasher::default();
        for v in &self.vertices {
            hash.add_floats(&v.pos);
            hash.add_floats(&v.normal);
            hash.add_floats(&v.tangent);
            hash.add_floats(&v.uv);
        }
        let mut indices = 0;
        for (finish, triangles) in &self.finishes {
            hash.add_u32(*finish as u32);
            hash.add_u32(triangles.len() as u32);
            for &t in triangles {
                hash.add_u32(t);
            }
            indices += triangles.len();
        }
        hash.done(self.vertices.len(), indices)
    }
}

/// A shape's piece laid out at its size: its corners and triangles in the part's own space.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl PartialEq for Shape {
    fn eq(&self, other: &Shape) -> bool {
        self.indices == other.indices && bytes(&self.vertices) == bytes(&other.vertices)
    }
}

/// Her fittings gathered on the CPU, ready to upload (`upload`): made on any thread.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gathered {
    pub instances: Vec<Instance>,
    /// The shapes the instances draw, each laid out once.
    pub shapes: BTreeMap<ShapeKey, Shape>,
    pub chunks: BTreeMap<ChunkKey, Chunk>,
    /// What is set down apart, by name, gathered on its own.
    pub aparts: BTreeMap<String, Gathered>,
    /// Parts placed that no model has, and how many times (none when placed with this kit,
    /// which places only what it has).
    pub missing: BTreeMap<String, usize>,
    /// How many placements were drawn as modelled, at a shape's size, baked, and as wires; and
    /// quads.
    pub plain: usize,
    pub shaped: usize,
    pub baked: usize,
    pub wires: usize,
    pub quads: usize,
    /// Her panes that show the day from inside her (WindowDaylight's), when gathered from a
    /// whole ship.
    pub panes: Vec<drawing::fittings::Pane>,
    /// Her chandeliers' places, when gathered from a whole ship: they hang from her deckheads
    /// to swing (`lamp_hang`), not drawn still.
    pub chandeliers: Vec<Mat4>,
}

/// What one gathering holds, counted: here and apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub placements: usize,
    pub instances: usize,
    /// Triangles drawn by the instances, and held once on the card by their shapes.
    pub instanced_triangles: usize,
    pub shape_triangles: usize,
    /// Baked meshes' items (a stretch's finish each), and their triangles.
    pub chunk_items: usize,
    pub baked_triangles: usize,
}

impl Gathered {
    pub fn counts(&self, kit: &ModelKit) -> Counts {
        let mut c = Counts {
            placements: self.plain + self.shaped + self.baked + self.wires,
            instances: self.instances.len(),
            instanced_triangles: self
                .instances
                .iter()
                .map(|i| match i.mesh {
                    MeshKey::Piece(p) => {
                        kit.at(p.part as usize).pieces[p.piece as usize].triangles()
                    }
                    MeshKey::Shape(s) => self.shapes[&s].indices.len() / 3,
                })
                .sum(),
            shape_triangles: self.shapes.values().map(|s| s.indices.len() / 3).sum(),
            chunk_items: self.chunks.values().map(|c| c.finishes.len()).sum(),
            baked_triangles: self.chunks.values().map(Chunk::triangles).sum(),
        };
        for apart in self.aparts.values() {
            let a = apart.counts(kit);
            c.placements += a.placements;
            c.instances += a.instances;
            c.instanced_triangles += a.instanced_triangles;
            c.shape_triangles += a.shape_triangles;
            c.chunk_items += a.chunk_items;
            c.baked_triangles += a.baked_triangles;
        }
        c
    }
}

fn vertex(corner: &Corner) -> Vertex {
    Vertex {
        pos: corner.point.into(),
        normal: corner.normal.into(),
        tangent: corner.tangent.into(),
        uv: corner.place.into(),
        uv1: Vertex::uv1_from(corner.baked.into()),
    }
}

/// How a placement is drawn.
#[derive(Clone, Copy, Debug)]
enum Form {
    /// As modelled: its pieces' own meshes.
    Plain,
    /// At a size its model does not have, uncut and unfitted where it matters: a shape of that
    /// size (its scale's bits, the first negative where mirrored), turned and moved rigidly.
    Shaped([u32; 3], Mat4),
    /// Its corners placed one by one into her stretches.
    Baked,
    /// A wire's: its pieces' own meshes, stretched by its place as it is.
    Wire,
}

/// Whether a placement's cut takes anything off it: whether any corner of it stands under its
/// cut's floor or over its top.
fn cut_bites(part: &Part, p: &Placement) -> bool {
    if p.cut_under.is_nan() && p.cut_over.is_nan() {
        return false;
    }
    part.pieces.iter().flat_map(|q| &q.points).any(|&point| {
        let y = p.place.transform_point3(point).y;
        y < p.cut_under || y > p.cut_over
    })
}

/// Whether bringing a placement in onto her shell moves any corner of it.
fn fit_bites(part: &Part, p: &Placement, fit: Option<Fit>) -> bool {
    let Some(fit) = fit.filter(|_| p.fit_to_shell) else {
        return false;
    };
    part.pieces.iter().flat_map(|q| &q.points).any(|&point| {
        let at = p.place.transform_point3(point);
        fit(at) != at
    })
}

fn form(part: &Part, p: &Placement, fit: Option<Fit>) -> Form {
    if cut_bites(part, p) || fit_bites(part, p, fit) {
        return Form::Baked;
    }
    if p.wire {
        return Form::Wire;
    }
    let scale = p.scale();
    let (largest, smallest) = (scale.max_element(), scale.min_element());
    if largest <= smallest * 1.001 {
        return if (largest - 1.0).abs() <= SCALE_KEPT {
            Form::Plain
        } else {
            Form::Baked
        };
    }
    let x = p.place.x_axis.truncate() / scale.x;
    let y = p.place.y_axis.truncate() / scale.y;
    let z = p.place.z_axis.truncate() / scale.z;
    if x.dot(y).abs() > SQUARE || y.dot(z).abs() > SQUARE || x.dot(z).abs() > SQUARE {
        return Form::Baked;
    }
    // Mirrored, the mirror goes into the shape's first axis and the rigid place turns only.
    let sign = if p.mirrored() { -1.0 } else { 1.0 };
    let rigid = Mat4::from_cols(
        (x * sign).extend(0.0),
        y.extend(0.0),
        z.extend(0.0),
        p.place.w_axis,
    );
    Form::Shaped(
        [
            (scale.x * sign).to_bits(),
            scale.y.to_bits(),
            scale.z.to_bits(),
        ],
        rigid,
    )
}

/// What fittings set down gathered: each placement's pieces in its finishes, shared or baked, her
/// quads baked, the apart ones apart. `fit` brings a corner in onto her shell for the placements
/// that ask (`Placement::fit_to_shell`); none, and they are drawn where set down.
pub fn gather(kit: &ModelKit, fittings: &Fittings, fit: Option<Fit>) -> Gathered {
    let mut out = Gathered::default();

    // How each is drawn, and how much sharing each shape spares: its uses and its triangles.
    let forms: Vec<Option<(usize, Form)>> = fittings
        .placements
        .iter()
        .map(|p| {
            let part = kit.part(&p.part)?;
            Some((part, form(kit.at(part), p, fit)))
        })
        .collect();
    let mut uses: BTreeMap<(usize, [u32; 3]), usize> = BTreeMap::new();
    for &(part, form) in forms.iter().flatten() {
        if let Form::Shaped(scale, _) = form {
            *uses.entry((part, scale)).or_insert(0) += 1;
        }
    }
    let shared = |part: usize, scale: [u32; 3]| {
        let triangles: usize = kit.at(part).pieces.iter().map(|q| q.triangles()).sum();
        (uses[&(part, scale)] - 1) * triangles >= SHARE_SAVING
    };

    let mut corners: Vec<Corner> = Vec::new();
    let mut triangles: Vec<u32> = Vec::new();
    for (p, form) in fittings.placements.iter().zip(&forms) {
        let Some((part, form)) = *form else {
            *out.missing.entry(p.part.to_string()).or_insert(0) += 1;
            continue;
        };
        let form = match form {
            Form::Shaped(scale, _) if !shared(part, scale) => Form::Baked,
            other => other,
        };
        // What swings on a hinge moves: never baked, its piece's mesh drawn at its full place.
        let form = match form {
            Form::Baked if p.hinge.is_some() => Form::Plain,
            other => other,
        };
        match form {
            Form::Plain => out.plain += 1,
            Form::Shaped(..) => out.shaped += 1,
            Form::Baked => out.baked += 1,
            Form::Wire => out.wires += 1,
        }
        let mirrored = p.mirrored();
        let largest = p.scale().max_element();
        let fitted = if p.fit_to_shell { fit } else { None };
        let turned = p.place.inverse().transpose();
        let hand = if mirrored { -1.0 } else { 1.0 };
        for (index, piece) in kit.at(part).pieces.iter().enumerate() {
            let Some(finish) = p.coats.finish_of(piece.finish) else {
                continue;
            };
            let glass = Coats::is_glass(finish);
            let casts = p.casts && !glass;
            let (part, index) = (part as u32, index as u32);
            let instance = |mesh: MeshKey, place: Mat4| Instance {
                mesh,
                finish,
                casts,
                inside: p.inside,
                place,
                wire: matches!(form, Form::Wire),
                hinge: p.hinge,
            };
            match form {
                Form::Plain | Form::Wire => {
                    let piece = PieceKey {
                        part,
                        piece: index,
                        mirrored,
                    };
                    out.instances.push(instance(MeshKey::Piece(piece), p.place));
                    continue;
                }
                Form::Shaped(scale, rigid) => {
                    let key = ShapeKey {
                        part,
                        piece: index,
                        scale,
                    };
                    out.shapes.entry(key).or_insert_with(|| {
                        corners.clear();
                        triangles.clear();
                        fittings::stretched(
                            &piece.points,
                            &piece.normals,
                            &piece.baked,
                            &piece.indices,
                            Stretch::at(key.place()),
                            &mut corners,
                            &mut triangles,
                        );
                        Shape {
                            vertices: corners.iter().map(vertex).collect(),
                            indices: triangles.clone(),
                        }
                    });
                    out.instances.push(instance(MeshKey::Shape(key), rigid));
                    continue;
                }
                Form::Baked => {}
            }
            let chunk = out
                .chunks
                .entry(ChunkKey::of(p.at(), p.inside, glass, casts))
                .or_default();
            if p.stretched() {
                corners.clear();
                triangles.clear();
                fittings::stretched(
                    &piece.points,
                    &piece.normals,
                    &piece.baked,
                    &piece.indices,
                    Stretch {
                        place: p.place,
                        under: p.cut_under,
                        over: p.cut_over,
                        fit: fitted.map(|f| f as &dyn Fn(Vec3) -> Vec3),
                    },
                    &mut corners,
                    &mut triangles,
                );
                chunk.append(finish, corners.iter().map(vertex), &triangles);
                continue;
            }
            // Its own corners placed, its paint laid on as modelled at its size (Unity's Add).
            let placed = piece.vertices.iter().map(|v| {
                let point = p.place.transform_point3(Vec3::from(v.pos));
                let along = p
                    .place
                    .transform_vector3(Vec3::from_slice(&v.tangent[..3]))
                    .normalize_or(Vec3::X);
                Vertex {
                    pos: fitted.map_or(point, |f| f(point)).into(),
                    normal: turned
                        .transform_vector3(Vec3::from(v.normal))
                        .normalize_or(Vec3::Y)
                        .into(),
                    tangent: along.extend(v.tangent[3] * hand).into(),
                    uv: [v.uv[0] * largest, v.uv[1] * largest],
                    uv1: v.uv1,
                }
            });
            triangles.clear();
            for t in piece.indices.as_chunks::<3>().0 {
                if mirrored {
                    triangles.extend_from_slice(&[t[0], t[2], t[1]]);
                } else {
                    triangles.extend_from_slice(t);
                }
            }
            chunk.append(finish, placed, &triangles);
        }
    }
    for quad in &fittings.quads {
        gather_quad(&mut out, quad);
    }
    for (name, apart) in fittings.aparts() {
        out.aparts.insert(name.clone(), gather(kit, apart, fit));
    }
    out
}

/// A flat quad of a finish's own picture, wound to face its normal (Unity's `AddQuad`).
fn gather_quad(out: &mut Gathered, quad: &Quad) {
    out.quads += 1;
    let [a, b, c, _] = quad.corners;
    let along = (b - a).normalize_or(Vec3::X).extend(1.0);
    let corners = quad
        .corners
        .iter()
        .zip(&quad.places)
        .map(|(point, place)| Vertex {
            pos: (*point).into(),
            normal: quad.normal.into(),
            tangent: along.into(),
            uv: (*place).into(),
            uv1: [0, 0],
        });
    let turned = (b - a).cross(c - a).dot(quad.normal) < 0.0;
    let triangles: [u32; 6] = if turned {
        [0, 2, 1, 0, 3, 2]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    out.chunks
        .entry(ChunkKey::of(a, quad.inside, false, false))
        .or_default()
        .append(quad.finish, corners, &triangles);
}

/// Her fittings drawn: items in her ship space (the frame multiplies each by her pose), what
/// is set down apart by name, hidden until its owner shows it, and what swings on a hinge, each
/// item with its hinge (drawn by `swinging`).
#[derive(Clone, Debug, Default)]
pub struct Fitted {
    pub items: Vec<DrawItem>,
    pub aparts: BTreeMap<String, Vec<DrawItem>>,
    pub hinged: Vec<(Hinge, DrawItem)>,
}

/// What was gathered put on the GPU: each instance an item of its piece's or shape's shared
/// mesh, each stretch's baked mesh uploaded once (or shared with an alike one already made)
/// with an item to each finish. On the render thread.
pub fn upload(r: &mut Renderer, gpu: &mut KitGpu, kit: &ModelKit, gathered: &Gathered) -> Fitted {
    let mut items = Vec::with_capacity(gathered.instances.len() + gathered.chunks.len() * 4);
    let mut hinged = Vec::new();
    upload_into(r, gpu, kit, gathered, &mut items, Some(&mut hinged));
    let aparts = gathered
        .aparts
        .iter()
        .map(|(name, apart)| {
            let mut items = Vec::new();
            upload_with_aparts(r, gpu, kit, apart, &mut items);
            (name.clone(), items)
        })
        .collect();
    Fitted {
        items,
        aparts,
        hinged,
    }
}

/// What an apart gathered, and what it set down apart in turn: Unity hung those under it, shown
/// with it.
fn upload_with_aparts(
    r: &mut Renderer,
    gpu: &mut KitGpu,
    kit: &ModelKit,
    gathered: &Gathered,
    items: &mut Vec<DrawItem>,
) {
    upload_into(r, gpu, kit, gathered, items, None);
    for deeper in gathered.aparts.values() {
        upload_with_aparts(r, gpu, kit, deeper, items);
    }
}

fn upload_into(
    r: &mut Renderer,
    gpu: &mut KitGpu,
    kit: &ModelKit,
    gathered: &Gathered,
    items: &mut Vec<DrawItem>,
    mut hinged: Option<&mut Vec<(Hinge, DrawItem)>>,
) {
    for i in &gathered.instances {
        let mesh = match i.mesh {
            MeshKey::Piece(piece) => gpu.mesh(r, kit, piece),
            MeshKey::Shape(key) => {
                let shape = &gathered.shapes[&key];
                gpu.shape(r, key, &shape.vertices, &shape.indices)
            }
        };
        let item = DrawItem::new(mesh, gpu.material(i.finish, i.casts), i.place)
            .with_layers(layers(i.inside))
            .with_wire(i.wire);
        match (i.hinge, hinged.as_deref_mut()) {
            (Some(hinge), Some(hinged)) => hinged.push((hinge, item)),
            _ => items.push(item),
        }
    }
    for (key, chunk) in &gathered.chunks {
        if chunk.finishes.is_empty() {
            continue;
        }
        let share = chunk.share_key();
        let meshes: Vec<(Finish, MeshHandle)> = match gpu.chunks.get(&share) {
            Some(made) => made,
            None => {
                let parts: Vec<&[u32]> = chunk.finishes.values().map(Vec::as_slice).collect();
                let handles = match gpu.made.chunks.get(&share) {
                    Some(levels) => r.add_mesh_parts_made(&chunk.vertices, &parts, levels),
                    None => r.add_mesh_parts(&chunk.vertices, &parts),
                };
                let made: Vec<(Finish, MeshHandle)> =
                    chunk.finishes.keys().copied().zip(handles).collect();
                gpu.chunks.add(share, made.clone());
                made
            }
        };
        for (finish, mesh) in meshes {
            items.push(
                DrawItem::new(mesh, gpu.material(finish, key.casts), Mat4::IDENTITY)
                    .with_layers(layers(key.inside)),
            );
        }
    }
}

/// The levels of detail of everything a gathering uploads (its own and what it sets down
/// apart), as a renderer making `making` makes them: side by side on `pool`, off the window's
/// thread, where an upload makes them one after another (ADR 0085).
pub fn levels(
    gathered: &Gathered,
    kit: &ModelKit,
    making: LodMaking,
    pool: &JobPool,
) -> crate::kit::Levels {
    enum Mesh<'a> {
        Piece(PieceKey),
        Shape(ShapeKey, &'a Shape),
        Chunk(&'a Chunk),
    }
    enum Made {
        Piece(PieceKey, MeshLevels),
        Shape(ShapeKey, MeshLevels),
        Chunk(Key, MeshLevels),
    }
    fn list<'a>(
        gathered: &'a Gathered,
        pieces: &mut BTreeSet<PieceKey>,
        meshes: &mut Vec<Mesh<'a>>,
    ) {
        for instance in &gathered.instances {
            if let MeshKey::Piece(piece) = instance.mesh {
                pieces.insert(piece);
            }
        }
        meshes.extend(
            gathered
                .shapes
                .iter()
                .map(|(key, shape)| Mesh::Shape(*key, shape)),
        );
        let chunks = gathered.chunks.values().filter(|c| !c.finishes.is_empty());
        meshes.extend(chunks.map(Mesh::Chunk));
        for apart in gathered.aparts.values() {
            list(apart, pieces, meshes);
        }
    }
    let (mut pieces, mut meshes) = (BTreeSet::new(), Vec::new());
    list(gathered, &mut pieces, &mut meshes);
    meshes.extend(pieces.into_iter().map(Mesh::Piece));
    let made = pool.par_map(&meshes, 1, |mesh| match mesh {
        Mesh::Piece(key) => {
            let (vertices, indices) = kit.piece_mesh(*key);
            Made::Piece(*key, MeshLevels::of_one(&vertices, &indices, making))
        }
        Mesh::Shape(key, shape) => {
            let levels = MeshLevels::of_one(&shape.vertices, &shape.indices, making);
            Made::Shape(*key, levels)
        }
        Mesh::Chunk(chunk) => {
            let parts: Vec<&[u32]> = chunk.finishes.values().map(Vec::as_slice).collect();
            let levels = MeshLevels::of(&chunk.vertices, &parts, making);
            Made::Chunk(chunk.share_key(), levels)
        }
    });
    let mut levels = crate::kit::Levels::default();
    for made in made {
        match made {
            Made::Piece(key, made) => drop(levels.pieces.insert(key, made)),
            Made::Shape(key, made) => drop(levels.shapes.insert(key, made)),
            Made::Chunk(key, made) => drop(levels.chunks.insert(key, made)),
        }
    }
    levels
}

/// A `spread` for `ship_fittings::dress_beside` on a job pool: each family dressed into its
/// own fittings on a worker of its own (Unity's `ShipFittings.OnAWorker`).
pub fn spread_on<'a>(pool: &JobPool) -> impl Fn(&mut [Fittings<'a>], &[Family]) + '_ {
    move |into, families| {
        pool.scope(|s| {
            for (fittings, family) in into.iter_mut().zip(families) {
                let dress = family.dress;
                s.spawn(move |_| dress(fittings));
            }
        });
    }
}

/// Her shell as drawn, for the fittings brought in onto it; none for a ship with no structure.
pub fn shell_of(layout: &ShipLayout) -> Option<HullShape> {
    layout.structure.as_ref().map(|_| HullShape::of(layout))
}

/// Her whole set of fittings dressed with the kit, her boats hung from their davits, and
/// gathered: the CPU's half of dressing her (then [`upload`] on the render thread), for any thread.
pub fn gather_ship<'a>(
    layout: &'a Arc<ShipLayout>,
    kit: &'a ModelKit,
    rules: Option<&'a BrawlRules>,
    spread: impl Fn(&mut [Fittings<'a>], &[Family]),
) -> Gathered {
    let mut fittings = Fittings::new(kit, layout, ship_drawing::indoors(layout));
    if let Some(rules) = rules {
        // Her rigging is dressed by the rules' reach (RigFittings): none without them.
        fittings = fittings.with_rules(rules);
    }
    ship_fittings::dress_beside(&mut fittings, spread);
    fittings.family = "HungBoats";
    drawing::hung_boats::dress(&mut fittings);
    // Her chandeliers swing with her lamps (`lamp_hang`): taken out of what is drawn still.
    let mut chandeliers = Vec::new();
    fittings.placements.retain(|p| {
        let hangs = p.part == drawing::public_fittings::CHANDELIER;
        if hangs {
            chandeliers.push(p.place);
        }
        !hangs
    });
    let shell = shell_of(layout);
    let fit = shell
        .as_ref()
        .map(|shell| move |point: Vec3| ship_drawing::fitted(shell, point));
    let mut gathered = gather(kit, &fittings, fit.as_ref().map(|f| f as Fit));
    gathered.panes = fittings.daylit.clone();
    gathered.chandeliers = chandeliers;
    gathered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{models_dir, ModelKit};
    use drawing::fittings::{stand_scaled, EveryPart};
    use std::time::Instant;

    fn kit() -> ModelKit {
        ModelKit::read(&models_dir()).expect("the models")
    }

    fn ship(name: &str) -> Arc<ShipLayout> {
        Arc::clone(&bots::config(name, 1, 4).ship)
    }

    /// Every part her families place when every part is there to place, that the kit has not:
    /// how many times each, here and apart.
    fn missing(kit: &ModelKit, layout: &Arc<ShipLayout>) -> (usize, BTreeMap<String, usize>) {
        fn count(kit: &ModelKit, f: &Fittings, n: &mut usize, out: &mut BTreeMap<String, usize>) {
            for p in &f.placements {
                *n += 1;
                if !drawing::fittings::Kit::has(kit, &p.part) {
                    *out.entry(p.part.to_string()).or_insert(0) += 1;
                }
            }
            for apart in f.aparts().values() {
                count(kit, apart, n, out);
            }
        }
        let every = EveryPart;
        let mut fittings = Fittings::new(&every, layout, ship_drawing::indoors(layout));
        ship_fittings::dress(&mut fittings);
        let mut placed = 0;
        let mut out = BTreeMap::new();
        count(kit, &fittings, &mut placed, &mut out);
        (placed, out)
    }

    #[test]
    fn every_part_placed_is_in_the_kit_or_listed_missing() {
        let kit = kit();
        let mut all: BTreeMap<String, usize> = BTreeMap::new();
        for name in ["steamer", "titanic"] {
            let layout = ship(name);
            let (placed, missing) = missing(&kit, &layout);
            let lost: usize = missing.values().sum();
            println!("{name}: {placed} placed, {lost} of parts no model has: {missing:?}");
            for (part, n) in missing {
                *all.entry(part).or_insert(0) += n;
            }
            assert!(placed > 100, "{name} dressed");
        }
        // The parts her families place that assets/models does not have yet, with how many
        // times the steamer and the Titanic place them between them: each drawn as nothing.
        let expected: BTreeMap<String, usize> = MISSING
            .iter()
            .map(|&(part, n)| (part.to_owned(), n))
            .collect();
        assert_eq!(all, expected, "the parts missing from the kit");
    }

    /// See `every_part_placed_is_in_the_kit_or_listed_missing`.
    const MISSING: &[(&str, usize)] = &[];

    /// A placement as modelled shares its piece's mesh, mirrored a mirrored one; stretched, a
    /// shape's where the shape is used enough; scaled evenly, cut or seldom stretched, baked.
    #[test]
    fn placements_share_what_they_can_and_bake_the_rest() {
        let kit = kit();
        let layout = Arc::new(ShipLayout::default());
        let part = "stowed_anchor";
        let anchor = kit.at(kit.part(part).expect("an anchor"));
        let pieces = anchor.pieces.len();
        let triangles: usize = anchor.pieces.iter().map(|q| q.triangles()).sum();
        let mut fittings = Fittings::new(&kit, &layout, None);
        let at = |x: f32, scale: Vec3| {
            stand_scaled(Vec3::new(x, 1.0, 0.0), Vec3::X, Vec3::Z, Vec3::Y, scale)
        };
        fittings.add(part, at(1.0, Vec3::ONE), false);
        fittings.add(part, at(2.0, Vec3::new(-1.0, 1.0, 1.0)), true);
        fittings.add(part, at(3.0, Vec3::splat(2.0)), false);
        // Stretched alike often enough to share: (n - 1) * triangles >= SHARE_SAVING.
        let often = SHARE_SAVING.div_ceil(triangles) + 1;
        for n in 0..often {
            fittings.add(part, at(4.0 + n as f32, Vec3::new(1.0, 3.0, 1.0)), false);
        }
        fittings.add(part, at(4.0, Vec3::new(1.0, 2.0, 1.0)), false);
        fittings.cut_over = 0.5;
        fittings.add(part, at(5.0, Vec3::ONE), false);
        // A cut that takes nothing off: drawn as modelled.
        fittings.cut_over = 50.0;
        fittings.add(part, at(6.0, Vec3::ONE), false);
        let g = gather(&kit, &fittings, None);
        assert_eq!((g.plain, g.shaped, g.baked), (3, often, 3));
        assert_eq!(g.instances.len(), (3 + often) * pieces);
        let piece = |i: &Instance| match i.mesh {
            MeshKey::Piece(p) => p,
            MeshKey::Shape(_) => panic!("a piece"),
        };
        assert!(g.instances[..pieces]
            .iter()
            .all(|i| !piece(i).mirrored && !i.inside));
        assert!(g.instances[pieces..2 * pieces]
            .iter()
            .all(|i| piece(i).mirrored && i.inside));
        assert_eq!(g.shapes.len(), pieces, "one shape, laid out once");
        let shaped = &g.instances[2 * pieces];
        assert!(matches!(shaped.mesh, MeshKey::Shape(_)));
        assert!(
            (shaped.place.determinant() - 1.0).abs() < 1e-5,
            "a shape's place is rigid"
        );
        assert!(g.missing.is_empty());
        let chunk = g.chunks.values().next().expect("baked");
        assert!(chunk.triangles() > 0);
        assert!(g
            .chunks
            .keys()
            .all(|k| !k.inside && k.along == 0 && k.up == 0));
        // The evenly scaled one, baked first, has its paint laid on at its size.
        let first = &anchor.pieces[0];
        let doubled = chunk.vertices[..first.vertices.len()]
            .iter()
            .zip(&first.vertices)
            .all(|(v, m)| (v.uv[0] - m.uv[0] * 2.0).abs() < 1e-5);
        assert!(doubled, "an evenly scaled part's paint at its size");
        // Nothing of the cut one stands over its cut.
        let cut: Vec<&Vertex> = chunk
            .vertices
            .iter()
            .filter(|v| (v.pos[0] - 5.0).abs() < 0.5)
            .collect();
        assert!(!cut.is_empty());
        assert!(cut.iter().all(|v| v.pos[1] <= 0.5 + 1e-4));
        // A shape drawn by its rigid place lies where the stretched placement's corners would.
        let key = match shaped.mesh {
            MeshKey::Shape(key) => key,
            MeshKey::Piece(_) => unreachable!(),
        };
        let shape = &g.shapes[&key];
        let mut corners = Vec::new();
        let mut tris = Vec::new();
        let source = &anchor.pieces[key.piece as usize];
        fittings::stretched(
            &source.points,
            &source.normals,
            &source.baked,
            &source.indices,
            Stretch::at(at(4.0, Vec3::new(1.0, 3.0, 1.0))),
            &mut corners,
            &mut tris,
        );
        assert_eq!(tris, shape.indices);
        for (c, v) in corners.iter().zip(&shape.vertices) {
            let p = shaped.place.transform_point3(Vec3::from(v.pos));
            assert!(p.distance(c.point) < 1e-4, "{p} against {}", c.point);
            assert!((Vec2::from(v.uv) - c.place).length() < 1e-5);
            assert_eq!(v.uv1, Vertex::uv1_from(c.baked.into()));
        }
        // Gathered again, the same.
        assert_eq!(gather(&kit, &fittings, None), g);
    }

    use glam::Vec2;

    /// A shape mirrored draws as the mirrored placement's corners would, facing the same way.
    #[test]
    fn a_mirrored_shape_faces_as_its_placement() {
        let kit = kit();
        let anchor = kit.at(kit.part("stowed_anchor").unwrap());
        let source = &anchor.pieces[0];
        let place = stand_scaled(
            Vec3::new(3.0, 1.0, 2.0),
            -Vec3::Z,
            Vec3::X,
            Vec3::Y,
            Vec3::new(1.5, 1.0, 2.5),
        ) * Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let p = Placement {
            part: "stowed_anchor".into(),
            place,
            inside: false,
            casts: false,
            wire: false,
            coats: Coats::default(),
            cut_under: f32::NAN,
            cut_over: f32::NAN,
            fit_to_shell: false,
            probe: Vec3::ZERO,
            family: "",
            hinge: None,
        };
        assert!(p.mirrored());
        let Form::Shaped(scale, rigid) = form(anchor, &p, None) else {
            panic!("a shape");
        };
        assert!(rigid.determinant() > 0.0, "the mirror is the shape's");
        let key = ShapeKey {
            part: 0,
            piece: 0,
            scale,
        };
        let run = |place: Mat4| {
            let (mut c, mut t) = (Vec::new(), Vec::new());
            fittings::stretched(
                &source.points,
                &source.normals,
                &source.baked,
                &source.indices,
                Stretch::at(place),
                &mut c,
                &mut t,
            );
            (c, t)
        };
        let (whole, wt) = run(place);
        let (local, lt) = run(key.place());
        assert_eq!(wt, lt);
        let turn = rigid.inverse().transpose();
        for (w, l) in whole.iter().zip(&local) {
            assert!(rigid.transform_point3(l.point).distance(w.point) < 1e-4);
            assert!(turn.transform_vector3(l.normal).distance(w.normal) < 1e-4);
            assert!(
                rigid
                    .transform_vector3(l.tangent.truncate())
                    .distance(w.tangent.truncate())
                    < 1e-4
            );
            assert_eq!(l.tangent.w, w.tangent.w);
        }
    }

    /// The steamer's fittings gather to the same items every time: so many as modelled, at a
    /// shape's size and baked; so many instances and triangles.
    #[test]
    fn the_steamers_fittings_gather_to_a_stable_count() {
        let kit = kit();
        let layout = ship("steamer");
        let g = gather_ship(&layout, &kit, None, ship_fittings::in_turn);
        let c = g.counts(&kit);
        println!(
            "steamer: {} plain, {} shaped, {} baked, {} quads; {c:?}; {} shapes, {} chunks, \
             {} aparts",
            g.plain,
            g.shaped,
            g.baked,
            g.quads,
            g.shapes.len(),
            g.chunks.len(),
            g.aparts.len()
        );
        assert!(g.missing.is_empty(), "the kit places only what it has");
        assert_eq!(c, STEAMER, "the steamer's fittings gathered");
        let again = gather_ship(&layout, &kit, None, ship_fittings::in_turn);
        assert_eq!(again, g, "gathered alike");
        // Spread on a pool, the same.
        let pool = JobPool::new(4);
        assert_eq!(gather_ship(&layout, &kit, None, spread_on(&pool)), g);
    }

    /// The levels made ahead of her upload (ADR 0085) are those of every mesh it asks for, here
    /// and apart, and of no other; made alike on a pool of any size.
    #[test]
    fn levels_are_made_ahead_for_every_mesh_her_upload_asks() {
        fn asked(g: &Gathered, meshes: &mut BTreeSet<MeshKey>, chunks: &mut Vec<Key>) {
            meshes.extend(g.instances.iter().map(|i| i.mesh));
            let drawn = g.chunks.values().filter(|c| !c.finishes.is_empty());
            chunks.extend(drawn.map(Chunk::share_key));
            for apart in g.aparts.values() {
                asked(apart, meshes, chunks);
            }
        }
        let kit = kit();
        let g = gather_ship(&ship("steamer"), &kit, None, ship_fittings::in_turn);
        let making = LodMaking {
            levels: true,
            reorder: false,
        };
        let made = levels(&g, &kit, making, &JobPool::new(3));
        let (mut meshes, mut chunks) = (BTreeSet::new(), Vec::new());
        asked(&g, &mut meshes, &mut chunks);
        assert!(
            !g.aparts.is_empty() && chunks.len() > 8,
            "aparts and chunks"
        );
        for mesh in &meshes {
            let has = match mesh {
                MeshKey::Piece(piece) => made.pieces.contains_key(piece),
                MeshKey::Shape(shape) => made.shapes.contains_key(shape),
            };
            assert!(has, "{mesh:?}: its levels are left to the upload");
        }
        for chunk in &chunks {
            assert!(made.chunks.contains_key(chunk), "a chunk's levels");
        }
        let shared: std::collections::HashSet<Key> = chunks.into_iter().collect();
        assert_eq!(made.len(), meshes.len() + shared.len(), "and no other's");
        assert_eq!(levels(&g, &kit, making, &JobPool::new(1)), made);
    }

    /// Her rigging's ropes and wires, each piece of each line, are drawn as wires: instances of
    /// their part's own mesh stretched by their place, none baked; nothing else is a wire.
    #[test]
    fn her_rigging_is_drawn_as_wires() {
        let kit = kit();
        let rules = BrawlRules::default();
        for name in ["steamer", "barque"] {
            let layout = ship(name);
            let bare = gather_ship(&layout, &kit, None, ship_fittings::in_turn);
            let rigged = gather_ship(&layout, &kit, Some(&rules), ship_fittings::in_turn);
            assert_eq!(bare.wires, 0);
            assert!(rigged.wires > 4, "{name}: {} wires", rigged.wires);
            let wired: Vec<&Instance> = rigged.instances.iter().filter(|i| i.wire).collect();
            assert_eq!(wired.len(), rigged.wires, "{name}: a wire's one piece each");
            for i in wired {
                let MeshKey::Piece(piece) = i.mesh else {
                    panic!("{name}: a wire drawn from a shape");
                };
                assert!(fittings::is_wire(&kit.at(piece.part as usize).name));
                assert!(!i.casts && !i.inside);
            }
            assert!(rigged
                .instances
                .iter()
                .filter(|i| !i.wire)
                .all(|i| match i.mesh {
                    MeshKey::Piece(piece) => !fittings::is_wire(&kit.at(piece.part as usize).name),
                    MeshKey::Shape(shape) => !fittings::is_wire(&kit.at(shape.part as usize).name),
                }));
        }
    }

    /// Her doors' leaves swing on their hinges: every one an instance of a shared mesh with
    /// its hinge, none baked, and the leaves of all her doors drawn with few meshes between them.
    #[test]
    fn her_leaves_come_back_hinged_and_share_their_meshes() {
        let kit = kit();
        for name in ["steamer", "titanic"] {
            let layout = ship(name);
            let g = gather_ship(&layout, &kit, None, ship_fittings::in_turn);
            let part_of = |i: &Instance| match i.mesh {
                MeshKey::Piece(p) => p.part,
                MeshKey::Shape(s) => s.part,
            };
            let leaves: Vec<u32> = ["wood_leaf", "steel_leaf"]
                .iter()
                .filter_map(|part| kit.part(part).map(|p| p as u32))
                .collect();
            let boats: Vec<u32> = [drawing::boat_fittings::BOAT, drawing::boat_fittings::DAVIT]
                .iter()
                .filter_map(|part| kit.part(part).map(|p| p as u32))
                .collect();
            let hinged: Vec<&Instance> = g
                .instances
                .iter()
                .filter(|i| i.hinge.is_some() && leaves.contains(&part_of(i)))
                .collect();
            assert!(!hinged.is_empty(), "{name}'s doors swing");
            // Every leaf of hers swings but the doors her casings' faces are dressed with
            // (ADR 0043), shut in walls no body goes through.
            let mut shut = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
            drawing::house_dressing::dress(&mut shut);
            let pieces = kit
                .part(drawing::house_dressing::LEAF)
                .map_or(0, |p| kit.at(p).pieces.len());
            let shut = shut
                .counts()
                .get(drawing::house_dressing::LEAF)
                .copied()
                .unwrap_or(0)
                * pieces;
            assert_eq!(
                g.instances
                    .iter()
                    .filter(|i| leaves.contains(&part_of(i)) && i.hinge.is_none())
                    .count(),
                shut,
                "{name}: every leaf of hers swings but her casings' shut doors"
            );
            assert!(
                g.instances
                    .iter()
                    .filter(|i| i.hinge.is_some())
                    .all(|i| leaves.contains(&part_of(i)) || boats.contains(&part_of(i))),
                "{name}: her leaves and her hung boats alone swing"
            );
            // The shapes shared anyway (a size of leaf used often) and the leaf's own pieces,
            // drawn at every other size: never a mesh to each door.
            let meshes: std::collections::BTreeSet<MeshKey> =
                hinged.iter().map(|i| i.mesh).collect();
            let pieces = meshes
                .iter()
                .filter(|m| matches!(m, MeshKey::Piece(_)))
                .count();
            println!(
                "{name}: {} leaf items, {} meshes, {pieces} of them pieces",
                hinged.len(),
                meshes.len()
            );
            assert!(
                pieces <= 16,
                "{name}: {pieces} pieces' meshes for her leaves"
            );
            assert!(
                meshes.len() <= 48,
                "{name}: {} meshes for her leaves",
                meshes.len()
            );
        }
    }

    /// With the window her deckhouse's face without a light of her data's has (ADR 0038), and
    /// her houses' deck lamps and benches (ADR 0043), and her holds and stores stowed (ADR 0046:
    /// 123 placements, 68 instances, 7 baked chunk items), as reworked (ADR 0117).
    const STEAMER: Counts = Counts {
        placements: 2440,
        instances: 2216,
        instanced_triangles: 528_594,
        shape_triangles: 19_444,
        chunk_items: 49,
        baked_triangles: 64_948,
    };

    /// The Titanic's whole set gathered, timed (run with --release --nocapture), with what the
    /// frame pays for her items each frame on the CPU: her pose laid on each, and the
    /// renderer's own work for each (its normal matrix, its sort key).
    #[test]
    fn the_titanics_gather_is_timed() {
        let started = Instant::now();
        let kit = kit();
        let read = started.elapsed();
        let layout = ship("titanic");
        let pool = JobPool::new(std::thread::available_parallelism().map_or(4, |n| n.get()));
        let started = Instant::now();
        let mut fittings = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
        ship_fittings::dress_beside(&mut fittings, spread_on(&pool));
        let dressed = started.elapsed();
        let started = Instant::now();
        let shell = shell_of(&layout);
        let fit = shell
            .as_ref()
            .map(|s| move |p: Vec3| ship_drawing::fitted(s, p));
        let g = gather(&kit, &fittings, fit.as_ref().map(|f| f as Fit));
        let gathered = started.elapsed();
        let c = g.counts(&kit);
        let mut meshes: Vec<MeshKey> = g.instances.iter().map(|i| i.mesh).collect();
        meshes.sort_unstable();
        meshes.dedup();
        let mut batches: Vec<(MeshKey, Finish, bool)> = g
            .instances
            .iter()
            .map(|i| (i.mesh, i.finish, i.casts))
            .collect();
        batches.sort_unstable();
        batches.dedup();

        // A frame's CPU work on her instances: the pose laid on, then what prepare_instances
        // does for each (a normal matrix, a sort key), on one thread.
        let pose = Mat4::from_rotation_z(0.01) * Mat4::from_translation(Vec3::new(1.0, -9.0, 0.5));
        let started = Instant::now();
        let posed: Vec<Mat4> = g.instances.iter().map(|i| pose * i.place).collect();
        let normals: f32 = posed.iter().map(|m| m.inverse().transpose().x_axis.x).sum();
        let mut keys: Vec<u128> = g
            .instances
            .iter()
            .enumerate()
            .map(|(n, i)| ((i.finish as u128) << 64) | (n as u128))
            .collect();
        keys.sort_unstable();
        let frame = started.elapsed();
        assert!(normals.is_finite() && !keys.is_empty());

        println!(
            "titanic: kit read in {:.0} ms; {} placements dressed in {:.0} ms, gathered in {:.0} ms",
            read.as_secs_f64() * 1e3,
            fittings.placements.len(),
            dressed.as_secs_f64() * 1e3,
            gathered.as_secs_f64() * 1e3,
        );
        println!(
            "  {} plain, {} shaped, {} baked, {} quads; {} shapes, {} meshes instanced in {} \
             batches; {} chunks; {} aparts\n  {c:?}\n  a frame's CPU over her instances: {:.1} ms",
            g.plain,
            g.shaped,
            g.baked,
            g.quads,
            g.shapes.len(),
            meshes.len(),
            batches.len(),
            g.chunks.len(),
            g.aparts.len(),
            frame.as_secs_f64() * 1e3,
        );
        assert!(fittings.placements.len() > 40_000, "her whole set");
        assert!(g.missing.is_empty());
        assert!(
            batches.len() < 2_000,
            "{} instanced batches: a draw call each",
            batches.len()
        );
        assert!(
            c.baked_triangles < 1_500_000,
            "{} triangles baked",
            c.baked_triangles
        );
    }
}
