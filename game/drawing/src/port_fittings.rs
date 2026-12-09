//! Her portholes and her deckhouse windows, where her structure has one and nowhere else
//! (Unity's `PortFittings`): each opening of the kind is a rectangle of her data on a wall or on
//! her side, and it is dressed there — a porthole to the sea with a brass rim and a rigol on
//! her shell and the hinged brass port with its deadlight on the inside of her side; a window
//! with a brass frame on both faces of its wall. They are fittings on a surface: no hole is
//! cut, the pane is dark glass from outside her and the day from inside her where the open air
//! is on its other face (Finish::Daylight: the sky, or the sea under its face), and one with no
//! wall or shell behind it, or with a door's leaf lying open over it, is not drawn. The sizes
//! are the models' (tools/models/ports.py). Over every fitting of a pane the sinking can break
//! (`breaks`, Unity's `BrokenGlass.Breaks`), at its place, its broken look is set down apart
//! under the opening's name, for BrokenGlass to show; a pane seen from the open air with a
//! room behind it is set down again apart under its cell's key (`lit_key`, Unity's
//! `LitPanes.Key`), for LitPanes to light. `ports` is `house_trim::ports`. A house's face her
//! data sets no light in has a row of windows dressed the same (`house_trim::windows`, ADR
//! 0038).

use crate::axes;
use crate::fittings::{cross, stand_scaled, Coats, Fittings, Pane};
use crate::house_trim;
use crate::hull_shape::HullShape;
use crate::paint::Finish;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub use crate::house_trim::ports;

pub const OUTER: &str = "porthole_outer";
pub(crate) const INNER: &str = "porthole_inner";
pub const WINDOW: &str = "window_frame";

/// Each fitting's pane broken: set over it at its place (tools/models/ports.py).
pub(crate) const OUTER_BROKEN: &str = "porthole_outer_broken";
pub(crate) const INNER_BROKEN: &str = "porthole_inner_broken";
pub(crate) const WINDOW_BROKEN: &str = "window_broken";

/// The glass the porthole models have, and the window the frame was made for.
pub(crate) const GLASS: f32 = 0.32;
pub const WIDE: f32 = 0.55;
pub const HIGH: f32 = 0.60;

/// How far off its surface a fitting's back stands, so the two are never one face.
pub(crate) const PROUD: f32 = 0.003;

/// How far from an opening's plane the wall it is in may stand, and how thick it may be.
pub const REACH: f64 = 0.26;
pub(crate) const WALL_THICK: f64 = 0.3;
const STEP: f64 = 0.05;

/// How far proud of its dark pane a lit pane stands (Unity's `LitPanes.Proud`, C3's).
pub const LIT_PROUD: f32 = 0.002;

/// What a cell's lit panes are set down apart under (Unity's `LitPanes.Key`, C3's).
pub fn lit_key(cell: i32) -> String {
    format!("lit panes of cell {cell:04}")
}

/// Whether the sinking can break an opening's pane (Unity's `BrokenGlass.Breaks`).
pub fn breaks(opening: &ShipOpening) -> bool {
    crate::broken_glass::breaks(opening)
}

pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    let Some(structure) = layout.structure.clone() else {
        return;
    };
    if !fittings.kit().has(OUTER) || !fittings.kit().has(WINDOW) {
        return;
    }
    let survey = std::sync::Arc::clone(fittings.survey());
    let shell = survey.shell();
    let cells = CellMap::new(structure.clone());
    for opening in &structure.openings {
        let porthole = opening.kind == OpeningKind::Porthole;
        if !porthole && opening.kind != OpeningKind::Window {
            continue;
        }
        let axis = opening.facing();
        if axis != 0 && axis != 2 {
            continue;
        }
        let along_x = axis == 2;
        let each = if porthole {
            ports(opening)
        } else {
            vec![opening.clone()]
        };
        for port in &each {
            let wall = wall(layout, port, along_x);
            match &shell {
                Some(shell)
                    if porthole && along_x && port.joins.iter().any(|j| j == ShipOpening::SEA) =>
                {
                    on_her_side(fittings, shell, &cells, port, wall);
                }
                _ => {
                    if let Some(wall) = wall {
                        on_a_wall(fittings, &cells, port, wall, along_x, porthole);
                    }
                }
            }
        }
    }
    house_windows(fittings, &structure, &cells);
}

/// The windows of each house's face her data sets no light in (`house_trim::windows`, ADR
/// 0038), dressed as hers are.
fn house_windows(fittings: &mut Fittings, structure: &ShipStructure, cells: &CellMap) {
    let Some(indoors) = fittings.indoors() else {
        return;
    };
    let layout = fittings.layout();
    let lights = house_trim::PortLights::new(Some(structure));
    let mut made = Vec::new();
    for (index, wall) in layout.blockers.iter().enumerate() {
        for face in house_trim::faces(wall, Some(&*indoors)) {
            let lit = house_trim::ports_in(&face, &lights);
            for (count, along) in house_trim::windows(&face, &lit).into_iter().enumerate() {
                let name = format!("house window {index} {} {count}", face.side);
                made.push((
                    house_trim::window_opening(&face, along, name),
                    index,
                    face.along_x,
                ));
            }
        }
    }
    for (opening, index, along_x) in made {
        on_a_wall(
            fittings,
            cells,
            &opening,
            &layout.blockers[index],
            along_x,
            false,
        );
    }
}

