//! Her doors, from her layout alone (Unity's `DoorFittings`). A doorway is what her data has as
//! one — a gap a body walks through between two walls of one line, from the floor to the wall
//! over it (`doorways`); a gap with no wall over it is a passage, not a door —, and it is
//! dressed as what it leads to: a watertight door's in a heavy riveted frame, its leaf
//! StructureView's to slide; a steel weathertight door's where it opens on the weather or on
//! her working spaces; a panelled wooden door's between rooms people live in. A frame is laid
//! on both faces of the wall from short pieces to the doorway's own width and height; a leaf
//! is its model scaled a little to them and stands open, back against the wall, where the
//! layout leaves it wall to lie on and nothing in its way — over a window only where there is
//! no wall clear of one, and that window's frame is then left off the face (PortFittings) —:
//! her doors are doorways in the sim, open and never shut, but the watertight ones. Nothing
//! here closes or widens a way: the frame stands on the wall round the gap, and the leaf where
//! no body's centre can come. The sizes are the models' (tools/models/doors.py).
//!
//! A leaf lying open is hung on its pins (`hinge`, `Placement::hinge`): as she lists toward the
//! room it lies in, or lurches, it swings off the wall it lies on — no further than SWING_OFF,
//! clear of where a body's centre comes — and knocks back against it as she comes back. Only
//! those: a watertight door's leaf, which the match shuts, slides as the pose says.
//!
//! **Client glue.** `slide` gives a watertight leaf's place as a matrix in her ship space; the
//! client sets its node's transform from it. A leaf's placement carries its hinge; the client
//! draws it turned about it (`hinge_swing`).

use crate::axes;
use crate::fittings::{stand, stand_scaled, Coats, Fittings};
use crate::hinge_swing::{self, Hinge};
use crate::paint::Finish;
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;

pub const SLIDING: &str = "wt_leaf";

/// The doorway the models were made for, which a leaf is scaled from.
pub const WIDE: f32 = 1.1;
pub const HIGH: f32 = 2.1;

/// A steel leaf's hinge pin: how far proud of the wall and outside the jamb; a wooden leaf's:
/// how far proud.
pub const PIN_OUT: f32 = 0.085;
pub const PIN_ASIDE: f32 = 0.045;
pub const WOOD_PIN_OUT: f32 = 0.012;

/// How long a piece of the steel frame's run is, how far its corner piece reaches along each
/// leg, and how wide its band is.
pub const BAR: f32 = 0.15;
pub const CORNER: f32 = 0.26;
pub const BAND: f32 = 0.06;

/// How far a leaf stands open, in degrees, and how far off the wall its far edge then comes at the most.
pub const OPEN_DEG: f32 = 176.0;
pub const LEAF_OFF: f64 = 0.2;

/// How far off its wall a leaf's far edge comes at the most as it swings with her (`hinge`):
/// short of where a body's centre comes (the rules' body radius, 0.4).
pub const SWING_OFF: f64 = 0.3;

/// A wall is a box no thicker than this, a doorway a gap in it between these widths and at least so high.
pub const WALL_THICK: f64 = 0.3;
pub const NARROWEST: f64 = 0.55;
pub const WIDEST: f64 = 1.6;
pub const LOWEST: f64 = 1.7;

/// The highest door: a doorway higher has a board over its door.
pub const TALLEST: f64 = 2.2;

const NEAR: f64 = 0.011;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    Watertight,
    #[default]
    Steel,
    Wood,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doorway {
    /// Whether its wall runs along the sim's x, the doorway flat across z; else along z.
    pub along_x: bool,
    /// Its two jambs along the wall, the wall's two faces across it, its sill and its head.
    pub from: f64,
    pub to: f64,
    pub low: f64,
    pub high: f64,
    pub sill: f64,
    pub head: f64,
    /// How far the wall runs unbroken before its first jamb and after its second.
    pub before: f64,
    pub after: f64,
    pub kind: Kind,
}

impl Doorway {
    pub fn width(&self) -> f64 {
        self.to - self.from
    }

