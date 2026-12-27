//! Her fittings, placed by code from her layout alone: drawn only, the match reads none (ADR 0003).

use crate::door_leaf::Leaf;
use crate::hinge_swing::Hinge;
use crate::paint::Finish;
use glam::{Mat4, Vec2, Vec3, Vec4};
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, LazyLock};

/// Whether a model has a part (Unity's `ModelKit.Has`); the client's is the baked models.
pub trait Kit: Sync {
    fn has(&self, part: &str) -> bool;

    /// Unity's `ModelKit.Letters`: None where none are baked, and her signs go unsigned.
    fn letters(&self) -> Option<&crate::sign_font::SignFont> {
        None
    }

    /// C6's `Language.Titled`.
    fn titled(&self, name: &str) -> String {
        name.to_owned()
    }

    /// C6's `Language.T`.
    fn said(&self, words: &str) -> String {
        words.to_owned()
    }
}

/// What her plan is worked out with when no models are loaded (and the tests).
#[derive(Clone, Copy, Debug, Default)]
pub struct EveryPart;

impl Kit for EveryPart {
    fn has(&self, _part: &str) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoParts;

impl Kit for NoParts {
    fn has(&self, _part: &str) -> bool {
        false
    }
}

/// Unity's `ShipDrawing.Indoors`, called from any worker.
pub type Indoors<'a> = Arc<dyn Fn(Vec3) -> bool + Send + Sync + 'a>;

/// Gathered once from the families' own lists (`ship_fittings::Family::casting`).
static CASTING: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let families = crate::ship_fittings::every();
    families
        .flat_map(|family| family.casting.iter().copied())
        .collect()
});

static WIRES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let families = crate::ship_fittings::every();
    families
        .flat_map(|family| family.wires.iter().copied())
        .collect()
});

pub fn casts(part: &str) -> bool {
    CASTING.contains(part)
}

pub fn is_wire(part: &str) -> bool {
    WIRES.contains(part)
}

/// Painted takes White, Wood and Tread; covered takes Upholstery; glazed takes Dark.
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

    pub fn is_glass(finish: Finish) -> bool {
        matches!(finish, Finish::Glass | Finish::Shard | Finish::Clear)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub part: Cow<'static, str>,
    /// The part's own space to her ship space.
    pub place: Mat4,
    pub inside: bool,
    /// Its glass never casts, whatever this says.
    pub casts: bool,
    pub wire: bool,
    pub coats: Coats,
    /// NaN for no cut: a stair's stringer ends on its floor and at the deck it reaches.
    pub cut_under: f32,
    pub cut_over: f32,
    /// Corners brought onto her drawn shell where they stand past it (Unity's `Fittings.Fit`).
    pub fit_to_shell: bool,
    pub probe: Vec3,
    pub family: &'static str,
    pub hinge: Option<Hinge>,
    /// Loose furniture, by the prop a match has it as: drawn where the match has it.
    pub loose: Option<u32>,
    pub made_fast: Option<MadeFast>,
    /// A gallery's balustrade, by its place in `Grand::bays`: drawn while its railings stand.
    pub bay: Option<u32>,
}

/// What holds a piece of her rigging: once either end's hold is gone, so is it (ADR 0385).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MadeFast {
    /// How far along her its line's ends are held.
    pub ends: [f32; 2],
    /// The one of her `spars::stacks` it goes with.
    pub funnel: Option<u8>,
}

impl Placement {
    pub fn at(&self) -> Vec3 {
        self.place.w_axis.truncate()
    }

    pub fn scale(&self) -> Vec3 {
        Vec3::new(
            self.place.x_axis.truncate().length(),
            self.place.y_axis.truncate().length(),
            self.place.z_axis.truncate().length(),
        )
    }

    pub fn mirrored(&self) -> bool {
        self.place.determinant() < 0.0
    }

