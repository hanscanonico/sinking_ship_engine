//! The ship's cells over the observer's view (--observer-cells; Unity's `CellOverlay`, the Godot
//! game's CellOverlay): every cell of her structure drawn from the data as a box and its name — a
//! tool, never a player's view (D14). A cell people walk in has solid edges and a tint in its
//! kind's colour; a void nobody walks in, grey dashed edges and none. Each is drawn a little
//! inside its box, so no edge lies along a deck or a wall. Its water fills its box to the level
//! the pose has, sea-blue, level with the world however she leans, its surface a brighter sheet;
//! its depth at its deepest stands under its name, "full" when it is; a cell whose air is trapped
//! is filled pale over its water, its pocket's pressure — metres of sea over the atmosphere's —
//! under its depth.
//!
//! Engine-free: each box is worked out in the world from her transform as drawn (`cell_shapes`),
//! cut at the camera's near plane and projected, so it lies over everything with no shader of
//! its own. What comes out is a flat picture in the window's pixels from its top left
//! (`CellPicture`): polygons to fill, segments to stroke and labels, for the client's 2D layer.

use crate::cell_shapes;
use glam::{Mat4, Vec2, Vec3, Vec4};
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::sea_physics::SeaPhysics;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3 as SimVec3;

/// Per `CellKind`, the colour of a cell people walk in; Void's is a void's.
pub const KIND_COLOURS: [Vec4; 7] = [
    Vec4::new(0.38, 0.72, 1.0, 1.0),
    Vec4::new(1.0, 0.62, 0.2, 1.0),
    Vec4::new(0.5, 0.92, 0.42, 1.0),
    Vec4::new(0.95, 0.82, 0.3, 1.0),
    Vec4::new(0.72, 0.74, 0.78, 1.0),
    Vec4::new(0.62, 0.48, 0.36, 1.0),
    Vec4::new(0.4, 0.9, 0.9, 1.0),
];

/// How far inside its box a cell is drawn, a void's dashes and the gaps between them, in metres.
pub const INSET: f32 = 0.08;
pub const DASH: f32 = 0.4;
pub const GAP: f32 = 0.25;

/// An edge's width in pixels; how much a walk-in cell's tint shows, and a void's edges against a
/// walk-in's.
pub const EDGE_WIDTH: f32 = 2.0;
pub const TINT: f32 = 0.1;
pub const VOID_ALPHA: f32 = 0.75;

pub const WATER: Vec4 = Vec4::new(0.12, 0.42, 0.85, 0.3);
pub const SURFACE: Vec4 = Vec4::new(0.55, 0.82, 1.0, 0.5);
pub const AIR: Vec4 = Vec4::new(0.92, 0.96, 1.0, 0.22);

/// The outline round a name's letters.
pub const INK: Vec4 = Vec4::new(0.04, 0.06, 0.09, 1.0);

/// The camera the overlay is drawn through: its view (world to camera, looking down its -z) and
/// projection matrices, its near plane, and the window's size in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayCamera {
    pub view: Mat4,
    pub projection: Mat4,
    pub near: f32,
    pub size: Vec2,
}

/// A cell's name on the overlay: its words, where it stands (its middle), its size and colour.
#[derive(Clone, Debug, PartialEq)]
pub struct CellLabel {
    pub text: String,
    pub at: Vec2,
    pub font_size: f32,
    pub colour: Vec4,
}

/// The overlay as drawn this frame, in the window's pixels from its top left, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellPicture {
    pub fills: Vec<(Vec<Vec2>, Vec4)>,
    pub lines: Vec<([Vec2; 2], Vec4)>,
    pub labels: Vec<CellLabel>,
}

pub struct CellOverlay {
    structure: ShipStructure,
    spots: Vec<SimVec3>,
    words: Vec<String>,
    atmosphere: f64,
}

/// A colour with another alpha.
fn with_alpha(colour: Vec4, alpha: f32) -> Vec4 {
    Vec4::new(colour.x, colour.y, colour.z, alpha)
}

impl CellOverlay {
    pub fn new(structure: &ShipStructure, sea: &SeaPhysics) -> CellOverlay {
        let words = structure
            .cells
            .iter()
            .map(|cell| {
                let words: Vec<&str> = cell.name.split('_').collect();
                if words.len() > 1 {
                    format!("{}\n{}", words[0], words[1..].join(" "))
                } else {
                    words[0].to_owned()
                }
            })
            .collect();
        CellOverlay {
            structure: structure.clone(),
            spots: cell_shapes::name_spots(&structure.cells),
            words,
            atmosphere: sea.air_pressure / (sea.sea_density * sea.gravity),
        }
    }

