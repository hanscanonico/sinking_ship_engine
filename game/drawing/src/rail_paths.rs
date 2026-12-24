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
/// The most radians an open rail turns at a corner that it is bent round.
const GENTLE: f64 = 0.75;
/// An open rail is where its line is on the mean of so many metres either way.
const EASES: f64 = 1.0;
/// Its longest straight in a bend, in metres, and the least radians between two.
const STRAIGHT: f64 = 0.3;
const KINK: f64 = 0.015;
pub(crate) const POST_SPACING: f64 = 1.5;

/// By her railings' numbers, each from its `from` to its `to`.
pub struct RailPaths {
    paths: Vec<Vec<Vec2>>,
    /// Where each goes on past its ends without a hard corner; empty where none is eased.
    ends: Vec<[Option<GoesOn>; 2]>,
}

/// The span that goes on, and which of its own ends is the one shared.
#[derive(Clone, Copy)]
struct GoesOn {
    span: usize,
    end: usize,
}

/// A span followed from one end to the other, and the span that goes on from there.
#[derive(Clone, Copy)]
struct Next {
    /// The far end of the span that goes on.
    far: Vec2,
    on: GoesOn,
    /// The radians the line turns onto it: nought where it runs straight on.
    turn: f64,
}

/// An open rail over its span, in plan.
pub struct Eased {
    pub points: Vec<Vec2>,
    pub posts: Vec<Vec2>,
}

impl RailPaths {
    /// Straight, as her data has them, but on a ship whose bulwarks are drawn.
    pub fn of(layout: &ShipLayout) -> RailPaths {
        if !bulwark::has_teak_rails(layout) {
            let paths = layout.railings.iter().map(|r| vec![r.from, r.to]);
            return RailPaths {
                paths: paths.collect(),
                ends: Vec::new(),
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
                    let next = ends[index][end].filter(|n| steps[index] || steps[n.on.span])?;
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
        let goes_on = |index: usize, next: Next| {
            (steps[index] || steps[next.on.span] || next.turn.abs() < GENTLE).then_some(next.on)
        };
        let ends = ends.iter().enumerate();
        let ends = ends.map(|(index, ends)| ends.map(|next| goes_on(index, next?)));
        RailPaths {
            paths,
            ends: ends.collect(),
        }
    }

    pub fn path(&self, index: usize) -> &[Vec2] {
        &self.paths[index]
    }

    /// The same on its deck, in drawing's axes.
    pub fn points(&self, layout: &ShipLayout, index: usize) -> Vec<Vec3> {
        on_deck(layout, index, self.path(index))
    }

    /// Of the spans that are `open`, each run of them one curve with its posts evenly along it.
    pub fn eased(&self, open: impl Fn(usize) -> bool) -> Vec<Option<Eased>> {
        let mut eased: Vec<Option<Eased>> = self.paths.iter().map(|_| None).collect();
        for index in 0..self.paths.len() {
            if !open(index) || eased[index].is_some() {
                continue;
            }
            let run = self.run(index, &open);
            let mut curve = Curve::default();
            let mut spans = Vec::with_capacity(run.len());
            for &(span, back) in &run {
                let from = curve.length();
                let path = &self.paths[span];
                if back {
                    curve.go(path.iter().rev());
                } else {
                    curve.go(path.iter());
                }
                spans.push([from, curve.length()]);
            }
            let posts = ((curve.length() / POST_SPACING).ceil() as usize).max(1);
            let stand = |post: usize| curve.length() * post as f64 / posts as f64;
            let mut post = 0;
            for (at, (&(span, back), [from, to])) in run.iter().zip(spans).enumerate() {
                let mut points = curve.between(from, to);
                if back {
                    points.reverse();
                }
                let mut line = Eased {
                    points,
                    posts: Vec::new(),
                };
                while post <= posts && (stand(post) < to || at + 1 == run.len()) {
                    line.posts.push(curve.at(stand(post)));
                    post += 1;
                }
                eased[span] = Some(line);
            }
        }
        eased
    }

    /// The spans a rail goes on along through this one, in order, and which are walked backwards.
    fn run(&self, index: usize, open: &impl Fn(usize) -> bool) -> Vec<(usize, bool)> {
        let on = |span: usize, end: usize| self.ends.get(span)?[end].filter(|on| open(on.span));
        let (mut span, mut back) = (index, false);
        while let Some(before) = on(span, usize::from(back)).filter(|on| on.span != index) {
            (span, back) = (before.span, before.end == 0);
        }
        let first = span;
        let mut run = vec![(span, back)];
        while let Some(after) = on(span, usize::from(!back)).filter(|on| on.span != first) {
            (span, back) = (after.span, after.end == 1);
            run.push((span, back));
        }
        run
    }
}

/// A line by its length, and its points' sum along it, for the mean over a stretch.
#[derive(Default)]
struct Curve {
    points: Vec<Vec2>,
    along: Vec<f64>,
    sums: Vec<Vec2>,
}

impl Curve {
    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    fn go<'a>(&mut self, path: impl Iterator<Item = &'a Vec2>) {
        for &to in path {
            let Some(&from) = self.points.last() else {
                self.points.push(to);
                self.along.push(0.0);
                self.sums.push(Vec2::new(0.0, 0.0));
                continue;
            };
            let run = from.distance_to(to);
            if run < 1e-6 {
                continue;
            }
            let last = self.sums.len() - 1;
            self.sums.push(self.sums[last] + (from + to) * (0.5 * run));
            self.along.push(self.along[last] + run);
            self.points.push(to);
        }
    }

    /// The line's own point there, and its sum up to it.
    fn raw(&self, at: f64) -> (Vec2, Vec2) {
        let on = self.along.partition_point(|&along| along <= at);
        let before = on.clamp(1, self.along.len() - 1) - 1;
        let run = self.along[before + 1] - self.along[before];
        let into = (at - self.along[before]).clamp(0.0, run);
        let from = self.points[before];
        let point = from + (self.points[before + 1] - from) * (into / run);
        (point, self.sums[before] + (from + point) * (0.5 * into))
    }

    fn at(&self, at: f64) -> Vec2 {
        let either = EASES.min(at).min(self.length() - at);
        if either < 1e-3 {
            return self.raw(at).0;
        }
        (self.raw(at + either).1 - self.raw(at - either).1) / (2.0 * either)
    }

    /// Its points from there to there: both ends, and between them wherever it turns.
    fn between(&self, from: f64, to: f64) -> Vec<Vec2> {
        let straights = ((to - from) / STRAIGHT).ceil().max(1.0) as usize;
        let at = |step: usize| self.at(from + (to - from) * step as f64 / straights as f64);
        let mut points = vec![at(0)];
        for step in 1..straights {
            let (last, here, next) = (points[points.len() - 1], at(step), at(step + 1));
            if turned(here - last, next - here).abs() > KINK {
                points.push(here);
            }
        }
        points.push(at(straights));
        points
    }
}

pub fn on_deck(layout: &ShipLayout, index: usize, path: &[Vec2]) -> Vec<Vec3> {
    let deck = layout.platforms[layout.railings[index].platform as usize].height;
    path.iter()
        .map(|at| axes::point_of(at.x, deck, at.y))
        .collect()
}

/// The radians from one way to the other.
fn turned(before: Vec2, after: Vec2) -> f64 {
    before.cross(after).atan2(before.dot(after))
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
    let turn = turned(at - ends(index)[1 - end], far - at);
    Some(Next {
        far,
        on: GoesOn { span, end: theirs },
        turn: if turn.abs() < 1e-3 { 0.0 } else { turn },
    })
}
