//! The models that dress one layout of hers — the whole ship, or a piece of her —, placed
//! by code from that layout and nothing else (LampPlaces, DoorFittings, StairFittings,
//! PortFittings): a part of the kit is set down at a place in her ship space (Unity's
//! `Fittings`). Drawn only: the match reads none of it (D6).
//!
//! Here a part set down is pure data, a [`Placement`]: the model's part name, its place as a
//! `glam::Mat4` in her ship space (the sim's axes), its finishes as told (`Coats`), the way
//! it is drawn (inside her, on the layer her lamps light, or in the open air; casting a
//! shadow or not), the cut it is drawn under, the point it was sorted indoors by (whose room
//! `Placement::room` finds), and the family that set it down.
//!
//! **Client glue.** Unity gathered what was set down into meshes as it went: each part's
//! pieces transformed into a mesh to each stretch of her (`ALONG` of her length by `DECK` of
//! her height) and each way of drawing it (indoors or out, glass or not, casting or not),
//! a part drawn to a size its model does not have (`Placement::stretched`) laid out on its
//! paint again from where its corners come to lie, in metres, so no paint is stretched with
//! it, and cut under `cut_under` and over `cut_over` (the pure part of that is [`stretched`],
//! which the client calls for each piece of such a placement). The client does that gathering from
//! the baked models (ADR 0003), shares a stretch's mesh between her pieces (`MeshShare`), and
//! draws what is set down apart (`Fittings::aparts`) as hidden nodes for its owner to show.
//! The kit is read through the [`Kit`] trait, all the placing needs of it.
//!
//! **Axes.** Unity placed in Unity's mirrored axes; here everything is the sim's. A part is
//! placed by the axes it was modelled along ([`stand`]): its across (Blender's +X, glTF's
//! +X), its way out of the wall it stands on (Blender's -Y, glTF's +Z) and its up (Blender's
//! +Z, glTF's +Y). A Unity `Vector3.Cross` of two ways is the negative of the sim's cross of
//! the same two ways ([`cross`]).

use crate::hinge_swing::Hinge;
use crate::paint::Finish;
use glam::{Mat4, Vec2, Vec3, Vec4};
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How far in front of a part's place the point asked whether it is indoors lies.
pub const PROBE: f32 = 0.05;

/// Her stretches: a mesh to each so far along her length and so high (Unity's `Along`, `Deck`).
pub(crate) const ALONG: f32 = 6.0;
pub(crate) const DECK: f32 = 2.6;

/// How far off a room's floor a placement's probe may be to stand in it (`Placement::room`).
pub(crate) const ROOM_STEP: f64 = 1.5;

/// The models the placing reads: whether a model has a part (Unity's `ModelKit.Has`). The
/// client implements it over the baked models (ADR 0003), each glTF node `PART` with its
/// meshes `PART.FINISH`.
pub trait Kit: Sync {
    /// Whether any model has a part of this name.
    fn has(&self, part: &str) -> bool;

    /// The letters her signs are set in (Unity's `ModelKit.Letters`, C1's `SignFont`): None
    /// where none are baked, and her doorways and her notices go unsigned.
    fn letters(&self) -> Option<&crate::sign_font::SignFont> {
        None
    }

    /// A room's name as the language played titles it on a sign (C6's `Language.Titled`): the
    /// name as her data has it, unless the client says otherwise.
    fn titled(&self, name: &str) -> String {
        name.to_owned()
    }

    /// Words as the language played says them (C6's `Language.T`): the English given, unless
    /// the client says otherwise.
    fn said(&self, words: &str) -> String {
        words.to_owned()
    }
}

/// A kit that has every part: what a plan of her fittings is worked out with when no models
/// are loaded (and the tests).
#[derive(Clone, Copy, Debug, Default)]
pub struct EveryPart;

impl Kit for EveryPart {
    fn has(&self, _part: &str) -> bool {
        true
    }
}

/// A kit that has none: nothing is set down but what needs no model.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoParts;

impl Kit for NoParts {
    fn has(&self, _part: &str) -> bool {
        false
    }
}

/// Whether a point of her ship space is in one of her cells (Unity's `ShipDrawing.Indoors`,
/// C1's): shared by what is set down apart, so it must be callable from any worker.
pub type Indoors<'a> = Arc<dyn Fn(Vec3) -> bool + Send + Sync + 'a>;