    /// The cells drawn through a camera, on her transform as drawn (ship to world), their water
    /// as a pose has it.
    pub fn picture(&self, camera: &OverlayCamera, ship: Mat4, pose: &ShipPose) -> CellPicture {
        let mut picture = CellPicture::default();
        for (index, cell) in self.structure.cells.iter().enumerate() {
            let kind = cell.kind as usize;
            let colour = KIND_COLOURS[kind];
            let walked = cell.kind != CellKind::Void;
            let whole = Self::corners(cell.low, cell.high, 0.0, ship);
            let boxed = Self::corners(cell.low, cell.high, INSET, ship);
            let level = pose.levels.get(index).copied().unwrap_or(f64::NEG_INFINITY);
            let pocket = pose.pockets.get(index).copied().unwrap_or(0.0);
            let reach = cell_shapes::reach(&boxed);
            if walked {
                for face in 0..cell_shapes::FACES.len() {
                    fill(
                        &mut picture,
                        camera,
                        &cell_shapes::face(&boxed, face),
                        with_alpha(colour, TINT),
                    );
                }
            }

            let drawn_level = level as f32;
            if drawn_level > reach.x {
                for face in 0..cell_shapes::FACES.len() {
                    let wet = cell_shapes::under(&cell_shapes::face(&boxed, face), drawn_level);
                    fill(&mut picture, camera, &wet, WATER);
                }

                if drawn_level < reach.y {
                    fill(
                        &mut picture,
                        camera,
                        &cell_shapes::sheet(&boxed, drawn_level),
                        SURFACE,
                    );
                }
            }

            if pocket > 0.0 && drawn_level < reach.y {
                let above = drawn_level.max(reach.x);
                for face in 0..cell_shapes::FACES.len() {
                    let dry = cell_shapes::over(&cell_shapes::face(&boxed, face), above);
                    fill(&mut picture, camera, &dry, AIR);
                }
            }

            let stroke = if walked {
                colour
            } else {
                with_alpha(colour, VOID_ALPHA)
            };
            for [from, to] in cell_shapes::EDGES {
                let (from, to) = (boxed[from], boxed[to]);
                if walked {
                    line(&mut picture, camera, from, to, stroke);
                    continue;
                }

                for dash in cell_shapes::dashes(from.distance(to), DASH, GAP) {
                    line(
                        &mut picture,
                        camera,
                        from.lerp(to, dash.x),
                        from.lerp(to, dash.y),
                        stroke,
                    );
                }
            }

            let spot = ship.transform_point3(crate::axes::point(self.spots[index]));
            if let Some(at) = project(camera, spot) {
                let full = cell_shapes::reach(&whole);
                picture.labels.push(CellLabel {
                    text: format!(
                        "{}{}",
                        self.words[index],
                        self.depth(level, pocket, full, reach)
                    ),
                    at,
                    font_size: if walked { 15.0 } else { 12.0 },
                    colour: if walked {
                        colour.lerp(Vec4::ONE, 0.55)
                    } else {
                        with_alpha(colour, VOID_ALPHA)
                    },
                });
            }
        }

        picture
    }

    /// What stands under a cell's name: its water's depth at its deepest — "full" when it is —,
    /// and its pocket's pressure over the atmosphere's.
    pub fn depth(&self, level: f64, pocket: f64, whole: Vec2, reach: Vec2) -> String {
        let mut depth = String::new();
        if level >= whole.y as f64 - CellMap::DRY {
            depth = "\nfull".to_owned();
        } else if level > whole.x as f64 + CellMap::DRY {
            depth = format!("\n{:.2} m", level - whole.x as f64);
        }

        if pocket > 0.0 && level < reach.y as f64 {
            let over = pocket - self.atmosphere;
            let sign = if over >= 0.0 { "+" } else { "" };
            depth += &format!("\npocket {sign}{over:.2} m");
        }

        depth
    }

    /// A cell's box, so far inside its corners, in the world.
    fn corners(low: SimVec3, high: SimVec3, inset: f32, ship: Mat4) -> [Vec3; 8] {
        let (low, high) = (crate::axes::point(low), crate::axes::point(high));
        let mut corners = cell_shapes::corners(low.min(high) + inset, low.max(high) - inset);
        for corner in &mut corners {
            *corner = ship.transform_point3(*corner);
        }

        corners
    }
}

