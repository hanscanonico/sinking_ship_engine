//! Fittings on a surface, no hole cut; a house's face with no light gets windows (ADR 0038).

use crate::axes;
use crate::casements::Hung;
use crate::fittings::{cross, stand_scaled, Coats, Fittings, Pane};
use crate::house_trim;
use crate::hull_shape::HullShape;
use crate::paint::Finish;
use crate::traced_lights;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub use crate::house_trim::ports;

pub const OUTER: &str = "porthole_outer";
pub const INNER: &str = "porthole_inner";
pub const WINDOW: &str = "window_frame";

/// Set over the whole pane at its place (tools/models/ports.py).
pub(crate) const OUTER_BROKEN: &str = "porthole_outer_broken";
pub(crate) const INNER_BROKEN: &str = "porthole_inner_broken";
pub(crate) const WINDOW_BROKEN: &str = "window_broken";

/// The porthole models' glass; WIDE and HIGH the window the frame was made for.
pub(crate) const GLASS: f32 = 0.32;
pub const WIDE: f32 = 0.55;
pub const HIGH: f32 = 0.60;
/// How far over the inner porthole's middle its deadlight is hooked up.
pub const DEADLIGHT: f32 = 0.666;
/// To the middle of the deadlight there, and from that to a frame's it does not cover.
const HOOKED: f64 = DEADLIGHT as f64 - 0.18;
const COVERS: f64 = 0.42;

/// Off its surface, so the two are never one face.
pub(crate) const PROUD: f32 = 0.003;

/// How far from an opening's plane the wall it is in may stand.
pub const REACH: f64 = 0.26;
/// From her shell itself, where a traced light stands, to the lining inside it.
const TRACED_REACH: f64 = 0.6;
pub(crate) const WALL_THICK: f64 = 0.3;
/// How near a light's edge a bulkhead across it leaves its inside undrawn.
const BULKHEAD_CLEAR: f64 = 0.06;
const STEP: f64 = 0.05;

/// Unity's `LitPanes.Proud`.
pub const LIT_PROUD: f32 = 0.002;

/// Unity's `LitPanes.Key`.
pub fn lit_key(cell: i32) -> String {
    format!("lit panes of cell {cell:04}")
}

/// Unity's `BrokenGlass.Breaks`.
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
    let mut hung = Hung::of(fittings);
    let others = match shell {
        Some(_) => traced_lights::others(layout),
        None => Vec::new(),
    };
    let hers = house_trim::PortLights::new(layout);
    let hers = hers.across(2).iter().copied();
    let lights: Vec<Vec3> = hers
        .chain(others.iter().map(|light| light.centre))
        .collect();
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
            ports(layout, opening)
        } else {
            vec![opening.clone()]
        };
        for port in &each {
            let wall = wall(layout, port, along_x, REACH);
            match &shell {
                Some(shell)
                    if porthole && along_x && port.joins.iter().any(|j| j == ShipOpening::SEA) =>
                {
                    on_her_side(fittings, &mut hung, shell, &cells, &lights, port, wall);
                }
                _ => {
                    if let Some(wall) = wall {
                        on_a_wall(fittings, &mut hung, &cells, port, wall, along_x, porthole);
                    }
                }
            }
        }
    }
    if let Some(shell) = &shell {
        for light in &others {
            let wall = wall(layout, light, true, TRACED_REACH);
            on_her_side(fittings, &mut hung, shell, &cells, &lights, light, wall);
        }
    }
    house_windows(fittings, &mut hung, &cells);
    hung.draw(fittings);
}

/// `house_trim::windows`, ADR 0038.
fn house_windows(fittings: &mut Fittings, hung: &mut Hung, cells: &CellMap) {
    let Some(indoors) = fittings.indoors() else {
        return;
    };
    let layout = fittings.layout();
    for (opening, index, along_x) in house_trim::house_windows(layout, &*indoors) {
        on_a_wall(
            fittings,
            hung,
            cells,
            &opening,
            &layout.blockers[index],
            along_x,
            false,
        );
    }
}

/// The first way a port's deadlight hooks with no other port under it and no bulkhead across it.
fn deadlight_way(
    layout: &ShipLayout,
    port: &ShipOpening,
    lights: &[Vec3],
    ways: [GVec3; 3],
    z: f64,
) -> GVec3 {
    let scale = port.size.x.max(port.size.y) / GLASS as f64;
    let mut lid = port.copy();
    let mut clear = |way: &GVec3| {
        lid.centre = port.centre + axes::to_sim(*way) * (HOOKED * scale);
        let covered = |light: &Vec3| {
            let (x, y) = (light.x - lid.centre.x, light.y - lid.centre.y);
            light.z * z > 0.0 && x.hypot(y) < COVERS * scale
        };
        !lights.iter().any(covered) && (*way == ways[0] || !behind_a_bulkhead(layout, &lid, z))
    };
    ways.into_iter().find(|way| clear(way)).unwrap_or(ways[0])
}