/// The parts big enough for their shadow to be seen: a stair's treads and stringers, a
/// door's leaf. A rim, a hinge, a rail or a lamp's guard casts none.
pub(crate) const CASTING: &[&str] = &[
    "stair_tread",
    "stair_plate_tread",
    "stair_riser",
    "stair_stringer",
    "steel_leaf",
    "wood_leaf",
    "stowed_boat",
    "boat_davit",
    "cowl_vent",
    "mushroom_vent",
    "table_cloth",
    "card_table",
    "writing_desk",
    "mess_table",
    "bench_seat",
    "settee",
    "armchair",
    "counter_bay",
    "range_bay",
    "stores_crate",
    "apparatus",
    "berth",
    "capstan_barrel",
    "windlass_case",
    "winch_frame",
    "steam_cylinder",
    "electric_winch",
    "crane_pedestal",
    "crane_house",
    "crane_jib",
    "crutch_post",
    "wildcat",
    "docking_wheel",
    "skylight_bay",
    "locker_bay",
    "deck_bench",
    "hatch_cover",
    "towing_post",
    "engine_bay",
    "aux_machine",
    "condenser",
    "boiler_shell",
    "boiler_uptake",
    "cargo_rack",
    "plummer_block",
    "steering_engine",
    "chain_bin",
    "tank_body",
    "locker",
    "washstand",
    "folded_berth",
    "bookcase",
    "sideboard",
    "wheel_stand",
    "dresser",
];

/// Whether a part casts a shadow (`CASTING`).
pub fn casts(part: &str) -> bool {
    CASTING.contains(&part)
}

/// The parts drawn as wires (ADR 0025): a rope's or a wire's length of her rigging, modelled
/// along its +X from its pivot, each corner's other two its offset from its axis, its paint
/// laid on in units of its own space, u along it. The client draws each placement of one at
/// its place, stretched as it is, one shared mesh for them all, and the renderer keeps it at
/// least about a pixel thick however far off (`shoal_render::DrawItem::wire`).
pub(crate) const WIRES: &[&str] = &[crate::rig_fittings::ROPE, crate::rig_fittings::WIRE];

/// Whether a part is drawn as a wire (`WIRES`).
pub fn is_wire(part: &str) -> bool {
    WIRES.contains(&part)
}

/// Which way a part is drawn: inside her, on the layer her lamps light (and kept out of the
/// sea, `LAYER_NO_SEA`), or in the open air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    OpenAir,
    Inside,
}

impl Layer {
    pub fn of(inside: bool) -> Layer {
        if inside {
            Layer::Inside
        } else {
            Layer::OpenAir
        }
    }
}

/// A part's finishes as told (Unity's `Fittings.Add` arguments): but its meshes of one
/// finish; with its paint — what the model has in White, Wood or Tread — in another finish if
/// given, and its covering — what it has in Upholstery — in another if given: a smoking
/// room's leather; and its pane — what it has in Dark — in another if given: a porthole's
/// daylight; and any finish recoated in another, as told: a hatch's canvas tarred, a mess
/// table's cloth scrubbed deal; or only its meshes of one finish.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coats {
    pub but: Option<Finish>,
    pub painted: Option<Finish>,
    pub covered: Option<Finish>,
    pub glazed: Option<Finish>,
    pub recoated: Vec<(Finish, Finish)>,
    pub only: Option<Finish>,
}

impl Coats {
    pub fn but(finish: Finish) -> Coats {
        Coats {
            but: Some(finish),
            ..Coats::default()
        }
    }

    pub fn painted(finish: Finish) -> Coats {
        Coats {
            painted: Some(finish),
            ..Coats::default()
        }
    }

    pub fn only(finish: Finish) -> Coats {
        Coats {
            only: Some(finish),
            ..Coats::default()
        }
    }

    pub(crate) fn recoated(pairs: &[(Finish, Finish)]) -> Coats {
        Coats {
            recoated: pairs.to_vec(),
            ..Coats::default()
        }
    }

    /// What a mesh of the model in a finish is drawn in, or None where it is not drawn.
    pub fn finish_of(&self, model: Finish) -> Option<Finish> {
        if Some(model) == self.but || self.only.is_some_and(|only| only != model) {
            return None;
        }
        let mut finish = match (self.painted, self.covered, self.glazed) {
            (Some(painted), _, _)
                if matches!(model, Finish::White | Finish::Wood | Finish::Tread) =>
            {
                painted
            }
            (_, Some(covered), _) if model == Finish::Upholstery => covered,
            (_, _, Some(glazed)) if model == Finish::Dark => glazed,
            _ => model,
        };
        for &(from, to) in &self.recoated {
            if model == from {
                finish = to;
            }
        }
        Some(finish)
    }

    /// Whether the mesh is drawn as glass, casting no shadow and kept with the glass.
    pub fn is_glass(finish: Finish) -> bool {
        finish == Finish::Glass || finish == Finish::Shard
    }
}