/// A world polygon filled, what of it lies behind the near plane cut away.
fn fill(picture: &mut CellPicture, camera: &OverlayCamera, polygon: &[Vec3], colour: Vec4) {
    if polygon.len() < 3 {
        return;
    }

    let seen: Vec<Vec3> = polygon
        .iter()
        .map(|point| camera.view.transform_point3(*point))
        .collect();
    let near = camera.near;
    let kept = cell_shapes::clip(&seen, |point| -point.z - near);
    if kept.len() < 3 {
        return;
    }

    let drawn = kept.iter().map(|point| on_layer(camera, *point)).collect();
    picture.fills.push((drawn, colour));
}

/// A world segment stroked, cut at the near plane.
fn line(picture: &mut CellPicture, camera: &OverlayCamera, from: Vec3, to: Vec3, colour: Vec4) {
    let seen = [
        camera.view.transform_point3(from),
        camera.view.transform_point3(to),
    ];
    let Some([from, to]) = cut_segment(seen, camera.near) else {
        return;
    };

    picture
        .lines
        .push(([on_layer(camera, from), on_layer(camera, to)], colour));
}

/// A segment in the camera's space cut at its near plane; none when all of it is behind.
pub fn cut_segment(seen: [Vec3; 2], near: f32) -> Option<[Vec3; 2]> {
    let a = -seen[0].z - near;
    let b = -seen[1].z - near;
    if a < 0.0 && b < 0.0 {
        return None;
    }

    if a >= 0.0 && b >= 0.0 {
        return Some(seen);
    }

    let cut = seen[0].lerp(seen[1], a / (a - b));
    Some(if a >= 0.0 {
        [seen[0], cut]
    } else {
        [cut, seen[1]]
    })
}

/// A world point on the layer, or none behind the camera.
pub fn project(camera: &OverlayCamera, world: Vec3) -> Option<Vec2> {
    let seen = camera.view.transform_point3(world);
    if -seen.z < camera.near {
        return None;
    }

    Some(on_layer(camera, seen))
}