    /// Its faces laid out on their paint again (Unity's `Fittings.Stretched`).
    pub fn stretched(&self) -> bool {
        let scale = self.scale();
        let largest = scale.max_element();
        let smallest = scale.min_element();
        !self.cut_under.is_nan() || !self.cut_over.is_nan() || largest > smallest * 1.001
    }
}

/// A flat quad of a finish's own picture (a sign's letter); the client winds it to face `normal`.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Vec3; 4],
    pub places: [Vec2; 4],
    pub normal: Vec3,
    pub inside: bool,
    pub finish: Finish,
    pub family: &'static str,
}

/// A line set in quads by C1's `Lettering.Line` with the kit's letters; `em` is letter height.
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

/// A pane that shows the day from inside her (Unity's `WindowDaylight.Pane`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub at: Vec3,
    pub inward: Vec3,
    pub wide: f32,
    pub high: f32,
}

/// A place by the part's modelled axes (tools/models/kit.py); a mirrored set is drawn mirrored.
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

/// Unity's `Vector3.Cross`: its axes are the sim's mirrored, so its cross is the negative.
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    b.cross(a)
}

/// A plan way (x along her, y to starboard) as a level way of her ship space.
pub fn way(plan: sim::vec2::Vec2) -> Vec3 {
    Vec3::new(plan.x as f32, 0.0, plan.y as f32)
}

/// Unity's `Quaternion.LookRotation(-outward, up)` as a part's turn, unscaled.
pub fn facing(at: Vec3, outward: Vec3, up: Vec3) -> Mat4 {
    let outward = outward.normalize();
    let across = up.cross(outward).normalize();
    let up = outward.cross(across);
    stand(at, across, outward, up)
}

pub struct Fittings<'a> {
    kit: &'a dyn Kit,
    layout: &'a Arc<ShipLayout>,
    indoors: Option<Indoors<'a>>,
    /// None, and she is not rigged (RigFittings).
    rules: Option<&'a BrawlRules>,
    survey: Arc<crate::survey::Survey>,
    pub family: &'static str,
    pub placements: Vec<Placement>,
    pub quads: Vec<Quad>,
    pub signs: Vec<Sign>,
    apart: BTreeMap<String, Fittings<'a>>,
    leaves: Vec<Leaf>,
    /// Leaves given by `beside` to keep clear of, not set down here.
    leaves_given: usize,
    leaves_unlaid: bool,
    pub daylit: Vec<Pane>,
    /// NaN for no cut.
    pub cut_under: f32,
    pub cut_over: f32,
    pub fit_to_shell: bool,
    counts: BTreeMap<Cow<'static, str>, usize>,
}

impl<'a> Fittings<'a> {
    /// With no `indoors`, all is outdoors.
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

    /// Puts the cuts back after `set`: a cut made for one part never reaches the next.
    pub(crate) fn keeping_cuts<R>(&mut self, set: impl FnOnce(&mut Self) -> R) -> R {
        let (under, over, fit) = (self.cut_under, self.cut_over, self.fit_to_shell);
        let set_down = set(self);
        (self.cut_under, self.cut_over, self.fit_to_shell) = (under, over, fit);
        set_down
    }

