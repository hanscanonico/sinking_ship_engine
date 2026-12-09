//! A deck the schedule collapses, drawn to break as it lands (Unity's `DeckWreck`, the Godot
//! game's DeckWreck). Whole, it is a rim RIM wide round its edge — what stands on the walls
//! under it — and, inside, three shards split on jagged lines. Once it starts to fall the rim
//! is gone and the walls' tops show torn plank ends; as it lands the shards come apart: the
//! after one lies flat on the floor, tipped up to starboard, the two forward ones lie tipped up
//! onto it, with loose planks among them. Wherever it lands it lies within a plank of the floor
//! beneath, inside the room under it and clear of its walls, so a body walking there treads on
//! wreckage rather than through a deck (the rules have only the floor there now). Her decks
//! are drawn without beams under them (`ship_drawing::platform`), so the Godot game's beams and
//! the beam lying broken across the wreck are not; its fresh wood is a worn plank's paint
//! (`ShipPaint::Tread`). In her ship space, in the sim's axes until `axes` turns each point.
//!
//! Unity's `StructureView` hung each piece and posed it; its pure part — where a falling deck
//! is (`wrecked`) and the floor it lands on (`floor_beneath`) — is here beside it.
//!
//! **Client glue.** At load, for each deck `DrawnApart::collapses` names, make a `DeckWreck`
//! of its platform. One that does not `breaks` is drawn whole (`draw_rim` draws the deck). One
//! that does: build `draw_rim` as one node, `draw_shard(i)` for each of `outlines` as a node
//! each, `draw_loose` as one, all under the deck's node, and `draw_torn` as a node hung on her
//! (on the piece the deck's middle lies along). Each frame, with the share `fallen` (0…1) of
//! the way down the collapse has come, set the deck's node to `wrecked(platform,
//! floor_beneath(layout, platform), fallen)`; hide the rim and show the torn ends once it has
//! started; set each shard's node to the identity lerped toward `rests[i]` by `apart(fallen)`;
//! show the loose planks once it is down.

use crate::axes;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::ship_drawing;
use sim::basis::Basis;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::sim_math::SimMath;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// The rim over the walls; how far the shards keep in along x from the after wall and from the
/// forward one, and how far apart they draw along z.
pub const RIM: f64 = 0.2;
pub(crate) const SLIDE: Vec2 = Vec2::new(0.01, 0.15);
pub const GAP: f64 = 0.07;

/// The jagged breaks: a tooth every TOOTH along them, standing out up to JAGGED.
pub(crate) const TOOTH: f64 = 0.22;
pub(crate) const JAGGED: f64 = 0.07;

/// How far each shard tips up across the ship (after, forward port, forward starboard), and
/// how far the forward ones clear the after one as they ride up onto it.
pub(crate) const TIPS: Vec3 = Vec3::new(0.03, 0.015, 0.015);
pub(crate) const RIDE_CLEAR: f64 = 0.01;

/// Splinters off a break: one every SPLINTER apart or so, up to SPLINTER_REACH out; a torn end
/// on a wall's top droops up to DROOP.
pub(crate) const SPLINTER: f64 = 0.22;
pub(crate) const SPLINTER_REACH: f64 = 0.18;
pub(crate) const DROOP: f64 = 0.25;

/// How far into the fall (0…1) the shards begin to come apart.
pub const BREAK_AT: f64 = 0.5;

/// How deep a deck is drawn: its planks and the plating under them.
pub const PLANK: f64 = ship_drawing::DECK_THICKNESS as f64;

/// StructureView's: a fallen deck comes to rest this far above the floor beneath it, and tips
/// by up to this much (radians) about her length on its way down.
pub(crate) const WRECK_LIFT: f64 = 0.18;
pub(crate) const WRECK_TILT: f64 = 0.25;