/// A point of the camera's space on the layer, in its pixels from its top left.
fn on_layer(camera: &OverlayCamera, seen: Vec3) -> Vec2 {
    let clip = camera.projection.project_point3(seen);
    Vec2::new(
        (clip.x + 1.0) * 0.5 * camera.size.x,
        (1.0 - clip.y) * 0.5 * camera.size.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::sinking::flood_cell::FloodCell;

    fn cell(name: &str, x0: f64, x1: f64, y0: f64, y1: f64) -> FloodCell {
        FloodCell {
            name: name.to_owned(),
            low: SimVec3::new(x0, y0, -2.0),
            high: SimVec3::new(x1, y1, 2.0),
            ..FloodCell::default()
        }
    }

    #[test]
    fn a_face_is_cut_to_what_lies_under_the_level() {
        let boxed = cell_shapes::corners(Vec3::ZERO, Vec3::splat(2.0));
        let side = cell_shapes::face(&boxed, 0);
        let under = cell_shapes::under(&side, 0.5);
        assert_eq!(under.len(), 4);
        assert!(under.iter().all(|point| point.y <= 0.5 + 1e-5));
        assert!(
            cell_shapes::under(&side, -1.0).is_empty(),
            "a level under the box wets nothing"
        );
        assert_eq!(cell_shapes::over(&side, 0.5).len(), 4);
    }

    #[test]
    fn the_sheet_crosses_the_box_at_its_level() {
        let boxed = cell_shapes::corners(Vec3::ZERO, Vec3::new(2.0, 2.0, 4.0));
        let sheet = cell_shapes::sheet(&boxed, 1.0);
        assert_eq!(sheet.len(), 4);
        assert!(sheet.iter().all(|point| (point.y - 1.0).abs() < 1e-5));
        assert!(
            cell_shapes::sheet(&boxed, 3.0).is_empty(),
            "over the box: no sheet"
        );
        assert_eq!(cell_shapes::reach(&boxed), Vec2::new(0.0, 2.0));
    }

    #[test]
    fn a_voids_edge_is_dashed_with_a_dash_at_each_end() {
        let dashes = cell_shapes::dashes(3.0, 0.4, 0.25);
        assert_eq!(dashes.len(), 5);
        assert_eq!(dashes[0].x, 0.0);
        assert!((dashes[dashes.len() - 1].y - 1.0).abs() < 1e-5);
        assert_eq!(
            cell_shapes::dashes(0.1, 0.4, 0.25).len(),
            1,
            "a short edge one dash"
        );
    }

    #[test]
    fn names_over_one_stretch_are_spread_along_it() {
        let cells = [
            cell("hold", 0.0, 12.0, 0.0, 3.0),
            cell("bilge", 0.0, 12.0, -1.0, 0.0),
            cell("boiler", 12.0, 24.0, 0.0, 3.0),
        ];
        let spots = cell_shapes::name_spots(&cells);
        assert!(
            (spots[0].x - 4.0).abs() < 1e-9,
            "the higher first along her"
        );
        assert!((spots[1].x - 8.0).abs() < 1e-9);
        assert_eq!(
            spots[2],
            SimVec3::new(18.0, 1.5, 0.0),
            "alone on its stretch: its middle"
        );
    }

    #[test]
    fn narrow_cells_side_by_side_take_turns_low_and_high() {
        let cells = [
            cell("a", 0.0, 3.0, 0.0, 3.0),
            cell("b", 3.0, 6.0, 0.0, 3.0),
            cell("c", 6.0, 9.0, 0.0, 3.0),
            cell("wide", 9.0, 20.0, 0.0, 3.0),
        ];
        let spots = cell_shapes::name_spots(&cells);
        assert!((spots[0].y - 0.75).abs() < 1e-9, "the aftmost low");
        assert!((spots[1].y - 2.25).abs() < 1e-9, "the next high");
        assert!((spots[2].y - 0.75).abs() < 1e-9, "then low again");
        assert!(
            (spots[3].y - 1.5).abs() < 1e-9,
            "a wide cell keeps its middle"
        );
    }

    /// A right-handed perspective, looking down -z, into OpenGL's clip space.
    fn perspective(fov_y: f32, near: f32, far: f32) -> Mat4 {
        let f = 1.0 / (fov_y * 0.5).tan();
        Mat4::from_cols(
            Vec4::new(f, 0.0, 0.0, 0.0),
            Vec4::new(0.0, f, 0.0, 0.0),
            Vec4::new(0.0, 0.0, (far + near) / (near - far), -1.0),
            Vec4::new(0.0, 0.0, (2.0 * far * near) / (near - far), 0.0),
        )
    }

    #[test]
    fn a_cell_is_drawn_with_its_water_and_named_with_its_depth() {
        let mut structure = ShipStructure::default();
        structure
            .cells
            .push(cell("boiler_room", -2.0, 2.0, -1.0, 3.0));
        let sea = SeaPhysics::default();
        let overlay = CellOverlay::new(&structure, &sea);
        let mut pose = ShipPose::new(0.0, 0.0, 0.0, sim::transform3d::Transform3D::IDENTITY);
        pose.levels = vec![0.5];
        let camera = OverlayCamera {
            view: Mat4::from_translation(Vec3::new(0.0, -1.0, -12.0)),
            projection: perspective(1.0, 0.05, 100.0),
            near: 0.05,
            size: Vec2::new(800.0, 800.0),
        };
        let picture = overlay.picture(&camera, Mat4::IDENTITY, &pose);
        assert_eq!(picture.labels.len(), 1);
        assert_eq!(picture.labels[0].text, "boiler\nroom\n1.50 m");
        assert!(picture.fills.iter().any(|(_, colour)| *colour == WATER));
        assert!(picture.fills.iter().any(|(_, colour)| *colour == SURFACE));
        assert_eq!(picture.lines.len(), 12, "solid edges");
        pose.levels = vec![10.0];
        let full = overlay.picture(&camera, Mat4::IDENTITY, &pose);
        assert_eq!(full.labels[0].text, "boiler\nroom\nfull");
        let behind = OverlayCamera {
            view: Mat4::from_rotation_y(std::f32::consts::PI)
                * Mat4::from_translation(Vec3::new(0.0, -1.0, -12.0)),
            ..camera
        };
        let nothing = overlay.picture(&behind, Mat4::IDENTITY, &pose);
        assert!(nothing.labels.is_empty() && nothing.lines.is_empty() && nothing.fills.is_empty());
    }
}
