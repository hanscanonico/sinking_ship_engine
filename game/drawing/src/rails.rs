//! Her railings a span at a time: open rails, bulwarks and balustrades, whole or torn away.

use crate::axes;
use crate::balustrade;
use crate::bulwark::{self, Bulwarks};
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::rail_paths::{self, Eased, RailPaths, POST_SPACING};
use crate::railing_remains;
use glam::Vec3;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;

pub(crate) const RAIL_THICKNESS: f32 = 0.045;
/// A liner's top rail in the open, of teak; below decks, and about a raised roof, it is iron.
const TEAK_RAIL: f32 = 0.075;
/// A deck raised over a room higher than its fellows, as her data's name for it begins.
const RAISED: &str = "raised roof";
/// A house's roof is no deck for a railing to run along: its rails and ladders are boxes, by name.
pub const ROOF_RAIL: &str = "roof rail";
pub const ROOF_LADDER: &str = "roof ladder";
const RUNG_SPACING: f32 = 0.3;

pub struct Rails {
    paths: RailPaths,
    bulwarks: Bulwarks,
    /// By span; None where a bulwark or a balustrade stands.
    open: Vec<Option<Eased>>,
    teak: bool,
}

impl Rails {
    pub fn of(layout: &ShipLayout) -> Rails {
        let paths = RailPaths::of(layout);
        let bulwarks = Bulwarks::of(layout, &paths);
        let open = paths.eased(|span| {
            !bulwarks.stands(span) && !balustrade::is_one(layout, &layout.railings[span])
        });
        Rails {
            paths,
            bulwarks,
            open,
            teak: bulwark::has_teak_rails(layout),
        }
    }

    pub fn standing(
        &self,
        mesh: &mut MeshBuilder,
        layout: &ShipLayout,
        index: usize,
        railing_height: f64,
    ) {
        if self.bulwarks.draw(mesh, index, railing_height) {
            return;
        }
        match &self.open[index] {
            Some(line) => {
                let [points, posts] =
                    [&line.points, &line.posts].map(|at| rail_paths::on_deck(layout, index, at));
                let deck = &layout.platforms[layout.railings[index].platform as usize];
                let teak = self.teak && !deck.name.starts_with(RAISED);
                stretch(mesh, &points, &posts, railing_height, teak);
            }
            None => balustrade::draw(mesh, layout, index, railing_height),
        }
    }

    /// `held` is the bits `railing_remains::held` gives.
    pub fn remains(
        &self,
        mesh: &mut MeshBuilder,
        layout: &ShipLayout,
        index: usize,
        held: i32,
        railing_height: f64,
    ) {
        if !self.bulwarks.remains(mesh, index, held, railing_height) {
            let path = match &self.open[index] {
                Some(line) => &line.points,
                None => self.paths.path(index),
            };
            let ends = [path[0], path[path.len() - 1]];
            railing_remains::draw(mesh, layout, index, ends, held, railing_height);
        }
    }
}

pub fn on_a_roof(blocker: &ShipBlocker) -> bool {
    blocker.name == ROOF_RAIL || blocker.name == ROOF_LADDER
}

pub fn draw_on_a_roof(mesh: &mut MeshBuilder, blocker: &ShipBlocker) {
    let area = blocker.area;
    // Its line runs down the box's middle, and ends in the middle of the rail across its end.
    let middle = area.get_center();
    let (half, along_x) = (area.size * 0.5, area.size.x >= area.size.y);
    let end = |way: f64| {
        let (x, z) = if along_x {
            (middle.x + way * (half.x - half.y), middle.y)
        } else {
            (middle.x, middle.y + way * (half.y - half.x))
        };
        axes::point_of(x, blocker.bottom, z)
    };
    let (from, to) = (end(-1.0), end(1.0));
    let high = blocker.top - blocker.bottom;
    if blocker.name == ROOF_RAIL {
        let spans = (from.distance(to) / POST_SPACING as f32).ceil().max(1.0);
        let post = |post: i32| from.lerp(to, post as f32 / spans);
        let posts: Vec<Vec3> = (0..=spans as i32).map(post).collect();
        stretch(mesh, &[from, to], &posts, high, false);
        return;
    }
    let (white, top) = (ShipPaint::Rail.index(), Vec3::Y * high as f32);
    for foot in [from, to] {
        mesh.rod(white, foot, foot + top, RAIL_THICKNESS, 8);
    }
    let rungs = (high as f32 / RUNG_SPACING).ceil();
    for rung in 1..rungs as i32 {
        let up = top * (rung as f32 / rungs);
        mesh.rod(white, from + up, to + up, RAIL_THICKNESS * 0.6, 8);
    }
}

fn stretch(mesh: &mut MeshBuilder, path: &[Vec3], posts: &[Vec3], railing_height: f64, teak: bool) {
    let white = ShipPaint::Rail.index();
    let middle = (path[0] + path[path.len() - 1] + Vec3::Y) * 0.5;
    let below = mesh.indoors.as_ref().is_some_and(|inside| inside(middle));
    let (top_paint, thick, rods): (_, _, &[f32]) = if teak && !below {
        (ShipPaint::Joinery.index(), TEAK_RAIL, &[0.75, 0.5, 0.25])
    } else {
        (white, RAIL_THICKNESS, &[0.66, 0.33])
    };
    let top = Vec3::Y * (railing_height as f32 - thick * 0.5);
    for ends in path.windows(2) {
        let (from, to) = (ends[0], ends[1]);
        mesh.rod(top_paint, from + top, to + top, thick, 8);
        for &share in rods {
            let rod = top * share;
            mesh.rod(white, from + rod, to + rod, RAIL_THICKNESS * 0.5, 8);
        }
    }
    for &at in posts {
        mesh.rod(white, at, at + top, RAIL_THICKNESS * 0.8, 8);
    }
}