fn on_her_side(
    fittings: &mut Fittings,
    hung: &mut Hung,
    shell: &HullShape,
    cells: &CellMap,
    lights: &[Vec3],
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
    let window = opening.kind == OpeningKind::Window;
    let (wide, high) = (opening.size.x as f32, opening.size.y as f32);
    let scale = wide.max(high) / GLASS;
    let sized = if window {
        GVec3::new(wide / WIDE, 1.0, high / HIGH)
    } else {
        GVec3::ONE * scale
    };
    let [outer_part, inner_part] = if window {
        [WINDOW, WINDOW]
    } else {
        [OUTER, INNER]
    };
    let outer = stand_scaled(on_shell + outward * PROUD, across, outward, up, sized);
    fittings.add(outer_part, outer, false);
    broken(fittings, opening, OUTER_BROKEN, outer, false);

    // Inside: on the lining wall where clear of her plating, else on her plating's inside.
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
    let hook = if window {
        up
    } else {
        let aside = cross(inward, up);
        let z = side as f64 * breadth;
        deadlight_way(fittings.layout(), opening, lights, [up, aside, -aside], z)
    };
    // Where her side bows in over a port, the deadlight hooked up there stays inside her.
    let hooked = axes::to_sim(within + hook * DEADLIGHT * scale);
    let out = (hooked.z.abs() - shell.breadth(hooked.x, hooked.y, side)) as f32;
    if !window && out > 0.0 {
        within += inward * (out + inset);
    }
    if fittings.kit().has(inner_part)
        && fittings.inside(within + inward * 0.1)
        && !behind_a_bulkhead(fittings.layout(), opening, side as f64 * breadth)
    {
        let day = Some(Finish::Daylight);
        if !hung.takes(opening, axes::to_sim(within), axes::to_sim(inward), day) {
            let inner = stand_scaled(
                within + inward * PROUD,
                cross(inward, hook),
                inward,
                hook,
                sized,
            );
            fittings.add_coated(
                inner_part,
                inner,
                true,
                Coats {
                    glazed: day,
                    ..Coats::default()
                },
            );
            fittings.daylit.push(Pane {
                at: within + inward * PROUD,
                inward,
                wide: if window { wide } else { GLASS * scale },
                high: if window { high } else { GLASS * scale },
            });
            broken(fittings, opening, INNER_BROKEN, inner, true);
        }
        lit(
            fittings,
            cells,
            outer_part,
            outer,
            outward,
            axes::to_sim(within + inward * 0.1),
        );
    }
}

fn on_a_wall(
    fittings: &mut Fittings,
    hung: &mut Hung,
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

        // From inside with the open air beyond, the pane shows the day.
        let glazed = if inside && !indoors[1 - which] {
            Some(Finish::Daylight)
        } else {
            None
        };

        // From the open air with a room beyond, it glows as that room is lit.
        let lamplit = !inside && indoors[1 - which];
        let room = face(opening, wall, along_x, 1 - which, 0.2);
        let coats = Coats {
            glazed,
            ..Coats::default()
        };
        if inside && hung.takes(opening, on, looks, glazed) {
            continue;
        }
        if glazed.is_some() {
            let glass = if porthole { wide.max(high) } else { 0.0 };
            fittings.daylit.push(Pane {
                at,
                inward: outward,
                wide: if porthole { glass } else { wide },
                high: if porthole { glass } else { high },
            });
        }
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

/// `which` 0 the lower face, 1 the upper; `off` out of the wall.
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

/// Set down apart under its opening's name, for BrokenGlass.
pub(crate) fn broken(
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

/// The pane again, a hair proud, set apart under its cell's `lit_key` for LitPanes to light.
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

/// Where a door's leaf lies open against the wall.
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

/// A bulkhead standing out to her side at `z` across the light: half of it would show either way.
fn behind_a_bulkhead(layout: &ShipLayout, opening: &ShipOpening, z: f64) -> bool {
    let centre = opening.centre;
    let reach = opening.size.x * 0.5 + BULKHEAD_CLEAR;
    layout.blockers.iter().any(|wall| {
        let area = wall.area;
        wall.shape == BlockerShape::Box
            && area.size.x <= WALL_THICK
            && area.size.y > area.size.x
            && wall.bottom < centre.y
            && wall.top > centre.y
            && area.position.x < centre.x + reach
            && area.end().x > centre.x - reach
            && area.position.y < z + TRACED_REACH
            && area.end().y > z - TRACED_REACH
    })
}

/// A box no thicker than a wall, within `reach` of the opening's plane, behind all of it.
fn wall<'l>(
    layout: &'l ShipLayout,
    opening: &ShipOpening,
    along_x: bool,
    reach: f64,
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
            || away > reach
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