/// A porthole through her side: its rim on her shell, turned as her plating lies there, and
/// the port inside.
fn on_her_side(
    fittings: &mut Fittings,
    shell: &HullShape,
    cells: &CellMap,
    opening: &ShipOpening,
    wall: Option<&ShipBlocker>,
) {
    let centre = opening.centre;
    let side = if centre.z >= 0.0 { 1 } else { -1 };
    let breadth = shell.breadth(centre.x, centre.y, side);
    if breadth.is_nan() {
        return;
    }

    // The way her plating looks there, from how her breadth changes along her and up her.
    let along = slope(
        shell.breadth(centre.x + STEP, centre.y, side),
        shell.breadth(centre.x - STEP, centre.y, side),
        breadth,
    );
    let upward = slope(
        shell.breadth(centre.x, centre.y + STEP, side),
        shell.breadth(centre.x, centre.y - STEP, side),
        breadth,
    );
    let outward = axes::point_of(-along, -upward, side as f64).normalize();
    let mut up = (GVec3::Y - outward * outward.dot(GVec3::Y)).normalize();
    let across = cross(outward, up);
    let on_shell = axes::point_of(centre.x, centre.y, side as f64 * breadth);
    let scale = opening.size.x.max(opening.size.y) as f32 / GLASS;
    let sized = GVec3::ONE * scale;
    let outer = stand_scaled(on_shell + outward * PROUD, across, outward, up, sized);
    fittings.add(OUTER, outer, false);
    broken(fittings, opening, OUTER_BROKEN, outer, false);

    // Inside: on the wall that lines her side there, where it stands clear of her plating; else
    // on her plating's own inside.
    let lined = wall.map_or(f64::INFINITY, |w| {
        w.area.position.y.abs().min(w.area.end().y.abs())
    });
    let mut inward = -outward;
    let mut within = on_shell;
    let inset = crate::ship_drawing::SHELL_INSET;
    if lined < breadth - inset as f64 {
        inward = axes::point_of(0.0, 0.0, -side as f64);
        up = GVec3::Y;
        within = axes::point_of(centre.x, centre.y, side as f64 * lined);
    } else if wall.is_some() {
        within = on_shell + inward * inset;
    }
    if fittings.kit().has(INNER) && fittings.inside(within + inward * 0.1) {
        let inner = stand_scaled(
            within + inward * PROUD,
            cross(inward, up),
            inward,
            up,
            sized,
        );
        fittings.add_coated(
            INNER,
            inner,
            true,
            Coats {
                glazed: Some(Finish::Daylight),
                ..Coats::default()
            },
        );
        fittings.daylit.push(Pane {
            at: within + inward * PROUD,
            inward,
            wide: GLASS * scale,
            high: GLASS * scale,
        });
        broken(fittings, opening, INNER_BROKEN, inner, true);
        lit(
            fittings,
            cells,
            OUTER,
            outer,
            outward,
            axes::to_sim(within + inward * 0.1),
        );
    }
}

/// A window, or a porthole, in a wall: on each face of it that no door's leaf lies over.
fn on_a_wall(
    fittings: &mut Fittings,
    cells: &CellMap,
    opening: &ShipOpening,
    wall: &ShipBlocker,
    along_x: bool,
    porthole: bool,
) {
    let wide = if along_x {
        opening.size.x
    } else {
        opening.size.z
    } as f32;
    let high = opening.size.y as f32;
    let indoors =
        [0, 1].map(|which| fittings.inside(axes::point(face(opening, wall, along_x, which, 0.2))));
    for which in 0..2 {
        let away = if which == 0 { -1.0 } else { 1.0 };
        let on = face(opening, wall, along_x, which, 0.0);
        let looks = if along_x {
            Vec3::new(0.0, 0.0, away)
        } else {
            Vec3::new(away, 0.0, 0.0)
        };
        let before = on + looks * 0.06;
        if behind(fittings, before) {
            continue;
        }
        let outward = axes::point(looks);
        let at = axes::point(on) + outward * PROUD;
        let across = cross(outward, GVec3::Y);
        let inside = indoors[which];

        // Seen from inside her with the open air on the wall's other face, the pane shows the day.
        let glazed = if inside && !indoors[1 - which] {
            Some(Finish::Daylight)
        } else {
            None
        };

        // Seen from the open air with a room inside her on the wall's other face, it glows as
        // that room is lit.
        let lamplit = !inside && indoors[1 - which];
        let room = face(opening, wall, along_x, 1 - which, 0.2);
        if glazed.is_some() {
            let glass = if porthole { wide.max(high) } else { 0.0 };
            fittings.daylit.push(Pane {
                at,
                inward: outward,
                wide: if porthole { glass } else { wide },
                high: if porthole { glass } else { high },
            });
        }
        let coats = Coats {
            glazed,
            ..Coats::default()
        };
        if !porthole {
            let frame = stand_scaled(
                at,
                across,
                outward,
                GVec3::Y,
                GVec3::new(wide / WIDE, 1.0, high / HIGH),
            );
            fittings.add_coated(WINDOW, frame, inside, coats);
            broken(fittings, opening, WINDOW_BROKEN, frame, inside);
            if lamplit {
                lit(fittings, cells, WINDOW, frame, outward, room);
            }
            continue;
        }
        let part = if inside && fittings.kit().has(INNER) {
            INNER
        } else {
            OUTER
        };
        let place = stand_scaled(
            at,
            across,
            outward,
            GVec3::Y,
            GVec3::ONE * (wide.max(high) / GLASS),
        );
        fittings.add_coated(part, place, inside, coats);
        broken(
            fittings,
            opening,
            if part == INNER {
                INNER_BROKEN
            } else {
                OUTER_BROKEN
            },
            place,
            inside,
        );
        if lamplit {
            lit(fittings, cells, part, place, outward, room);
        }
    }
}