/// A part set down for good.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// The model's part (glTF node `PART`).
    pub part: Cow<'static, str>,
    /// Its place in her ship space: the part's own space to hers.
    pub place: Mat4,
    /// Whether it is inside her (`Layer::Inside`) or in the open air.
    pub inside: bool,
    /// Whether it casts a shadow (`CASTING`); its glass never does.
    pub casts: bool,
    /// Whether it is drawn as a wire (`WIRES`).
    pub wire: bool,
    pub coats: Coats,
    /// Cut off under the first height and over the second, in her ship space (NaN for no cut):
    /// a stair's stringer ends on the floor it stands on and at the deck it reaches.
    pub cut_under: f32,
    pub cut_over: f32,
    /// Whether each corner of it is brought in onto her drawn shell where it stands past it
    /// (Unity's `Fittings.Fit` set to `ShipDrawing.Fitted`, C1's): her machinery where her
    /// data's boxes reach past her plating (MachineryFittings). The client applies it per corner.
    pub fit_to_shell: bool,
    /// The point it was sorted indoors or out by: its place where told outright.
    pub probe: Vec3,
    /// The family that set it down (`ShipFittings`), or "" outside one.
    pub family: &'static str,
    /// The hinge it swings on as she moves (`hinge_swing`: a door's leaf), drawn turned about
    /// it by the client; None for a part that stands still on her.
    pub hinge: Option<Hinge>,
}

impl Placement {
    pub fn layer(&self) -> Layer {
        Layer::of(self.inside)
    }

    /// Where its pivot lies in her ship space.
    pub fn at(&self) -> Vec3 {
        self.place.w_axis.truncate()
    }

    /// Its scale along each of its own axes.
    pub fn scale(&self) -> Vec3 {
        Vec3::new(
            self.place.x_axis.truncate().length(),
            self.place.y_axis.truncate().length(),
            self.place.z_axis.truncate().length(),
        )
    }

    /// Whether it is drawn mirrored: its triangles wound the other way.
    pub fn mirrored(&self) -> bool {
        self.place.determinant() < 0.0
    }

    /// Whether it is drawn to a size its model does not have, or cut: its faces laid out on
    /// their paint again (Unity's `Fittings.Stretched`).
    pub fn stretched(&self) -> bool {
        let scale = self.scale();
        let largest = scale.max_element();
        let smallest = scale.min_element();
        !self.cut_under.is_nan() || !self.cut_over.is_nan() || largest > smallest * 1.001
    }

    /// The stretch of her it is gathered with: so many `ALONG` along her length, `DECK` up.
    pub fn stretch(&self) -> (i32, i32) {
        let at = self.at();
        ((at.x / ALONG).floor() as i32, (at.y / DECK).floor() as i32)
    }

    /// The room of hers it stands in (`ShipLayout::room_at` of its probe), or -1.
    pub fn room(&self, layout: &ShipLayout) -> i32 {
        layout.room_at(crate::axes::to_sim(self.probe), ROOM_STEP)
    }
}

/// A flat quad of a finish's own picture, its corners in her ship space in order round it,
/// each with its place on that picture, facing the way given: a sign's letter (Unity's
/// `Fittings.AddQuad`). Gathered with the rest, indoors or out as told, casting no shadow; the
/// client winds it so it faces `normal`.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Vec3; 4],
    pub places: [Vec2; 4],
    pub normal: Vec3,
    pub inside: bool,
    pub finish: Finish,
    pub family: &'static str,
}

/// A line of lettering to be set in quads by C1's `Lettering.Line` with the kit's letters:
/// its words, the middle of the line, the way along it and the way its face looks, its
/// letters' height (em), and its finish.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub words: String,
    pub centre: Vec3,
    pub across: Vec3,
    pub normal: Vec3,
    pub em: f32,
    pub inside: bool,
    pub finish: Finish,
    pub family: &'static str,
}

/// A pane of hers that shows the day from inside her (Finish::Daylight): where its glass is,
/// the way into her room from it, and how wide and high its glass is (Unity's
/// `WindowDaylight.Pane`, C3's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub at: Vec3,
    pub inward: Vec3,
    pub wide: f32,
    pub high: f32,
}

/// A place for a part by the axes it was modelled along (tools/models/kit.py), each a way in
/// her ship space: its across (Blender's +X), its way out of the wall it stands on (-Y) and
/// its up (+Z), scaled along each. The three need not be a turn of the model's own: a part
/// set down mirrored is drawn mirrored.
pub fn stand_scaled(at: Vec3, across: Vec3, outward: Vec3, up: Vec3, scale: Vec3) -> Mat4 {
    // glTF's axes are Blender's (x, z, -y): across, up, outward.
    Mat4::from_cols(
        (across * scale.x).extend(0.0),
        (up * scale.z).extend(0.0),
        (outward * scale.y).extend(0.0),
        Vec4::new(at.x, at.y, at.z, 1.0),
    )
}

pub fn stand(at: Vec3, across: Vec3, outward: Vec3, up: Vec3) -> Mat4 {
    stand_scaled(at, across, outward, up, Vec3::ONE)
}

/// Unity's `Vector3.Cross` of two ways, as the sim's axes have it: Unity's axes are the
/// sim's mirrored, so its cross is the negative of the sim's.
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    b.cross(a)
}

/// A way of her plan (x along her, y across to starboard) as a level way of her ship space:
/// the families' `Way`.
pub fn way(plan: sim::vec2::Vec2) -> Vec3 {
    Vec3::new(plan.x as f32, 0.0, plan.y as f32)
}

