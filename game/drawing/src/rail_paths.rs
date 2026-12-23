//! What a rail is drawn along: where her data steps a deck in, her side's curve (ADR 0385).

use crate::axes;
use crate::bulwark;
use crate::railing_remains::{self, Filed, SLIVER};
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

/// The longest side of a step that is rounded off, in metres.
const STEP: f64 = 1.3;
/// How far from a step the line leaves its span for the next.
const LEAVES: f64 = 1.0;

/// By her railings' numbers, each from its `from` to its `to`.
pub struct RailPaths {
    paths: Vec<Vec<Vec2>>,
}

/// A span followed from one end to the other, and the span that goes on from there.
#[derive(Clone, Copy)]
struct Next {
    /// The far end of the span that goes on.
    far: Vec2,
    span: usize,
    /// Which way the line turns onto it: nought where it runs straight on.
    turn: f64,
}

impl RailPaths {
    /// Straight, as her data has them, but on a ship whose bulwarks are drawn.
    pub fn of(layout: &ShipLayout) -> RailPaths {
        if !bulwark::has_teak_rails(layout) {
            let paths = layout.railings.iter().map(|r| vec![r.from, r.to]);
            return RailPaths {
                paths: paths.collect(),
            };
        }
        let filed = railing_remains::filed(layout);
        let ends: Vec<[Option<Next>; 2]> = (0..layout.railings.len())
            .map(|index| [0, 1].map(|end| next(layout, &filed, index, end)))
            .collect();
        let steps: Vec<bool> = layout
            .railings
            .iter()
            .zip(&ends)
            .map(|(railing, ends)| match ends {
                // Each turn is counted walking out by its own end: a step's two are of one sign.
                [Some(one), Some(two)] => {
                    one.turn * two.turn > 0.0 && (railing.to - railing.from).length() <= STEP
                }
                _ => false,
            })
            .collect();
        let paths = layout
            .railings
            .iter()
            .enumerate()
            .map(|(index, railing)| {
                let corners = [railing.from, railing.to];
                let leaves = |at: Vec2, far: Vec2| {
                    let along = far - at;
                    at + along * (LEAVES / along.length()).min(0.5)
                };
                let rounded = [0, 1].map(|end| {
                    let next = ends[index][end].filter(|n| steps[index] || steps[n.span])?;
                    let mine = leaves(corners[end], corners[1 - end]);
                    let other = leaves(corners[end], next.far);
                    Some([(mine + other) * 0.5, mine])
                });
                let mut path = Vec::with_capacity(4);
                match rounded[0] {
                    Some([start, mine]) => path.extend([start, mine]),
                    None => path.push(railing.from),
                }
                match rounded[1] {
                    Some([end, mine]) => path.extend([mine, end]),
                    None => path.push(railing.to),
                }
                path.dedup_by(|a, b| a.distance_to(*b) < 1e-3);
                path
            })
            .collect();
        RailPaths { paths }
    }

    pub fn path(&self, index: usize) -> &[Vec2] {
        &self.paths[index]
    }

    /// The same on its deck, in drawing's axes.
    pub fn points(&self, layout: &ShipLayout, index: usize) -> Vec<Vec3> {
        let deck = layout.platforms[layout.railings[index].platform as usize].height;
        self.path(index)
            .iter()
            .map(|at| axes::point_of(at.x, deck, at.y))
            .collect()
    }
}

/// None where no span goes on, or more than one does.
fn next(layout: &ShipLayout, filed: &Filed, index: usize, end: usize) -> Option<Next> {
    let ends = |span: usize| [layout.railings[span].from, layout.railings[span].to];
    let height = |span: usize| layout.platforms[layout.railings[span].platform as usize].height;
    let at = ends(index)[end];
    let mut found: Option<(usize, usize)> = None;
    let (x, z) = (at.x.floor() as i32, at.y.floor() as i32);
    for dx in -1..=1 {
        for dz in -1..=1 {
            for &other in filed.square(x + dx, z + dz) {
                if other == index || (height(other) - height(index)).abs() > SLIVER {
                    continue;
                }
                for theirs in 0..2 {
                    if ends(other)[theirs].distance_to(at) > SLIVER
                        || found == Some((other, theirs))
                    {
                        continue;
                    }
                    if found.is_some() {
                        return None;
                    }
                    found = Some((other, theirs));
                }
            }
        }
    }
    let (span, theirs) = found?;
    let far = ends(span)[1 - theirs];
    let (before, after) = (
        (at - ends(index)[1 - end]).normalized(),
        (far - at).normalized(),
    );
    let turn = before.x * after.y - before.y * after.x;
    Some(Next {
        far,
        span,
        turn: if turn.abs() < 1e-3 { 0.0 } else { turn },
    })
}