pub struct DeckWreck {
    platform: ShipPlatform,
    inner: Rect2,
    /// Its shards' outlines in her ship plane: after, forward port, forward starboard.
    pub outlines: Vec<Vec<Vec2>>,
    break_lines: Vec<Vec<Vec<Vec2>>>,
    /// Where each shard comes to rest, in the falling deck's frame (`wrecked`).
    pub rests: Vec<Transform3D>,
    middles: Vec<Vec2>,
    /// Whether it is big enough to break up; too small, it falls whole.
    pub breaks: bool,
}

impl DeckWreck {
    pub fn new(platform: &ShipPlatform) -> DeckWreck {
        let area = platform.area;
        let left = area.position.x + RIM;
        let right = area.end().x - RIM;
        let top = area.position.y + RIM + GAP;
        let bottom = area.end().y - RIM - GAP;
        let mut wreck = DeckWreck {
            platform: platform.clone(),
            inner: Rect2::from_xywh(left, top, right - left, bottom - top),
            outlines: Vec::new(),
            break_lines: Vec::new(),
            rests: Vec::new(),
            middles: Vec::new(),
            breaks: right - left > 0.0 && bottom - top > 0.0,
        };
        if !wreck.breaks {
            return wreck;
        }

        let across = across(wreck.inner);
        let junction = across.len() / 2;
        let along = along(wreck.inner, across[junction]);
        let mut after = vec![Vec2::new(left, top)];
        after.extend(across.iter().copied());
        after.push(Vec2::new(left, bottom));
        let mut port = vec![across[0], Vec2::new(right, top)];
        port.extend(along.iter().rev().copied());
        for index in (1..junction).rev() {
            port.push(across[index]);
        }

        let mut starboard = along.clone();
        starboard.push(Vec2::new(right, bottom));
        for index in (junction + 1..across.len()).rev() {
            starboard.push(across[index]);
        }

        let reach = across
            .iter()
            .fold(f64::NEG_INFINITY, |reach, p| reach.max(p.x));
        wreck.outlines = vec![after, port, starboard];
        for index in 0..wreck.outlines.len() {
            let outline = wreck.outlines[index].clone();
            let rest = wreck.rest(index, &outline, reach + SLIDE.x);
            wreck.rests.push(rest);
            wreck.break_lines.push(if index == 0 {
                vec![across.clone()]
            } else {
                vec![across.clone(), along.clone()]
            });
        }

        wreck
    }

    /// How far apart (0…1) the shards have come by a share of the way down.
    pub fn apart(fallen: f64) -> f64 {
        let share = SimMath::clamp((fallen - BREAK_AT) / (1.0 - BREAK_AT), 0.0, 1.0);
        share * share * (3.0 - (2.0 * share))
    }

    /// The rim, as four strips round the shards: planks over the plating, as a deck is drawn.
    pub fn draw_rim(&self, mesh: &mut MeshBuilder) {
        let area = self.platform.area;
        if !self.breaks {
            ship_drawing::platform(mesh, &self.platform);
            return;
        }

        let inner = self.inner;
        let strips = [
            Rect2::from_xywh(
                area.position.x,
                area.position.y,
                area.size.x,
                inner.position.y - area.position.y,
            ),
            Rect2::from_xywh(
                area.position.x,
                inner.end().y,
                area.size.x,
                area.end().y - inner.end().y,
            ),
            Rect2::from_xywh(
                area.position.x,
                inner.position.y,
                inner.position.x - area.position.x,
                inner.size.y,
            ),
            Rect2::from_xywh(
                inner.end().x,
                inner.position.y,
                area.end().x - inner.end().x,
                inner.size.y,
            ),
        ];
        for strip in strips {
            mesh.box_topped(
                ShipPaint::Ceiling.index(),
                ShipPaint::Deck.index(),
                axes::point_of(
                    strip.position.x,
                    self.platform.height - PLANK,
                    strip.position.y,
                ),
                axes::point_of(strip.end().x, self.platform.height, strip.end().y),
            );
        }
    }