/// A part turned to stand out of its face the way given, its up the way given squared to it
/// (Unity's `Quaternion.LookRotation(-outward, up)` as a part's turn), unscaled.
pub fn facing(at: Vec3, outward: Vec3, up: Vec3) -> Mat4 {
    let outward = outward.normalize();
    let across = up.cross(outward).normalize();
    let up = outward.cross(across);
    stand(at, across, outward, up)
}

/// The fittings of a layout of hers: what each family set down into them.
pub struct Fittings<'a> {
    kit: &'a dyn Kit,
    layout: &'a Arc<ShipLayout>,
    indoors: Option<Indoors<'a>>,
    /// The match's rules her rigging keeps a body clear by (RigFittings): None, and she is not
    /// rigged.
    rules: Option<&'a BrawlRules>,
    /// What every family reads of her layout, shared by fittings beside these and apart.
    survey: Arc<crate::survey::Survey>,
    /// The family what is set down now is told to (ShipFittings).
    pub family: &'static str,
    pub placements: Vec<Placement>,
    pub quads: Vec<Quad>,
    pub signs: Vec<Sign>,
    /// What is set down apart, by name: each gathered on its own and hung hidden (`apart`).
    apart: BTreeMap<String, Fittings<'a>>,
    leaves: Vec<Rect2>,
    leaves_at: Vec<f64>,
    /// How many of its leaves it was given to keep clear of (`beside`), not set down in it.
    leaves_given: usize,
    /// Whether its leaves were not laid out when it was made (`beside_unlaid`), and are not to be read.
    leaves_unlaid: bool,
    /// Each pane of hers that shows the day from inside her (Finish::Daylight).
    pub daylit: Vec<Pane>,
    /// While set, what is set down is cut off under the first height and over the second, in
    /// her ship space. NaN for no cut.
    pub cut_under: f32,
    pub cut_over: f32,
    /// While set, what is set down is brought in onto her drawn shell (`Placement::fit_to_shell`).
    pub fit_to_shell: bool,
    counts: BTreeMap<Cow<'static, str>, usize>,
}

impl<'a> Fittings<'a> {
    /// The fittings of a layout of hers, sorting indoors or out by the sorting given (none:
    /// all outdoors).
    pub fn new(
        kit: &'a dyn Kit,
        layout: &'a Arc<ShipLayout>,
        indoors: Option<Indoors<'a>>,
    ) -> Self {
        Self {
            kit,
            layout,
            indoors,
            rules: None,
            survey: Arc::new(crate::survey::Survey::new(layout)),
            family: "",
            placements: Vec::new(),
            quads: Vec::new(),
            signs: Vec::new(),
            apart: BTreeMap::new(),
            leaves: Vec::new(),
            leaves_at: Vec::new(),
            leaves_given: 0,
            leaves_unlaid: false,
            daylit: Vec::new(),
            cut_under: f32::NAN,
            cut_over: f32::NAN,
            fit_to_shell: false,
            counts: BTreeMap::new(),
        }
    }