/// The middle of an opening on one face of its wall (0 the lower, 1 the upper), or so far off
/// that face out of the wall.
fn face(opening: &ShipOpening, wall: &ShipBlocker, along_x: bool, which: usize, off: f64) -> Vec3 {
    let centre = opening.centre;
    let mut face = match (along_x, which) {
        (true, 0) => wall.area.position.y,
        (true, _) => wall.area.end().y,
        (false, 0) => wall.area.position.x,
        (false, _) => wall.area.end().x,
    };
    face += if which == 0 { -off } else { off };
    if along_x {
        Vec3::new(centre.x, centre.y, face)
    } else {
        Vec3::new(face, centre.y, centre.z)
    }
}

/// A fitting's pane broken, set down apart under its opening's name where the sinking can break it.
fn broken(
    fittings: &mut Fittings,
    opening: &ShipOpening,
    part: &'static str,
    place: Mat4,
    inside: bool,
) {
    if breaks(opening) && fittings.kit().has(part) {
        fittings.apart(&opening.name).add(part, place, inside);
    }
}

/// A pane seen from the open air with a room of hers behind it, at a ship point in that room:
/// its pane alone again, a hair proud of the dark one, glowing (Finish::Lamplit), set down apart
/// with the rest of that room's cell's (`lit_key`) for LitPanes to light as the cell is lit.
fn lit(
    fittings: &mut Fittings,
    cells: &CellMap,
    part: &'static str,
    place: Mat4,
    outward: GVec3,
    room: Vec3,
) {
    let cell = cells.cell_at(room);
    if cell == CellMap::NONE {
        return;
    }
    let proud = Mat4::from_translation(outward.normalize() * LIT_PROUD) * place;
    fittings.apart(&lit_key(cell)).add_coated(
        part,
        proud,
        false,
        Coats {
            glazed: Some(Finish::Lamplit),
            only: Some(Finish::Dark),
            ..Coats::default()
        },
    );
}

/// Whether a point just off a wall is where a door's leaf lies open against it.
fn behind(fittings: &Fittings, point: Vec3) -> bool {
    let leaves = fittings.leaves();
    let at = fittings.leaves_at();
    (0..leaves.len()).any(|index| {
        let sill = at[index];
        point.y > sill
            && point.y < sill + crate::door_fittings::TALLEST
            && leaves[index]
                .grow(0.2)
                .has_point(Vec2::new(point.x, point.z))
    })
}

/// The wall an opening is in: a box no thicker than a wall, within reach of the opening's
/// plane, that stands behind the whole of its rectangle.
fn wall<'l>(
    layout: &'l ShipLayout,
    opening: &ShipOpening,
    along_x: bool,
) -> Option<&'l ShipBlocker> {
    let centre = opening.centre;
    let half = if along_x {
        opening.size.x
    } else {
        opening.size.z
    } * 0.5;
    let middle = if along_x { centre.x } else { centre.z };
    let plane = if along_x { centre.z } else { centre.x };
    let mut nearest = None;
    let mut off = f64::INFINITY;
    for blocker in &layout.blockers {
        if blocker.shape != BlockerShape::Box
            || blocker.bottom > centre.y - opening.size.y * 0.5
            || blocker.top < centre.y + opening.size.y * 0.5
        {
            continue;
        }
        let area = blocker.area;
        let (thick, from, to, low, high) = if along_x {
            (
                area.size.y,
                area.position.x,
                area.end().x,
                area.position.y,
                area.end().y,
            )
        } else {
            (
                area.size.x,
                area.position.y,
                area.end().y,
                area.position.x,
                area.end().x,
            )
        };
        let away = (low - plane).max(plane - high).max(0.0);
        if thick > WALL_THICK
            || from > middle - half
            || to < middle + half
            || away > REACH
            || away >= off
        {
            continue;
        }
        nearest = Some(blocker);
        off = away;
    }
    nearest
}

fn slope(ahead: f64, behind: f64, here: f64) -> f64 {
    let ahead = if ahead.is_nan() { here } else { ahead };
    let behind = if behind.is_nan() { here } else { behind };
    (ahead - behind) / (2.0 * STEP)
}