    /// A point of ship space on the wall's line: so far along it, so far across, so high.
    pub fn point(&self, along: f64, across: f64, height: f64) -> Vec3 {
        if self.along_x {
            Vec3::new(along, height, across)
        } else {
            Vec3::new(across, height, along)
        }
    }
}

/// Every doorway of a layout, each with the kind of door it is dressed as.
pub fn doorways(layout: &ShipLayout) -> Vec<Doorway> {
    let mut found = Vec::new();
    let cells = layout.structure.clone().map(CellMap::new);
    let walls: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|b| b.shape == BlockerShape::Box && b.area.size.x.min(b.area.size.y) <= WALL_THICK)
        .collect();

    // The walls by the line they stand on, so a wall's fellows are looked for among those of
    // its line alone: a large ship has thousands of walls.
    let lines = Lines::new(&walls);
    for (first_index, first) in walls.iter().enumerate() {
        if first.top - first.bottom < LOWEST {
            continue;
        }
        for along_x in [true, false] {
            if thick(first, along_x) > WALL_THICK {
                continue;
            }
            let fellows = lines.of(&walls, first, along_x);
            let mut second: Option<&ShipBlocker> = None;
            for &(index, other) in &fellows {
                // The next wall of the same line standing on the same floor.
                if index == first_index
                    || other.top - other.bottom < LOWEST
                    || !same_line(first, other, along_x)
                    || (other.bottom - first.bottom).abs() > NEAR
                    || start(other, along_x) < end(first, along_x) - NEAR
                {
                    continue;
                }
                if second.is_none_or(|s| start(other, along_x) < start(s, along_x)) {
                    second = Some(other);
                }
            }
            let Some(second) = second else {
                continue;
            };
            let from = end(first, along_x);
            let to = start(second, along_x);
            if to - from < NARROWEST || to - from > WIDEST {
                continue;
            }
            let mut doorway = Doorway {
                along_x,
                from,
                to,
                low: if along_x {
                    first.area.position.y
                } else {
                    first.area.position.x
                },
                high: if along_x {
                    first.area.end().y
                } else {
                    first.area.end().x
                },
                sill: first.bottom,
                head: 0.0,
                before: from - start(first, along_x),
                after: end(second, along_x) - to,
                kind: Kind::Steel,
            };
            let middle = (from + to) * 0.5;
            let across = (doorway.low + doorway.high) * 0.5;
            let centre = doorway.point(middle, across, doorway.sill);
            if !floored(layout, Vec2::new(centre.x, centre.z), doorway.sill) {
                continue;
            }

            // Its head: the wall over the gap. A gap open to the deckhead is a passage.
            let mut head = f64::INFINITY;
            for &(_, over) in &fellows {
                if same_line(first, over, along_x)
                    && over.bottom >= doorway.sill + LOWEST
                    && start(over, along_x) < to - NEAR
                    && end(over, along_x) > from + NEAR
                {
                    head = head.min(over.bottom);
                }
            }
            doorway.head = head;
            if head.is_infinite() || head - doorway.sill < LOWEST {
                continue;
            }
            doorway.kind = kind_of(layout, cells.as_ref(), &doorway);
            found.push(doorway);
        }
    }
    found
}

/// Her doorways and their leaves laid out before any is set down (`lay`): every doorway of her
/// layout (`doorways`), the face and the jamb each leaf lies open against where its doorway has
/// one, and where every leaf lies, in that order — what `dress_run` sets down, a run of doorways
/// at a time on workers side by side (ShipFittings), and what PortFittings and her rooms'
/// fittings keep clear of (Fittings::leaves), given them before they are dressed.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub doorways: Vec<Doorway>,
    /// Each doorway's leaf: the face it lies against (0 its low face, 1 its high), and whether
    /// at its From jamb; -1 for no leaf.
    pub faces: Vec<i32>,
    pub at_from: Vec<bool>,
    /// Where each leaf lies open, a rectangle of her plan, and the height of its sill, in her
    /// doorways' order.
    pub leaves: Vec<Rect2>,
    pub leaves_at: Vec<f64>,
}