    pub fn shared(&self) -> &'a Arc<ShipLayout> {
        self.layout
    }

    pub fn survey(&self) -> &Arc<crate::survey::Survey> {
        &self.survey
    }

    pub fn kit(&self) -> &'a dyn Kit {
        self.kit
    }

    pub fn indoors(&self) -> Option<Indoors<'a>> {
        self.indoors.clone()
    }

    /// `indoors` as the families' `placements` ask it.
    pub(crate) fn sorting(&self) -> Option<&dyn Fn(Vec3) -> bool> {
        self.indoors
            .as_ref()
            .map(|indoors| indoors.as_ref() as &dyn Fn(Vec3) -> bool)
    }

    /// Fittings beside these and apart are told them too.
    pub fn with_rules(mut self, rules: &'a BrawlRules) -> Self {
        self.rules = Some(rules);
        self
    }

    pub fn rules(&self) -> Option<&'a BrawlRules> {
        self.rules
    }

    /// For a family dressed on its own worker and `append`ed after; clear of the leaves so far.
    pub fn beside(&self, indoors: Option<Indoors<'a>>) -> Fittings<'a> {
        let mut beside = Fittings::new(self.kit, self.layout, indoors);
        beside.rules = self.rules;
        beside.survey = Arc::clone(&self.survey);
        beside.leaves.extend_from_slice(&self.leaves);
        beside.leaves_given = self.leaves.len();
        beside
    }

    /// Begun before her doors' leaves are laid out: reading them panics, so none dresses blind.
    pub(crate) fn beside_unlaid(&self, indoors: Option<Indoors<'a>>) -> Fittings<'a> {
        let mut beside = self.beside(indoors);
        beside.leaves_unlaid = true;
        beside
    }

    /// Gathered on its own for its owner to show: a pane's broken look (BrokenGlass).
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

    pub fn aparts(&self) -> &BTreeMap<String, Fittings<'a>> {
        &self.apart
    }

    /// Of its leaves only those set down there are taken, not those given by `beside`.
    pub fn append(&mut self, other: Fittings<'a>) {
        let Fittings {
            placements,
            quads,
            signs,
            apart,
            leaves,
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
        self.daylit.extend(daylit);
        for (part, count) in counts {
            *self.counts.entry(part).or_insert(0) += count;
        }
    }

    /// Where door leaves lie open on a wall: what stands there is behind a door (PortFittings).
    pub fn leaves(&self) -> &[Leaf] {
        assert!(
            !self.leaves_unlaid,
            "her doors' leaves asked for before they were laid out: the family keeps clear of them (ShipFittings)"
        );
        &self.leaves
    }

    /// The floor each leaf lies open over, and its sill.
    pub(crate) fn leaf_floors(&self) -> Vec<(Rect2, f64)> {
        (self.leaves().iter())
            .map(|leaf| (leaf.lies, leaf.sill))
            .collect()
    }

    pub fn add_leaf(&mut self, leaf: Leaf) {
        self.leaves.push(leaf);
    }

    pub fn inside(&self, point: Vec3) -> bool {
        self.indoors.as_ref().is_some_and(|indoors| indoors(point))
    }

    /// By the room's middle, a metre over its floor.
    pub(crate) fn inside_room(&self, room: &sim::ship_room::ShipRoom) -> bool {
        let middle = room.area.get_center();
        self.inside(crate::axes::point_of(
            middle.x,
            room.floor_height + 1.0,
            middle.y,
        ))
    }

    pub fn counts(&self) -> &BTreeMap<Cow<'static, str>, usize> {
        &self.counts
    }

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

    pub fn told(&self) -> String {
        let mut told = String::from("models: ");
        for (part, count) in &self.counts {
            told.push_str(&format!("{count} {part}, "));
        }
        told.push_str(&format!("{} placements", self.placements.len()));
        told
    }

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

    pub fn add(&mut self, part: impl Into<Cow<'static, str>>, place: Mat4, inside: bool) {
        self.place(part.into(), place, inside, Coats::default(), None);
    }

    /// `room`: numbered in ShipLayout.rooms.
    pub(crate) fn add_in_room(
        &mut self,
        part: impl Into<Cow<'static, str>>,
        place: Mat4,
        room: usize,
    ) {
        let inside = self.inside_room(&self.layout.rooms[room]);
        self.add(part, place, inside);
    }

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
        let part = crate::pictures::hung(self.kit, part, place.w_axis.truncate());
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
            loose: None,
            made_fast: None,
            bay: None,
        });
        true
    }

    pub(crate) fn add_bay(&mut self, part: &'static str, place: Mat4, inside: bool, bay: usize) {
        if self.place(part.into(), place, inside, Coats::default(), None) {
            if let Some(placed) = self.placements.last_mut() {
                placed.bay = Some(bay as u32);
            }
        }
    }

    pub(crate) fn add_made_fast(
        &mut self,
        part: &'static str,
        place: Mat4,
        to: MadeFast,
        coats: Coats,
    ) {
        if self.place(part.into(), place, false, coats, None) {
            if let Some(placed) = self.placements.last_mut() {
                placed.made_fast = Some(to);
            }
        }
    }

    pub(crate) fn add_loose(
        &mut self,
        part: impl Into<Cow<'static, str>>,
        place: Mat4,
        inside: bool,
        coats: Coats,
        loose: usize,
    ) {
        if self.place(part.into(), place, inside, coats, None) {
            if let Some(placed) = self.placements.last_mut() {
                placed.loose = Some(loose as u32);
            }
        }
    }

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

    /// What dressing them on workers must leave as it was (FittingsTests).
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
        for Leaf { lies, .. } in &self.leaves {
            double(hash, lies.position.x);
            double(hash, lies.position.y);
            double(hash, lies.size.x);
            double(hash, lies.size.y);
        }
        for leaf in &self.leaves {
            double(hash, leaf.sill);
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

/// `baked` is 0 to 1 across the model's baked picture (top-left for none); tangent w is hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub point: Vec3,
    pub normal: Vec3,
    pub tangent: Vec4,
    pub place: Vec2,
    pub baked: Vec2,
}