    /// One shard: planks on top, the plating under, its edges plating but those on its breaks —
    /// fresh wood —, and the splinters standing out of those, which lie inside the shard beside
    /// it till they come apart.
    pub fn draw_shard(&self, mesh: &mut MeshBuilder, index: usize) {
        let outline = &self.outlines[index];
        let top = self.platform.height;
        let under = top - PLANK;
        for (a, b, c) in triangulate(outline) {
            mesh.triangle(
                ShipPaint::Deck.index(),
                corner(outline[a], top),
                corner(outline[b], top),
                corner(outline[c], top),
                glam::Vec3::Y,
            );
            mesh.triangle(
                ShipPaint::Ceiling.index(),
                corner(outline[a], under),
                corner(outline[b], under),
                corner(outline[c], under),
                glam::Vec3::NEG_Y,
            );
        }

        let middle = middle(outline);
        for edge in 0..outline.len() {
            let a = outline[edge];
            let b = outline[(edge + 1) % outline.len()];
            let mut normal = Vec2::new(b.y - a.y, a.x - b.x);
            if normal.dot(a - middle) < 0.0 {
                normal = normal * -1.0;
            }

            let paint = if on_breaks(a, b, &self.break_lines[index]) {
                ShipPaint::Tread
            } else {
                ShipPaint::Ceiling
            };
            mesh.quad(
                paint.index(),
                corner(a, under),
                corner(b, under),
                corner(b, top),
                corner(a, top),
                axes::point(Vec3::new(normal.x, 0.0, normal.y)),
            );
        }

        self.splinters(mesh, index);
    }

    /// Loose planks lying on the shards as they come to rest.
    pub fn draw_loose(&self, mesh: &mut MeshBuilder) {
        let top = self.platform.height;
        let turns = [0.5, -0.9, 1.9];
        let offsets = [
            Vec2::new(0.25, 0.45),
            Vec2::new(0.1, -0.1),
            Vec2::new(0.1, 0.15),
        ];
        for index in 0..self.rests.len() {
            let at = self.middles[index] + offsets[index];
            let place = Transform3D::new(
                Basis::from_axis_angle(Vec3::UP, turns[index]),
                Vec3::new(at.x, top + 0.02, at.y),
            );
            let size = Vec3::new(0.14, 0.04, 0.7 + (0.15 * index as f64));
            let paint = if index == 1 {
                ShipPaint::Tread
            } else {
                ShipPaint::Deck
            };
            turned(mesh, self.rests[index] * place, size, paint);
        }
    }

    /// Torn plank ends round the walls' tops the deck tore away from, jutting in over the room,
    /// uneven — all under the deck's height, which the rules no longer have.
    pub fn draw_torn(&self, mesh: &mut MeshBuilder) {
        let area = self.platform.area;
        let edge = area.grow(-RIM);
        let anywhere = area.grow(RIM);
        let under = self.platform.height - PLANK;
        let mut count = 0;
        for side in 0..4 {
            let length = if side % 2 == 0 {
                edge.size.x
            } else {
                edge.size.y
            };
            let mut at = 0.06;
            while at < length - 0.06 {
                count += 1;
                let reach = 0.03 + (0.25 * jag(count + 31).abs());
                let (point, inward) = match side {
                    1 => (
                        Vec2::new(edge.end().x, edge.position.y + at),
                        Vec2::new(-1.0, 0.0),
                    ),
                    2 => (
                        Vec2::new(edge.position.x + at, edge.end().y),
                        Vec2::new(0.0, -1.0),
                    ),
                    3 => (
                        Vec2::new(edge.position.x, edge.position.y + at),
                        Vec2::new(1.0, 0.0),
                    ),
                    _ => (
                        Vec2::new(edge.position.x + at, edge.position.y),
                        Vec2::new(0.0, 1.0),
                    ),
                };
                let into = Vec3::new(inward.x, 0.0, inward.y);
                let root = Vec3::new(point.x, under + 0.015, point.y) - (into * (RIM * 0.6));
                let paint = if count % 3 != 0 {
                    ShipPaint::Deck
                } else {
                    ShipPaint::Tread
                };
                jut(
                    mesh,
                    root,
                    into,
                    reach + (RIM * 0.6),
                    count,
                    paint,
                    DROOP,
                    anywhere,
                    0.12,
                );
                // C#'s for-loop step, taken with the count as it now stands.
                at += 0.28 + (0.3 * jag(count + 5).abs());
            }
        }
    }