/// Her doorways laid out, each leaf on the first face and the first jamb with the wall to carry
/// it and clear of every leaf laid before it, in her doorways' order: None where the kit has no
/// frames, and nothing is dressed.
pub fn lay(fittings: &Fittings) -> Option<Laid> {
    let layout = fittings.layout();
    let kit = fittings.kit();
    if !kit.has("steel_frame_bar") || !kit.has("wood_frame_bar") {
        return None;
    }
    let doorways = doorways(layout);
    let count = doorways.len();
    let mut laid = Laid {
        doorways,
        faces: vec![-1; count],
        at_from: vec![false; count],
        ..Laid::default()
    };
    let standing = Standing::new(layout);
    for at in 0..count {
        if laid.doorways[at].kind != Kind::Watertight {
            lay_leaf(fittings, &mut laid, at, &standing);
        }
    }
    Some(laid)
}

/// Every doorway's frame, and its leaf where it has the wall to lie open on; where every leaf
/// lies kept (Fittings::leaves).
pub fn dress(fittings: &mut Fittings) {
    let Some(laid) = lay(fittings) else {
        return;
    };
    for (leaf, &at) in laid.leaves.iter().zip(&laid.leaves_at) {
        fittings.add_leaf(*leaf, at);
    }
    dress_run(fittings, &laid, 0, laid.doorways.len());
}

/// The doorways laid out (`lay`) from the first given up to the end given set down, in turn:
/// each one's frame, and its leaf where one was laid — but not where they lie
/// (Fittings::leaves), which whoever laid them out keeps.
pub fn dress_run(fittings: &mut Fittings, laid: &Laid, first: usize, end: usize) {
    for at in first..end {
        let doorway = &laid.doorways[at];
        let along = axes::point(doorway.point(1.0, 0.0, 0.0));
        let up = GVec3::Y;
        let width = doorway.width() as f32;
        let tall = doorway.head - doorway.sill;
        let door = tall.min(if tall > TALLEST { HIGH as f64 } else { TALLEST }) as f32;
        let over = tall as f32 - door;
        let thick = (doorway.high - doorway.low) as f32;
        for side in 0..2 {
            let face = if side == 0 { doorway.low } else { doorway.high };
            let outward = axes::point(doorway.point(0.0, if side == 0 { -1.0 } else { 1.0 }, 0.0));
            let from = axes::point(doorway.point(doorway.from, face, doorway.sill));
            let to = axes::point(doorway.point(doorway.to, face, doorway.sill));
            let inside = fittings.inside((from + to) * 0.5 + outward * 0.3 + up);
            if doorway.kind == Kind::Wood {
                wooden(fittings, from, to, along, outward, up, width, door, inside);
            } else {
                steel(
                    fittings,
                    [from, to, along, outward, up],
                    width,
                    door,
                    inside,
                    doorway.kind == Kind::Watertight,
                );
            }
            if side == 0 && doorway.kind == Kind::Wood {
                // The board that lines the doorway through the wall, and the one over the door.
                let sized = GVec3::new(1.0, thick, door);
                fittings.add(
                    "wood_lining",
                    stand_scaled(from, along, outward, up, sized),
                    inside,
                );
                fittings.add(
                    "wood_lining",
                    stand_scaled(to, -along, outward, up, sized),
                    inside,
                );
                fittings.add(
                    "wood_lining",
                    stand_scaled(
                        from + up * door,
                        -up,
                        outward,
                        along,
                        GVec3::new(1.0, thick, width),
                    ),
                    inside,
                );
            }
            if side == 0 && over > 0.02 {
                let painted = match doorway.kind {
                    Kind::Wood => None,
                    Kind::Watertight => Some(Finish::Iron),
                    Kind::Steel => Some(Finish::White),
                };
                fittings.add_coated(
                    "wood_transom",
                    stand_scaled(
                        from + up * door,
                        along,
                        outward,
                        up,
                        GVec3::new(width, thick / 0.07, over),
                    ),
                    inside,
                    Coats {
                        painted,
                        ..Coats::default()
                    },
                );
            }
        }
        if laid.faces[at] >= 0 {
            set_leaf(fittings, doorway, door, laid.faces[at], laid.at_from[at]);
        }
    }
}