/// `under` and `over` are NaN for no cut.
#[derive(Clone, Copy)]
pub struct Stretch<'a> {
    pub place: Mat4,
    pub under: f32,
    pub over: f32,
    pub fit: Option<&'a dyn Fn(Vec3) -> Vec3>,
}

impl Stretch<'_> {
    pub fn at(place: Mat4) -> Self {
        Stretch {
            place,
            under: f32::NAN,
            over: f32::NAN,
            fit: None,
        }
    }
}

/// A piece as modelled: `laid` its places on its paint (glTF's, down the picture), `baked` or none.
#[derive(Clone, Copy)]
pub struct Faces<'a> {
    pub points: &'a [Vec3],
    pub normals: &'a [Vec3],
    pub laid: &'a [Vec2],
    pub baked: &'a [Vec2],
    pub corners: &'a [u32],
}

/// How a triangle's paint runs along its part: `u` across the picture, `v` down it, a unit each.
fn runs(points: [Vec3; 3], laid: [Vec2; 3]) -> Option<(Vec3, Vec3)> {
    let (p, q) = (points[1] - points[0], points[2] - points[0]);
    let (s, t) = (laid[1] - laid[0], laid[2] - laid[0]);
    let area = s.x * t.y - t.x * s.y;
    if area.abs() < 1e-10 {
        return None;
    }
    let u = (p * t.y - q * s.y) / area;
    let v = (q * s.x - p * t.x) / area;
    (u.length_squared() > 0.0 && v.length_squared() > 0.0).then_some((u, v))
}

/// The size along the axis a run goes by, the one its face looks along left out.
fn stretch_along(run: Vec3, looks: usize, scale: Vec3) -> f32 {
    let mut along = run.abs();
    along[looks] = -1.0;
    scale[along.max_position()]
}