    /// Splinters standing out of a shard's edges along its breaks: thin fresh plank ends,
    /// uneven, in the planking's depth, none reaching out of where the shards lie.
    fn splinters(&self, mesh: &mut MeshBuilder, index: usize) {
        let outline = &self.outlines[index];
        let within = Rect2::from_xywh(
            self.inner.position.x + 0.01,
            self.inner.position.y + GAP,
            self.inner.size.x - 0.07,
            self.inner.size.y - (2.0 * GAP),
        );
        let middle = middle(outline);
        let mut count = 0;
        for edge in 0..outline.len() {
            let a = outline[edge];
            let b = outline[(edge + 1) % outline.len()];
            if !on_breaks(a, b, &self.break_lines[index]) {
                continue;
            }

            let length = a.distance_to(b);
            let along = (b - a) / length;
            let mut out = along.orthogonal();
            if out.dot(a - middle) < 0.0 {
                out = out * -1.0;
            }

            let mut at = SPLINTER * 0.5 * jag(edge as i32).abs();
            while at < length {
                count += 1;
                let reach = SPLINTER_REACH * (0.3 + (0.7 * jag(count).abs()));
                let point = a + (along * at);
                let root = Vec3::new(point.x, self.platform.height - (PLANK * 0.5), point.y);

                // Drooping no lower than the planks' underside.
                let droop = ((PLANK - 0.03) * 0.5 / reach).min(1.0).asin();
                jut(
                    mesh,
                    root,
                    Vec3::new(out.x, 0.0, out.y),
                    reach,
                    count,
                    ShipPaint::Tread,
                    droop,
                    within,
                    0.03,
                );
                at += SPLINTER * (0.6 + (0.8 * jag(count + 13).abs()));
            }
        }
    }

    /// Where a shard (after, forward port, forward starboard) comes to rest in the falling
    /// deck's frame: the after one in from the after wall flat on the floor, tipped up to
    /// starboard; each forward one in from the forward wall and out from the other, tipped up
    /// toward its outer side and its after edge ridden up over the after one, whose forward
    /// edge stands at a reach.
    fn rest(&mut self, index: usize, outline: &[Vec2], reach: f64) -> Transform3D {
        let mut low = outline[0];
        let mut high = outline[0];
        for point in outline {
            low = Vec2::new(low.x.min(point.x), low.y.min(point.y));
            high = Vec2::new(high.x.max(point.x), high.y.max(point.y));
        }

        let size = high - low;
        let centre = (low + high) * 0.5;
        self.middles.push(centre);
        let landed = Vec3::DOWN * (WRECK_LIFT - PLANK);
        let bottom = self.platform.height - PLANK;
        if index == 0 {
            let hinge = Vec3::new(low.x, bottom, low.y);

            // About x a positive turn takes +z down: this one tips its starboard side up.
            let tip = Transform3D::new(
                Basis::from_axis_angle(Vec3::RIGHT, -TIPS.x / size.y),
                Vec3::ZERO,
            );
            return moved(landed + Vec3::new(SLIDE.x, 0.0, 0.0)) * about(hinge, tip);
        }

        let outward = if index == 1 { -1.0 } else { 1.0 };
        let inner = if index == 1 { high.y } else { low.y };
        let pivot = Vec3::new(centre.x, bottom, inner);
        let raise = if index == 1 { TIPS.y } else { TIPS.z };
        let roll = Transform3D::new(
            Basis::from_axis_angle(Vec3::RIGHT, -outward * raise / size.y),
            Vec3::ZERO,
        );
        let shifted = moved(Vec3::new(-SLIDE.y, 0.0, outward * (GAP - 0.01))) * about(pivot, roll);
        let forward = Vec3::new(high.x - SLIDE.y, bottom, centre.y);
        let clear = self.platform.height + TIPS.x + RIDE_CLEAR - bottom;
        let ride = (clear / (forward.x - reach).max(0.1)).atan();
        let lifted = Transform3D::new(Basis::from_axis_angle(Vec3::BACK, -ride), Vec3::ZERO);
        moved(landed) * about(forward, lifted) * shifted
    }
}