    pub fn layout(&self) -> &'a ShipLayout {
        self.layout
    }

    /// Sets down with whatever cuts and fitting `set` gives, then puts back those it had: a
    /// cut made for one part never reaches the next.
    pub(crate) fn keeping_cuts<R>(&mut self, set: impl FnOnce(&mut Self) -> R) -> R {
        let (under, over, fit) = (self.cut_under, self.cut_over, self.fit_to_shell);
        let set_down = set(self);
        (self.cut_under, self.cut_over, self.fit_to_shell) = (under, over, fit);
        set_down
    }

    /// Her layout, shared: what her rooms' walls hold (RoomWalls).
    pub fn shared(&self) -> &'a Arc<ShipLayout> {
        self.layout
    }

    /// What every family reads of her layout, worked out once (Survey).
    pub fn survey(&self) -> &Arc<crate::survey::Survey> {
        &self.survey
    }

    pub fn kit(&self) -> &'a dyn Kit {
        self.kit
    }

    pub fn indoors(&self) -> Option<Indoors<'a>> {
        self.indoors.clone()
    }

    /// These fittings, told the match's rules her rigging keeps a body clear by (RigFittings,
    /// which Unity handed them apart): fittings beside these and apart are told them too.
    pub fn with_rules(mut self, rules: &'a BrawlRules) -> Self {
        self.rules = Some(rules);
        self
    }

    /// The match's rules these fittings were told (`with_rules`); None for none.
    pub fn rules(&self) -> Option<&'a BrawlRules> {
        self.rules
    }

    /// Fittings of the same layout and kit, empty, for a family of hers to be dressed into on a
    /// worker of its own and appended here after (`append`, ShipFittings): sorting indoors or
    /// out with the sorting given, and given the leaves set down here so far to keep clear of,
    /// which `append` does not take again.
    pub fn beside(&self, indoors: Option<Indoors<'a>>) -> Fittings<'a> {
        let mut beside = Fittings::new(self.kit, self.layout, indoors);
        beside.rules = self.rules;
        beside.survey = Arc::clone(&self.survey);
        beside.leaves.extend_from_slice(&self.leaves);
        beside.leaves_at.extend_from_slice(&self.leaves_at);
        beside.leaves_given = self.leaves.len();
        beside
    }

    /// The same, for a family that keeps clear of no leaf, begun before her doors' leaves are
    /// laid out (DoorFittings::lay): asking for its leaves panics, so a family that comes to
    /// keep clear of them is not dressed blind of them (ShipFittings).
    pub(crate) fn beside_unlaid(&self, indoors: Option<Indoors<'a>>) -> Fittings<'a> {
        let mut beside = self.beside(indoors);
        beside.leaves_unlaid = true;
        beside
    }

    /// What is set down under a name, gathered on its own, for its owner to show: a pane's
    /// broken look (BrokenGlass).
    pub fn apart(&mut self, name: &str) -> &mut Fittings<'a> {
        if !self.apart.contains_key(name) {
            let mut apart = Fittings::new(self.kit, self.layout, self.indoors.clone());
            apart.rules = self.rules;
            apart.survey = Arc::clone(&self.survey);
            apart.family = self.family;
            self.apart.insert(name.to_owned(), apart);
        }
        let apart = self.apart.get_mut(name).expect("just made");
        apart.family = self.family;
        apart
    }

    /// What is set down apart, by name.
    pub fn aparts(&self) -> &BTreeMap<String, Fittings<'a>> {
        &self.apart
    }

    /// What other fittings of the same layout set down, appended after all these set down, as
    /// if set down here in turn — apart, the leaves and panes kept, the counts. The other is
    /// spent; of its leaves only those set down there are taken, not those it was given to
    /// keep clear of (`beside`).
    pub fn append(&mut self, other: Fittings<'a>) {
        let Fittings {
            placements,
            quads,
            signs,
            apart,
            leaves,
            leaves_at,
            leaves_given,
            daylit,
            counts,
            ..
        } = other;
        self.placements.extend(placements);
        self.quads.extend(quads);
        self.signs.extend(signs);
        for (name, fittings) in apart {
            match self.apart.get_mut(&name) {
                Some(into) => into.append(fittings),
                None => {
                    self.apart.insert(name, fittings);
                }
            }
        }
        self.leaves.extend_from_slice(&leaves[leaves_given..]);
        self.leaves_at.extend_from_slice(&leaves_at[leaves_given..]);
        self.daylit.extend(daylit);
        for (part, count) in counts {
            *self.counts.entry(part).or_insert(0) += count;
        }
    }

    /// Where a door's leaf lies open against a wall, each a rectangle of her plan and the
    /// height of its sill: what stands on a wall there is behind a door (PortFittings).
    pub fn leaves(&self) -> &[Rect2] {
        assert!(
            !self.leaves_unlaid,
            "her doors' leaves asked for before they were laid out: the family keeps clear of them (ShipFittings)"
        );
        &self.leaves
    }

    pub fn leaves_at(&self) -> &[f64] {
        assert!(
            !self.leaves_unlaid,
            "her doors' leaves asked for before they were laid out: the family keeps clear of them (ShipFittings)"
        );
        &self.leaves_at
    }

    /// Her doors' leaves laid out where they lie open (DoorFittings).
    pub fn add_leaf(&mut self, leaf: Rect2, at: f64) {
        self.leaves.push(leaf);
        self.leaves_at.push(at);
    }

    /// Whether a point of her ship space is in one of her cells.
    pub fn inside(&self, point: Vec3) -> bool {
        self.indoors.as_ref().is_some_and(|indoors| indoors(point))
    }

    /// How many of each part were set down.
    pub fn counts(&self) -> &BTreeMap<Cow<'static, str>, usize> {
        &self.counts
    }

    /// How many were set down of each family, here and apart.
    pub fn by_family(&self) -> BTreeMap<&'static str, usize> {
        let mut by = BTreeMap::new();
        self.count_families(&mut by);
        by
    }

    fn count_families(&self, by: &mut BTreeMap<&'static str, usize>) {
        for placement in &self.placements {
            *by.entry(placement.family).or_insert(0) += 1;
        }
        for apart in self.apart.values() {
            apart.count_families(by);
        }
    }

    /// What was set down, in a line: how many of each part.
    pub fn told(&self) -> String {
        let mut told = String::from("models: ");
        for (part, count) in &self.counts {
            told.push_str(&format!("{count} {part}, "));
        }
        told.push_str(&format!("{} placements", self.placements.len()));
        told
    }

    /// A part set down for good, but its meshes of one finish if told: sorted indoors or out by
    /// the point given.
    pub(crate) fn add_probed(
        &mut self,
        part: impl Into<Cow<'static, str>>,
        place: Mat4,
        probe: Vec3,
        but: Option<Finish>,
    ) {
        let inside = self.inside(probe);
        self.place(
            part.into(),
            place,
            inside,
            Coats {
                but,
                ..Coats::default()
            },
            Some(probe),
        );
    }

    /// A part set down for good, indoors or out as told.
    pub fn add(&mut self, part: impl Into<Cow<'static, str>>, place: Mat4, inside: bool) {
        self.place(part.into(), place, inside, Coats::default(), None);
    }

    /// A part set down for good, indoors or out as told, its finishes as told (`Coats`).
    pub(crate) fn add_coated(
        &mut self,
        part: impl Into<Cow<'static, str>>,
        place: Mat4,
        inside: bool,
        coats: Coats,
    ) {
        self.place(part.into(), place, inside, coats, None);
    }

    fn place(
        &mut self,
        part: Cow<'static, str>,
        place: Mat4,
        inside: bool,
        coats: Coats,
        probe: Option<Vec3>,
    ) -> bool {
        if !self.kit.has(&part) {
            return false;
        }
        *self.counts.entry(part.clone()).or_insert(0) += 1;
        let casts = casts(&part);
        let wire = is_wire(&part);
        self.placements.push(Placement {
            part,
            place,
            inside,
            casts,
            wire,
            coats,
            cut_under: self.cut_under,
            cut_over: self.cut_over,
            fit_to_shell: self.fit_to_shell,
            probe: probe.unwrap_or_else(|| place.w_axis.truncate()),
            family: self.family,
            hinge: None,
        });
        true
    }

    /// A part set down to swing on a hinge as she moves (`Placement::hinge`), indoors or out as
    /// told, its finishes as told.
    pub(crate) fn add_hinged(
        &mut self,
        part: impl Into<Cow<'static, str>>,
        place: Mat4,
        inside: bool,
        coats: Coats,
        hinge: Hinge,
    ) {
        if self.place(part.into(), place, inside, coats, None) {
            if let Some(placed) = self.placements.last_mut() {
                placed.hinge = Some(hinge);
            }
        }
    }

    /// A flat quad of a finish's own picture (`Quad`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_quad(
        &mut self,
        corners: [Vec3; 4],
        places: [Vec2; 4],
        normal: Vec3,
        inside: bool,
        finish: Finish,
    ) {
        self.quads.push(Quad {
            corners,
            places,
            normal,
            inside,
            finish,
            family: self.family,
        });
    }

    /// A line of lettering (`Sign`), for the client to set with the kit's letters.
    #[allow(clippy::too_many_arguments)]
    pub fn add_sign(
        &mut self,
        words: &str,
        centre: Vec3,
        across: Vec3,
        normal: Vec3,
        em: f32,
        inside: bool,
        finish: Finish,
    ) {
        self.signs.push(Sign {
            words: words.to_owned(),
            centre,
            across,
            normal,
            em,
            inside,
            finish,
            family: self.family,
        });
    }

    /// A digest of everything set down so far — every placement in order, what is set down
    /// apart under each name, the leaves and the panes kept: what dressing them on workers
    /// leaves as it was (FittingsTests).
    pub fn digest(&self) -> String {
        let mut hash = crate::mesh_share::Hasher::default();
        self.mix(&mut hash);
        let key = hash.done(self.placements.len(), self.apart.len());
        format!(
            "{} placements, {:016x}{:016x}",
            self.placements.len(),
            key.first,
            key.second
        )
    }

    fn mix(&self, hash: &mut crate::mesh_share::Hasher) {
        fn text(hash: &mut crate::mesh_share::Hasher, text: &str) {
            for byte in text.bytes() {
                hash.add_u32(byte as u32);
            }
            hash.add_u32(0xFFFF_FFFF);
        }
        fn double(hash: &mut crate::mesh_share::Hasher, value: f64) {
            let bits = value.to_bits();
            hash.add_u32(bits as u32);
            hash.add_u32((bits >> 32) as u32);
        }
        for placement in &self.placements {
            text(hash, &placement.part);
            hash.add_floats(&placement.place.to_cols_array());
            hash.add_u32(placement.inside as u32);
            hash.add_u32(placement.casts as u32);
            for finish in [
                placement.coats.but,
                placement.coats.painted,
                placement.coats.covered,
                placement.coats.glazed,
                placement.coats.only,
            ] {
                hash.add_u32(finish.map_or(u32::MAX, |f| f as u32));
            }
            for (from, to) in &placement.coats.recoated {
                hash.add_u32(*from as u32);
                hash.add_u32(*to as u32);
            }
            hash.add_f32(placement.cut_under);
            hash.add_f32(placement.cut_over);
            hash.add_u32(placement.fit_to_shell as u32);
            hash.add_floats(&placement.probe.to_array());
            if let Some(hinge) = &placement.hinge {
                hash.add_floats(&hinge.pin.to_array());
                hash.add_floats(&hinge.axis.to_array());
                hash.add_floats(&hinge.arm.to_array());
                hash.add_floats(&[hinge.gyration, hinge.low, hinge.high]);
            }
        }
        for quad in &self.quads {
            for corner in quad.corners {
                hash.add_floats(&corner.to_array());
            }
            for place in quad.places {
                hash.add_floats(&place.to_array());
            }
            hash.add_floats(&quad.normal.to_array());
            hash.add_u32(quad.inside as u32);
            hash.add_u32(quad.finish as u32);
        }
        for sign in &self.signs {
            text(hash, &sign.words);
            hash.add_floats(&sign.centre.to_array());
            hash.add_floats(&sign.across.to_array());
            hash.add_floats(&sign.normal.to_array());
            hash.add_f32(sign.em);
            hash.add_u32(sign.inside as u32);
            hash.add_u32(sign.finish as u32);
        }
        for (name, apart) in &self.apart {
            text(hash, name);
            apart.mix(hash);
        }
        for leaf in &self.leaves {
            double(hash, leaf.position.x);
            double(hash, leaf.position.y);
            double(hash, leaf.size.x);
            double(hash, leaf.size.y);
        }
        for &at in &self.leaves_at {
            double(hash, at);
        }
        for pane in &self.daylit {
            hash.add_floats(&pane.at.to_array());
            hash.add_floats(&pane.inward.to_array());
            hash.add_f32(pane.wide);
            hash.add_f32(pane.high);
        }
        hash.add_u32(self.placements.len() as u32);
    }
}