/// Where a watertight door's sliding leaf is drawn as far shut as told: its leading edge so far
/// across its doorway from the jamb it slides from, the rest of it back in the wall
/// (DoorLeaves.Leaf's box is what of it shows), scaled to the doorway. Its place in her ship space.
pub fn slide(door: &ShipOpening, shut: f64) -> glam::Mat4 {
    let axis = door.facing();
    let along = if axis == 0 { 2 } else { 0 };
    let mut lead = door.centre;
    lead = lead.with(
        along,
        door.centre[along] - door.size[along] * 0.5 + door.size[along] * shut,
    );
    lead = lead.with(1, door.centre.y - door.size.y * 0.5);
    let runs = axes::point(Vec3::new(0.0, 0.0, 0.0).with(along, 1.0));
    // Unity's LookRotation(Cross(up, runs), up): the leaf's back (+z) that way, so it stands
    // out the other.
    let outward = -crate::fittings::cross(GVec3::Y, runs);
    let across = GVec3::Y.cross(outward);
    stand_scaled(
        axes::point(lead),
        across,
        outward,
        GVec3::Y,
        GVec3::new(
            door.size[along] as f32 / WIDE,
            1.0,
            door.size.y as f32 / HIGH,
        ),
    )
}

/// The steel frame: `ways` is from, to, along, outward and up.
fn steel(
    fittings: &mut Fittings,
    ways: [GVec3; 5],
    width: f32,
    door: f32,
    inside: bool,
    watertight: bool,
) {
    let [from, to, along, outward, up] = ways;
    let painted = Coats {
        painted: if watertight || inside {
            Some(Finish::Iron)
        } else {
            None
        },
        ..Coats::default()
    };
    let rounded = !watertight && width > 2.0 * CORNER + 0.05 && door > CORNER + 0.3;
    let run = if rounded { door - CORNER } else { door };
    let mut pieces = ((run / BAR).round() as i32).max(1);
    let jamb = GVec3::new(1.0, 1.0, run / pieces as f32 / BAR);
    for piece in 0..pieces {
        let rise = up * (run * piece as f32 / pieces as f32);
        fittings.add_coated(
            "steel_frame_bar",
            stand_scaled(from + rise, along, outward, up, jamb),
            inside,
            painted.clone(),
        );
        fittings.add_coated(
            "steel_frame_bar",
            stand_scaled(to + rise, -along, outward, up, jamb),
            inside,
            painted.clone(),
        );
    }
    let head = from + up * door;
    let reach = if rounded { CORNER } else { -BAND };
    if rounded {
        fittings.add_coated(
            "steel_frame_corner",
            stand(head, along, outward, up),
            inside,
            painted.clone(),
        );
        fittings.add_coated(
            "steel_frame_corner",
            stand(to + up * door, -along, outward, up),
            inside,
            painted.clone(),
        );
    }
    let span = width - 2.0 * reach;
    pieces = ((span / BAR).round() as i32).max(1);
    let lintel = GVec3::new(1.0, 1.0, span / pieces as f32 / BAR);
    for piece in 0..pieces {
        let at = head + along * (reach + span * piece as f32 / pieces as f32);
        fittings.add_coated(
            "steel_frame_bar",
            stand_scaled(at, -up, outward, along, lintel),
            inside,
            painted.clone(),
        );
    }
    fittings.add(
        "steel_sill",
        stand_scaled(from, along, outward, up, GVec3::new(width, 1.0, 1.0)),
        inside,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn wooden(
    fittings: &mut Fittings,
    from: GVec3,
    to: GVec3,
    along: GVec3,
    outward: GVec3,
    up: GVec3,
    width: f32,
    door: f32,
    inside: bool,
) {
    let tall = GVec3::new(1.0, 1.0, door);
    let head = up * door;
    fittings.add(
        "wood_frame_bar",
        stand_scaled(from, along, outward, up, tall),
        inside,
    );
    fittings.add(
        "wood_frame_bar",
        stand_scaled(to, -along, outward, up, tall),
        inside,
    );
    fittings.add(
        "wood_frame_block",
        stand(from + head, along, outward, up),
        inside,
    );
    fittings.add(
        "wood_frame_block",
        stand(to + head, -along, outward, up),
        inside,
    );
    fittings.add(
        "wood_frame_bar",
        stand_scaled(
            from + head,
            -up,
            outward,
            along,
            GVec3::new(1.0, 1.0, width),
        ),
        inside,
    );
    fittings.add(
        "wood_sill",
        stand_scaled(from, along, outward, up, GVec3::new(width, 1.0, 1.0)),
        inside,
    );
}

/// Where a doorway's leaf lies, open and back against the wall, laid out (`Laid`): on the first
/// face and the first jamb that have the wall to carry it, a floor under it and nothing where it
/// lies — no other wall, no stair, no window, no leaf laid before it. A steel door opens onto
/// the weather where it has any; none of them, and the doorway has no leaf.
fn lay_leaf(fittings: &Fittings, laid: &mut Laid, at: usize, standing: &Standing) {
    let doorway = laid.doorways[at].clone();
    let layout = fittings.layout();
    let wood = doorway.kind == Kind::Wood;
    let width = doorway.width();
    let off = if wood { 0.1 } else { LEAF_OFF };
    let mut sides = [0, 1];
    let probe = axes::point(doorway.point(
        (doorway.from + doorway.to) * 0.5,
        doorway.low - 0.3,
        doorway.sill + 1.0,
    ));
    if !wood && fittings.inside(probe) {
        sides = [1, 0];
    }
    for over_windows in [false, true] {
        for side in sides {
            let face = if side == 0 { doorway.low } else { doorway.high };
            let away = if side == 0 { -1.0 } else { 1.0 };
            for at_from in [true, false] {
                if (if at_from {
                    doorway.before
                } else {
                    doorway.after
                }) < width + 0.08
                {
                    continue;
                }
                let jamb = if at_from { doorway.from } else { doorway.to };
                let far = if at_from {
                    jamb - width - 0.1
                } else {
                    jamb + width + 0.1
                };
                let a = doorway.point(
                    jamb.min(far),
                    (face + away * 0.015).min(face + away * off),
                    0.0,
                );
                let b = doorway.point(
                    jamb.max(far),
                    (face + away * 0.015).max(face + away * off),
                    0.0,
                );
                let lies = Rect2::from_xywh(a.x, a.z, b.x - a.x, b.z - a.z);
                if !clear(
                    layout,
                    standing,
                    lies,
                    doorway.sill,
                    &laid.leaves,
                    &laid.leaves_at,
                    over_windows,
                ) {
                    continue;
                }
                laid.leaves.push(lies);
                laid.leaves_at.push(doorway.sill);
                laid.faces[at] = side;
                laid.at_from[at] = at_from;
                return;
            }
        }
    }
}

/// A doorway's leaf set down open where it was laid: against the face given, at the jamb given.
fn set_leaf(fittings: &mut Fittings, doorway: &Doorway, door: f32, side: i32, at_from: bool) {
    let wood = doorway.kind == Kind::Wood;
    let width = doorway.width();
    let face = if side == 0 { doorway.low } else { doorway.high };
    let away = if side == 0 { -1.0 } else { 1.0 };
    let jamb = if at_from { doorway.from } else { doorway.to };
    let along = axes::point(doorway.point(if at_from { 1.0 } else { -1.0 }, 0.0, 0.0));
    let outward = axes::point(doorway.point(0.0, away, 0.0));
    let corner = axes::point(doorway.point(jamb, face, doorway.sill));
    let scale = GVec3::new(width as f32 / WIDE, 1.0, door / HIGH);
    let pin = if wood {
        corner + outward * WOOD_PIN_OUT
    } else {
        corner - along * (PIN_ASIDE * scale.x) + outward * PIN_OUT
    };
    let swung = OPEN_DEG.to_radians();
    let across = along * swung.cos() + outward * swung.sin();
    let facing = outward * swung.cos() - along * swung.sin();
    let inside = fittings.inside(corner + outward * 0.3 + GVec3::Y);
    fittings.add_hinged(
        if wood { "wood_leaf" } else { "steel_leaf" },
        stand_scaled(pin, across, facing, GVec3::Y, scale),
        inside,
        Coats {
            painted: if wood || !inside {
                None
            } else {
                Some(Finish::Iron)
            },
            ..Coats::default()
        },
        hinge(pin, along, outward, width, wood),
    );
    if !wood {
        for height in [0.38f32, 1.72] {
            fittings.add(
                "steel_hinge",
                stand(
                    pin + GVec3::Y * (height * scale.z),
                    along,
                    outward,
                    GVec3::Y,
                ),
                inside,
            );
        }
    }
}

/// The hinge a leaf lying open swings on as she moves (`hinge_swing`): upright in her frame
/// through its pin, from against the wall it lies on (where it was set down) off it till its
/// far edge stands SWING_OFF off the wall. `along` is the way from its jamb into the doorway,
/// `outward` off the wall's face into the room it lies in.
pub fn hinge(pin: GVec3, along: GVec3, outward: GVec3, width: f64, wood: bool) -> Hinge {
    let swung = OPEN_DEG.to_radians();
    let across = along * swung.cos() + outward * swung.sin();
    let off_wall = along * swung.sin() - outward * swung.cos();
    let axis = across.cross(off_wall).normalize();
    let pin_out = if wood { WOOD_PIN_OUT } else { PIN_OUT };
    let reach = ((SWING_OFF - pin_out as f64) / width)
        .clamp(0.0, 1.0)
        .asin() as f32;
    let high = (reach - (std::f32::consts::PI - swung)).max(0.0);
    Hinge::leaf(
        pin,
        axis,
        across * width as f32,
        0.0,
        high,
        hinge_swing::DOOR,
    )
}

/// Whether a leaf may lie over a rectangle of a floor: floor under all of it, and nothing
/// standing in it — nor, unless told it may, a window behind it.
fn clear(
    layout: &ShipLayout,
    standing: &Standing,
    lies: Rect2,
    sill: f64,
    taken: &[Rect2],
    taken_at: &[f64],
    over_windows: bool,
) -> bool {
    let middle = lies.get_center();
    if !floored(layout, middle, sill)
        || !floored(layout, lies.position, sill)
        || !floored(layout, lies.end(), sill)
    {
        return false;
    }
    if standing.any(lies, sill) {
        return false;
    }
    for ramp in &layout.ramps {
        if ramp.area.intersects(lies, false)
            && ramp.start_height.min(ramp.end_height) < sill + 2.0
            && ramp.start_height.max(ramp.end_height) > sill - 0.05
        {
            return false;
        }
    }
    for index in 0..taken.len() {
        if (taken_at[index] - sill).abs() < 2.0 && taken[index].intersects(lies, false) {
            return false;
        }
    }
    if let Some(structure) = &layout.structure {
        if !over_windows {
            let wide = lies.grow(0.35);
            for opening in &structure.openings {
                if (opening.kind == OpeningKind::Window || opening.kind == OpeningKind::Porthole)
                    && opening.centre.y > sill
                    && opening.centre.y < sill + 2.2
                    && wide.has_point(Vec2::new(opening.centre.x, opening.centre.z))
                {
                    return false;
                }
            }
        }
    }
    true
}

/// Her blockers filed under every square of her plan their plans reach into, edges and all:
/// whether any stands where a leaf would lie (`clear`) is asked of those filed where it lies
/// alone (#312).
struct Standing<'a> {
    filed: HashMap<(i32, i32), Vec<(&'a ShipBlocker, Rect2)>>,
}

impl<'a> Standing<'a> {
    const SQUARE: f64 = 2.0;

    fn new(layout: &'a ShipLayout) -> Self {
        let mut filed: HashMap<(i32, i32), Vec<(&ShipBlocker, Rect2)>> = HashMap::new();
        for blocker in &layout.blockers {
            let stands = if blocker.shape == BlockerShape::Box {
                blocker.area
            } else {
                Rect2::from_xywh(
                    blocker.centre.x - blocker.radius,
                    blocker.centre.y - blocker.radius,
                    blocker.radius * 2.0,
                    blocker.radius * 2.0,
                )
            };
            let end = stands.end();
            for x in Self::key(stands.position.x)..=Self::key(end.x) {
                for z in Self::key(stands.position.y)..=Self::key(end.y) {
                    filed.entry((x, z)).or_default().push((blocker, stands));
                }
            }
        }
        Self { filed }
    }

    /// Whether a blocker standing from under a sill's height to over its foot stands in a
    /// rectangle of her plan.
    fn any(&self, lies: Rect2, sill: f64) -> bool {
        let end = lies.end();
        for x in Self::key(lies.position.x)..=Self::key(end.x) {
            for z in Self::key(lies.position.y)..=Self::key(end.y) {
                let Some(held) = self.filed.get(&(x, z)) else {
                    continue;
                };
                for (blocker, stands) in held {
                    if blocker.top <= sill + 0.1 || blocker.bottom >= sill + 2.0 {
                        continue;
                    }
                    if stands.intersects(lies, false) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn key(along: f64) -> i32 {
        (along / Self::SQUARE).floor() as i32
    }
}

fn kind_of(layout: &ShipLayout, cells: Option<&CellMap>, doorway: &Doorway) -> Kind {
    let middle = (doorway.from + doorway.to) * 0.5;
    let across = (doorway.low + doorway.high) * 0.5;
    let (Some(structure), Some(cells)) = (&layout.structure, cells) else {
        return Kind::Steel;
    };
    for opening in &structure.openings {
        if opening.kind == OpeningKind::WatertightDoor
            && opening
                .centre
                .distance_to(doorway.point(middle, across, opening.centre.y))
                < 0.3
            && opening.centre.y > doorway.sill
            && opening.centre.y < doorway.head
        {
            return Kind::Watertight;
        }
    }
    for side in [doorway.low - 0.3, doorway.high + 0.3] {
        let cell = cells.cell_at(doorway.point(middle, side, doorway.sill + 1.0));
        if cell == CellMap::NONE || structure.cells[cell as usize].kind != CellKind::Accommodation {
            return Kind::Steel;
        }
    }
    Kind::Wood
}

/// Whether a deck stands at a height under a point.
pub(crate) fn floored(layout: &ShipLayout, point: Vec2, height: f64) -> bool {
    layout
        .platforms
        .iter()
        .any(|p| (p.height - height).abs() < 0.05 && p.contains(point.x, point.y))
}

fn thick(wall: &ShipBlocker, along_x: bool) -> f64 {
    if along_x {
        wall.area.size.y
    } else {
        wall.area.size.x
    }
}

fn start(wall: &ShipBlocker, along_x: bool) -> f64 {
    if along_x {
        wall.area.position.x
    } else {
        wall.area.position.y
    }
}

fn end(wall: &ShipBlocker, along_x: bool) -> f64 {
    if along_x {
        wall.area.end().x
    } else {
        wall.area.end().y
    }
}

/// Walls sorted by the line they would stand on, along either axis: where across it their near
/// side is, in steps of NEAR. Two walls of one line (`same_line`) are within NEAR of each other
/// there, so a step of it or the next — and only those — holds every wall of a wall's line, in
/// the order the walls came.
struct Lines {
    by_step: [HashMap<i64, Vec<usize>>; 2],
}

impl Lines {
    fn new(walls: &[&ShipBlocker]) -> Self {
        let mut by_step: [HashMap<i64, Vec<usize>>; 2] = [HashMap::new(), HashMap::new()];
        for (index, wall) in walls.iter().enumerate() {
            for axis in 0..2 {
                by_step[axis]
                    .entry(Self::step(wall, axis == 0))
                    .or_default()
                    .push(index);
            }
        }
        Self { by_step }
    }

    /// The walls that may share a wall's line, along X or Z, in their order, with their indices.
    fn of<'w>(
        &self,
        walls: &[&'w ShipBlocker],
        wall: &ShipBlocker,
        along_x: bool,
    ) -> Vec<(usize, &'w ShipBlocker)> {
        let axis = if along_x { 0 } else { 1 };
        let step = Self::step(wall, along_x);
        let mut found = Vec::new();
        for near in step - 1..=step + 1 {
            if let Some(those) = self.by_step[axis].get(&near) {
                found.extend_from_slice(those);
            }
        }
        found.sort_unstable();
        found
            .into_iter()
            .filter(|&index| same_line(wall, walls[index], along_x))
            .map(|index| (index, walls[index]))
            .collect()
    }

    fn step(wall: &ShipBlocker, along_x: bool) -> i64 {
        ((if along_x {
            wall.area.position.y
        } else {
            wall.area.position.x
        }) / NEAR)
            .floor() as i64
    }
}

fn same_line(a: &ShipBlocker, b: &ShipBlocker, along_x: bool) -> bool {
    if along_x {
        (a.area.position.y - b.area.position.y).abs() < NEAR
            && (a.area.end().y - b.area.end().y).abs() < NEAR
    } else {
        (a.area.position.x - b.area.position.x).abs() < NEAR
            && (a.area.end().x - b.area.end().x).abs() < NEAR
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hinge_swing::{Swing, STEP};

    /// A wooden leaf 0.8 m wide hung at the origin, its doorway along +x from its jamb, lying
    /// open on a wall whose face is WOOD_PIN_OUT behind its pin, the room toward +z: the hinge,
    /// and its far edge as set down.
    fn leaf() -> (Hinge, GVec3) {
        let pin = GVec3::ZERO;
        let hinge = hinge(pin, GVec3::X, GVec3::Z, 0.8, true);
        let swung = OPEN_DEG.to_radians();
        let edge = pin + (GVec3::X * swung.cos() + GVec3::Z * swung.sin()) * 0.8;
        (hinge, edge)
    }

    fn off_wall(point: GVec3) -> f64 {
        point.z as f64 + WOOD_PIN_OUT as f64
    }

    #[test]
    fn a_leaf_swings_off_its_wall_no_further_than_it_may() {
        let (hinge, edge) = leaf();
        assert!(
            (hinge.axis.y.abs() - 1.0).abs() < 1e-5,
            "upright in her frame"
        );
        assert_eq!(hinge.low, 0.0, "it lies against its wall as set down");
        assert!(hinge.high > 0.1 && hinge.high < 0.5, "{}", hinge.high);
        let farthest = hinge.turned(hinge.high).transform_point3(edge);
        assert!(
            (off_wall(farthest) - SWING_OFF).abs() < 1e-3,
            "its far edge at the most SWING_OFF off: {}",
            off_wall(farthest)
        );
        assert!(off_wall(edge) < off_wall(farthest));
    }

    #[test]
    fn a_list_toward_the_room_swings_it_out_and_one_toward_the_wall_holds_it_there() {
        let (hinge, _) = leaf();
        let listed = |toward_room: f32| {
            let turn = glam::Quat::from_rotation_x(toward_room.to_radians());
            turn.inverse() * GVec3::NEG_Y * crate::flotsam::GRAVITY
        };
        assert!(listed(6.0).z > 0.0, "downhill toward the room");
        let mut swing = Swing::default();
        for _ in 0..(5.0 / STEP) as i32 {
            swing.step(&hinge, |_| listed(6.0));
        }
        assert_eq!(swing.angle, hinge.high, "out against its stop");
        for _ in 0..(5.0 / STEP) as i32 {
            swing.step(&hinge, |_| listed(-6.0));
        }
        assert_eq!(swing.angle, 0.0, "back against its wall");
        assert!(swing.still());
    }
}