/// StructureView's: a deck as far (0…1) down as it has fallen, in her ship space: dropped,
/// faster as it goes, to WRECK_LIFT above the floor beneath it, tipping about its middle
/// along her length on the way and level again as it lands.
pub fn wrecked(platform: &ShipPlatform, floor_height: f64, fallen: f64) -> Transform3D {
    let middle = platform.area.get_center();
    let pivot = Vec3::new(middle.x, platform.height, middle.y);
    let drop = (platform.height - floor_height - WRECK_LIFT).max(0.0) * fallen * fallen;
    let tilt = Basis::from_axis_angle(
        Vec3::new(1.0, 0.0, 0.0),
        WRECK_TILT * (std::f64::consts::PI * fallen).sin(),
    );
    Transform3D::new(tilt, pivot - (tilt * pivot) - Vec3::new(0.0, drop, 0.0))
}

/// StructureView's: the height of the highest deck under a deck's middle and lower than it —
/// where it lands if it gives way — or its own height when none is.
pub fn floor_beneath(layout: &ShipLayout, platform: &ShipPlatform) -> f64 {
    let middle = platform.area.get_center();
    let mut beneath = f64::NEG_INFINITY;
    for other in &layout.platforms {
        if other.height < platform.height && other.contains(middle.x, middle.y) {
            beneath = beneath.max(other.height);
        }
    }

    if beneath == f64::NEG_INFINITY {
        platform.height
    } else {
        beneath
    }
}

/// A torn plank end from the middle of its root jutting so far along a way, so wide, turned
/// and drooping by up to so much by its count: under its root, never over it — and none whose
/// tip would stand out of an area of her ship plane.
#[allow(clippy::too_many_arguments)]
fn jut(
    mesh: &mut MeshBuilder,
    root: Vec3,
    outward: Vec3,
    reach: f64,
    count: i32,
    paint: ShipPaint,
    droop: f64,
    within: Rect2,
    width: f64,
) {
    let along = Basis::from_axis_angle(Vec3::UP, 0.3 * jag(count + 17)) * outward;
    let along = Basis::from_axis_angle(
        along.cross(Vec3::UP).normalized(),
        -droop * jag(count + 23).abs(),
    ) * along;
    let tip = root + (along * reach);
    if !within.has_point(Vec2::new(tip.x, tip.z)) {
        return;
    }

    let side = along.cross(Vec3::UP).normalized();
    let up = side.cross(along).normalized();
    let place = Transform3D::new(
        Basis::new(side, up, along).transposed(),
        root + (along * (reach * 0.5)),
    );
    let size = Vec3::new(width * (0.7 + (0.6 * jag(count + 2).abs())), 0.03, reach);
    turned(mesh, place, size, paint);
}

/// A box of a size along its own axes, placed in her ship space.
fn turned(mesh: &mut MeshBuilder, place: Transform3D, size: Vec3, paint: ShipPaint) {
    mesh.block(
        paint.index(),
        axes::point(place.origin),
        axes::point(place.basis.x() * (size.x * 0.5)),
        axes::point(place.basis.y() * (size.y * 0.5)),
        axes::point(place.basis.z() * (size.z * 0.5)),
    );
}