/// A corner of a part's piece as gathered: where it lies in her ship space, its normal, its
/// tangent (w the bitangent's hand), and its place on its paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub point: Vec3,
    pub normal: Vec3,
    pub tangent: Vec4,
    pub place: Vec2,
}

/// A piece of a part scaled along its own axes, as the client gathers a placement that is
/// `Placement::stretched` (Unity's `Fittings.Stretched`): each face laid out again along the two
/// of the part's axes it lies nearest once scaled, a metre to a unit, as the model's own layout
/// is at its own size (kit.py's box_uv); cut off under `under` and over `over` (NaN for no
/// cut, `cut`); each corner brought in by `fit` where given (`Placement::fit_to_shell`).
///
/// The piece is its points and normals in the part's own space (glTF's) and its triangles, three
/// indices each. Each face drawn is appended to `into` as its corners, and to `triangles` as a
/// fan of indices into `into`, wound as the model's own are (swapped where `place` mirrors
/// it). Gives how many triangles were drawn.
///
/// Ported against Unity's: the part's axes are glTF's (Blender's x, z, -y) where Unity's were
/// Blender's (x, z, y) — the same three in the same order, so a face is laid along the same two;
/// its place along its out (the third) runs the other way, which on a paint that tiles is the
/// same paint. The tangent's hand is glTF's, the bitangent `normal.cross(tangent) * w`.
#[allow(clippy::too_many_arguments)]
pub fn stretched(
    points: &[Vec3],
    normals: &[Vec3],
    corners: &[u32],
    place: Mat4,
    under: f32,
    over: f32,
    fit: Option<&dyn Fn(Vec3) -> Vec3>,
    into: &mut Vec<Corner>,
    triangles: &mut Vec<u32>,
) -> usize {
    let scale = Vec3::new(
        place.x_axis.truncate().length(),
        place.y_axis.truncate().length(),
        place.z_axis.truncate().length(),
    );
    let mirrored = place.determinant() < 0.0;
    let turned = place.inverse().transpose();
    let mut drawn = 0;
    let mut face: Vec<Corner> = Vec::with_capacity(8);
    let mut kept: Vec<Corner> = Vec::with_capacity(8);
    for triangle in corners.as_chunks::<3>().0 {
        let (a, b, c) = (
            triangle[0] as usize,
            triangle[1] as usize,
            triangle[2] as usize,
        );
        let pa = points[a] * scale;
        let pb = points[b] * scale;
        let pc = points[c] * scale;
        let looks = (pb - pa).cross(pc - pa).abs();
        let axis = if looks.x >= looks.y && looks.x >= looks.z {
            0
        } else if looks.y >= looks.z {
            1
        } else {
            2
        };

        // The model's own layout (kit.py) in Blender's axes, which are (x, z, -y) of these:
        // across a wall and up it, or across and out for a face that looks up or down.
        let u = if axis == 0 { 2 } else { 0 };
        let v = if axis == 1 { 2 } else { 1 };
        let mut along_u = Vec3::ZERO;
        along_u[u] = 1.0;
        let mut along_v = Vec3::ZERO;
        along_v[v] = 1.0;
        let tangent = place.transform_vector3(along_u).normalize();
        let other = place.transform_vector3(along_v).normalize();
        face.clear();
        for turn in 0..3 {
            // a, then b and c, or c and b where mirrored.
            let corner = if turn == 0 {
                a
            } else if (turn == 1) == mirrored {
                c
            } else {
                b
            };
            let point = points[corner] * scale;
            let normal = turned.transform_vector3(normals[corner]).normalize();
            let across = (tangent - normal * normal.dot(tangent)).normalize();
            let hand = if normal.cross(across).dot(other) < 0.0 {
                -1.0
            } else {
                1.0
            };
            face.push(Corner {
                point: place.transform_point3(points[corner]),
                normal,
                tangent: across.extend(hand),
                place: Vec2::new(point[u], point[v]),
            });
        }

        if !under.is_nan() {
            cut(&mut face, &mut kept, under, 1.0);
        }
        if !over.is_nan() {
            cut(&mut face, &mut kept, over, -1.0);
        }

        let first = into.len() as u32;
        for corner in &face {
            let mut corner = *corner;
            if let Some(fit) = fit {
                corner.point = fit(corner.point);
            }
            into.push(corner);
        }
        for fan in 2..face.len() as u32 {
            triangles.extend_from_slice(&[first, first + fan - 1, first + fan]);
            drawn += 1;
        }
    }
    drawn
}