/// Its paint kept as modelled, a metre to a unit at its size; gives the triangles appended.
pub fn stretched(
    faces: Faces,
    stretch: Stretch,
    into: &mut Vec<Corner>,
    triangles: &mut Vec<u32>,
) -> usize {
    let Faces {
        points,
        normals,
        laid,
        baked,
        corners,
    } = faces;
    let Stretch {
        place,
        under,
        over,
        fit,
    } = stretch;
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
        let whole = [points[a], points[b], points[c]];
        let looks = (whole[1] - whole[0]).cross(whole[2] - whole[0]).abs();
        let axis = if looks.x >= looks.y && looks.x >= looks.z {
            0
        } else if looks.y >= looks.z {
            1
        } else {
            2
        };
        let (u, v) = runs(whole, [laid[a], laid[b], laid[c]]).unwrap_or_else(|| {
            let u = if axis == 0 { Vec3::Z } else { Vec3::X };
            let v = if axis == 1 { Vec3::Z } else { Vec3::Y };
            (u, v)
        });
        let size = Vec2::new(stretch_along(u, axis, scale), stretch_along(v, axis, scale));
        let tangent = place.transform_vector3(u).normalize();
        // A relief's green is up its picture, against v (the exporter's hand).
        let other = -place.transform_vector3(v).normalize();
        face.clear();
        for turn in 0..3 {
            let corner = if turn == 0 {
                a
            } else if (turn == 1) == mirrored {
                c
            } else {
                b
            };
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
                place: laid[corner] * size,
                baked: baked.get(corner).copied().unwrap_or(Vec2::ZERO),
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

/// Unity's `Fittings.Cut`: `way` 1 keeps what is over `height`, -1 under; `spare` is scratch.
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
                baked: from.baked.lerp(to.baked, share),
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
        let port = cross(crate::axes::BOW, Vec3::Y);
        assert_eq!(port, -crate::axes::STARBOARD);
    }

    #[test]
    fn a_stretched_face_is_laid_out_in_metres_and_cut() {
        // A unit square facing +Z, drawn 3 m wide and 2 m high, and cut over 1.5 m.
        let points = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let normals = [Vec3::Z; 4];
        let baked = points.map(|p| Vec2::new(0.5 + 0.25 * p.x, 0.75 - 0.25 * p.y));
        let corners = [0, 1, 2, 0, 2, 3];
        let place = Mat4::from_scale(Vec3::new(3.0, 2.0, 1.0));
        let mut into = Vec::new();
        let mut triangles = Vec::new();
        let laid = points.map(|p| Vec2::new(p.x, 1.0 - p.y));
        let drawn = stretched(
            Faces {
                points: &points,
                normals: &normals,
                laid: &laid,
                baked: &baked,
                corners: &corners,
            },
            Stretch {
                place,
                under: f32::NAN,
                over: 1.5,
                fit: None,
            },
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
            assert!((corner.place.y - (2.0 - corner.point.y)).abs() < 1e-5);
            assert_eq!(corner.tangent, Vec4::X + Vec4::W, "green up the picture");
            assert_eq!(corner.normal, Vec3::Z);
            let on_model = Vec2::new(corner.point.x / 3.0, corner.point.y / 2.0);
            let there = Vec2::new(0.5 + 0.25 * on_model.x, 0.75 - 0.25 * on_model.y);
            assert!((corner.baked - there).length() < 1e-5, "{corner:?}");
        }
        assert!(into.iter().any(|c| (c.point.y - 1.5).abs() < 1e-5));

        let mut mirrored = Vec::new();
        let mut wound = Vec::new();
        stretched(
            Faces {
                points: &points,
                normals: &normals,
                laid: &laid,
                baked: &[],
                corners: &corners[..3],
            },
            Stretch::at(Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0))),
            &mut mirrored,
            &mut wound,
        );
        assert_eq!(mirrored[1].point, Vec3::new(-1.0, 1.0, 0.0), "c before b");
        assert!(mirrored.iter().all(|c| c.baked == Vec2::ZERO), "none given");

        // A rail's grain lies along it: turned a quarter on its paint, it stays so stretched.
        let along = points.map(|p| Vec2::new(p.y, p.x));
        let mut railed = Vec::new();
        stretched(
            Faces {
                points: &points,
                normals: &normals,
                laid: &along,
                baked: &[],
                corners: &corners,
            },
            Stretch::at(place),
            &mut railed,
            &mut wound,
        );
        assert!(railed
            .iter()
            .all(|c| c.place == Vec2::new(c.point.y, c.point.x)));
    }
}