/// The break across the ship, from the inner area's port edge to its starboard through its
/// middle: jagged, a point every TOOTH.
fn across(inner: Rect2) -> Vec<Vec2> {
    let middle = inner.position.x + (inner.size.x * 0.5);
    let mut count = 2.max((inner.size.y / TOOTH).ceil() as i32);
    if count % 2 == 1 {
        count += 1;
    }

    (0..=count)
        .map(|index| {
            let jag = if index == 0 || index == count {
                0.0
            } else {
                jag(index) * JAGGED
            };
            Vec2::new(
                middle + jag,
                inner.position.y + (inner.size.y * index as f64 / count as f64),
            )
        })
        .collect()
}

/// The break along the ship forward of the one across, from a point on it to the inner area's
/// forward edge.
fn along(inner: Rect2, from: Vec2) -> Vec<Vec2> {
    let end = inner.position.x + inner.size.x;
    let count = 2.max(((end - from.x) / TOOTH).ceil() as i32);
    (0..=count)
        .map(|index| {
            let jag = if index == 0 || index == count {
                0.0
            } else {
                jag(index + 7) * JAGGED
            };
            Vec2::new(
                from.x + ((end - from.x) * index as f64 / count as f64),
                from.y + jag,
            )
        })
        .collect()
}

/// A fixed jag (-1…1) for a tooth: alternating, uneven.
pub(crate) fn jag(index: i32) -> f64 {
    let sign = if index % 2 == 0 { 1.0 } else { -1.0 };
    sign * (0.45 + (0.55 * crate::maths::unit(2, index as i64)))
}

fn moved(by: Vec3) -> Transform3D {
    Transform3D::new(Basis::IDENTITY, by)
}

/// A turn about a pivot.
fn about(pivot: Vec3, turn: Transform3D) -> Transform3D {
    moved(pivot) * turn * moved(pivot * -1.0)
}

fn corner(point: Vec2, height: f64) -> glam::Vec3 {
    axes::point_of(point.x, height, point.y)
}

fn middle(outline: &[Vec2]) -> Vec2 {
    let mut sum = Vec2::new(0.0, 0.0);
    for &point in outline {
        sum = sum + point;
    }

    sum / outline.len() as f64
}

/// Whether an edge lies on one of the breaks: both its ends are points of one.
fn on_breaks(a: Vec2, b: Vec2, breaks: &[Vec<Vec2>]) -> bool {
    breaks
        .iter()
        .any(|line| line.contains(&a) && line.contains(&b))
}

/// A simple polygon cut into triangles by its ears, as indices into it.
pub fn triangulate(outline: &[Vec2]) -> Vec<(usize, usize, usize)> {
    let mut triangles = Vec::new();
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut area = 0.0;
    for index in 0..outline.len() {
        area += outline[index].cross(outline[(index + 1) % outline.len()]);
    }

    let turn = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut guard = (outline.len() * outline.len()) as i64;
    while left.len() > 3 && {
        let going = guard > 0;
        guard -= 1;
        going
    } {
        let mut cut = false;
        for at in 0..left.len() {
            let a = left[(at + left.len() - 1) % left.len()];
            let b = left[at];
            let c = left[(at + 1) % left.len()];
            if (outline[b] - outline[a]).cross(outline[c] - outline[b]) * turn <= 1e-12 {
                continue;
            }

            let holds = left.iter().any(|&other| {
                other != a
                    && other != b
                    && other != c
                    && inside(outline[other], outline[a], outline[b], outline[c])
            });
            if holds {
                continue;
            }

            triangles.push((a, b, c));
            left.remove(at);
            cut = true;
            break;
        }

        if !cut {
            // Only points in line with their neighbours are left to cut: drop one.
            left.remove(0);
        }
    }

    if left.len() == 3 {
        triangles.push((left[0], left[1], left[2]));
    }

    triangles
}

fn inside(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let ab = (b - a).cross(point - a);
    let bc = (c - b).cross(point - b);
    let ca = (a - c).cross(point - c);
    (ab >= 0.0 && bc >= 0.0 && ca >= 0.0) || (ab <= 0.0 && bc <= 0.0 && ca <= 0.0)
}