/// What of a flat face lies on the side of a height a way (1 over it, -1 under it) points to
/// (Unity's `Fittings.Cut`): `face` is left holding it, `spare` used on the way.
pub fn cut(face: &mut Vec<Corner>, spare: &mut Vec<Corner>, height: f32, way: f32) {
    spare.clear();
    for index in 0..face.len() {
        let from = face[index];
        let to = face[(index + 1) % face.len()];
        let before = (from.point.y - height) * way;
        let after = (to.point.y - height) * way;
        if before >= 0.0 {
            spare.push(from);
        }
        if (before >= 0.0) != (after >= 0.0) {
            let share = before / (before - after);
            spare.push(Corner {
                point: from.point.lerp(to.point, share),
                normal: from.normal.lerp(to.normal, share).normalize(),
                tangent: from.tangent,
                place: from.place.lerp(to.place, share),
            });
        }
    }
    face.clear();
    face.extend_from_slice(spare);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_puts_the_model_axes_where_told() {
        let place = stand_scaled(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::X,
            Vec3::Z,
            Vec3::Y,
            Vec3::new(2.0, 3.0, 4.0),
        );
        assert_eq!(place.transform_point3(Vec3::ZERO), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(place.transform_vector3(Vec3::X), Vec3::X * 2.0);
        assert_eq!(place.transform_vector3(Vec3::Y), Vec3::Y * 4.0);
        assert_eq!(place.transform_vector3(Vec3::Z), Vec3::Z * 3.0);
        assert!(place.determinant() > 0.0);
    }

    #[test]
    fn coats_follow_the_order_unity_reads_them() {
        let coats = Coats {
            painted: Some(Finish::Dark),
            covered: Some(Finish::Leather),
            recoated: vec![(Finish::Wood, Finish::Linen)],
            ..Coats::default()
        };
        assert_eq!(coats.finish_of(Finish::White), Some(Finish::Dark));
        assert_eq!(coats.finish_of(Finish::Wood), Some(Finish::Linen));
        assert_eq!(coats.finish_of(Finish::Upholstery), Some(Finish::Leather));
        assert_eq!(coats.finish_of(Finish::Iron), Some(Finish::Iron));
        assert_eq!(Coats::but(Finish::Glass).finish_of(Finish::Glass), None);
        assert_eq!(Coats::only(Finish::Glass).finish_of(Finish::Iron), None);
    }

    #[test]
    fn unity_cross_is_the_sims_mirrored() {
        // Unity: Cross(forward, up) = left... as ways: bow x up is port in Unity's frame.
        let port = cross(crate::axes::BOW, Vec3::Y);
        assert_eq!(port, -crate::axes::STARBOARD);
    }

    #[test]
    fn a_stretched_face_is_laid_out_in_metres_and_cut() {
        // A unit square standing in the part's across and up, facing out (+Z), drawn 3 m wide
        // and 2 m high, and cut over 1.5 m.
        let points = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let normals = [Vec3::Z; 4];
        let corners = [0, 1, 2, 0, 2, 3];
        let place = Mat4::from_scale(Vec3::new(3.0, 2.0, 1.0));
        let mut into = Vec::new();
        let mut triangles = Vec::new();
        let drawn = stretched(
            &points,
            &normals,
            &corners,
            place,
            f32::NAN,
            1.5,
            None,
            &mut into,
            &mut triangles,
        );
        assert!(drawn >= 2);
        for corner in &into {
            assert!(corner.point.y <= 1.5 + 1e-5, "cut over 1.5 m");
            assert!(
                (corner.place.x - corner.point.x).abs() < 1e-5,
                "a metre to a unit"
            );
            assert!((corner.place.y - corner.point.y).abs() < 1e-5);
            assert_eq!(corner.normal, Vec3::Z);
        }
        assert!(into.iter().any(|c| (c.point.y - 1.5).abs() < 1e-5));

        // Mirrored, each triangle is wound the other way.
        let mut mirrored = Vec::new();
        let mut wound = Vec::new();
        stretched(
            &points,
            &normals,
            &corners[..3],
            Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
            f32::NAN,
            f32::NAN,
            None,
            &mut mirrored,
            &mut wound,
        );
        assert_eq!(mirrored[1].point, Vec3::new(-1.0, 1.0, 0.0), "c before b");
    }
}
