//! Her bulwarks: a deck's side plated under a teak cap, pillars to the deck over (ADR 0385).

use crate::axes;
use crate::balustrade;
use crate::hull_drawing;
use crate::hull_shape::HullShape;
use crate::livery;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::rail_paths::RailPaths;
use crate::railing_remains;
use crate::ship_drawing::DECK_THICKNESS;
use crate::ship_looks;
use glam::{Vec2 as GVec2, Vec3};
use sim::ship_layout::ShipLayout;
use sim::ship_railing::ShipRailing;
use sim::vec2::Vec2;

/// A deck of hers by its name, from one place along her to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub deck: &'static str,
    pub from: f64,
    pub to: f64,
}

/// From a bulwark's cap up to her side beyond it, the plate swept in a quarter round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub on: Stretch,
    /// Its head over the deck; None at the deck over it.
    pub up: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BulwarkLooks {
    pub plated: &'static [Stretch],
    pub sweeps: &'static [Sweep],
    /// Where her deck's edge shows as a deep white band.
    pub banded: &'static [Stretch],
}

/// The rules' `railing_height`, for what is drawn with no rules by.
pub const HIGH: f32 = 1.0;

/// Half the plate's thickness and the cap's sides, in metres.
const PLATE: f32 = 0.025;
const CAP_WIDE: f32 = 0.17;
const CAP_THICK: f32 = 0.055;
/// The bead under the cap, outboard.
const BEAD: f32 = 0.035;

/// How far the plate hangs down her deck's edge, over the ends of the beams under it.
pub(crate) const SKIRT: f32 = 0.36;
/// A deck's edge: how deep, how far out over the rail's line and in over the deck.
const BAND_DEEP: f32 = 0.34;
const BAND_OUT: f32 = 0.12;
const BAND_IN: f32 = 0.17;
const BAND_OVER: f32 = 0.012;

/// Iron stays inside: how far apart, how thick, how far in their feet, how far under the cap.
const STAY_EVERY: f32 = 1.4;
const STAY: f32 = 0.035;
const STAY_IN: f32 = 0.34;
const STAY_UNDER: f32 = 0.22;

const PILLAR: f32 = 0.12;
const PILLAR_FOOT: f32 = 0.2;
const PILLAR_FOOT_THICK: f32 = 0.03;
/// Two spans' ends nearer than this share a pillar, and a span shorter than it has none.
const PILLAR_APART: f64 = 0.8;
/// A deck over the rail within this holds a pillar.
pub(crate) const OVERHEAD: std::ops::Range<f64> = 1.5..3.3;

const SWEEP_STEPS: usize = 14;
/// How far its head runs on into her side, that no gap shows between.
const SWEEP_ON: f32 = 0.05;

/// What a torn plate leaves along her deck's edge, no higher than a body steps.
const TORN_EVERY: f32 = 0.22;
const TORN_LEAST: f32 = 0.03;
const TORN_MOST: f32 = 0.15;
const TORN_ROWS: usize = 5;

/// How far out past a rail her shell is its bulwark's foot, asked so far under the deck.
const SHELL_OUT: std::ops::Range<f64> = 0.05..0.95;
const SHELL_UNDER: f64 = 0.06;
/// Where her shell steps down its higher part may end this far short of the rail's end.
const SHELL_PAST: f64 = 0.4;

/// A line along her deck: `at` counts metres along it, over the deck and outboard.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    pub from: Vec3,
    pub along: Vec3,
    pub out: Vec3,
    pub length: f32,
}

impl Line {
    /// Its outboard side the one `toward` points to.
    pub fn between(from: Vec3, to: Vec3, toward: Vec3) -> Option<Line> {
        let length = (to - from).length();
        if length < 1e-3 {
            return None;
        }
        let along = (to - from) / length;
        let across = along.cross(Vec3::Y);
        let out = across * if across.dot(toward) < 0.0 { -1.0 } else { 1.0 };
        Some(Line {
            from,
            along,
            out,
            length,
        })
    }

    pub fn at(&self, along: f32, over: f32, out: f32) -> Vec3 {
        self.from + self.along * along + Vec3::Y * over + self.out * out
    }

    /// An upright face over both ways of it, `out` from it, facing outboard or in.
    pub fn plate(&self, mesh: &mut MeshBuilder, run: [f32; 2], rise: [f32; 2], out: f32, way: f32) {
        self.leaning(mesh, run, [[rise[0]; 2], [rise[1]; 2]], out, way);
    }

    /// The same between two edges, low and high, that rise or fall along it.
    fn leaning(
        &self,
        mesh: &mut MeshBuilder,
        run: [f32; 2],
        [low, high]: [[f32; 2]; 2],
        out: f32,
        way: f32,
    ) {
        mesh.quad(
            ShipPaint::House.index(),
            self.at(run[0], low[0], out),
            self.at(run[1], low[1], out),
            self.at(run[1], high[1], out),
            self.at(run[0], high[0], out),
            self.out * way,
        );
    }

    pub fn boxed(
        &self,
        mesh: &mut MeshBuilder,
        paint: ShipPaint,
        run: [f32; 2],
        rise: [f32; 2],
        across: [f32; 2],
    ) {
        let middle = |of: [f32; 2]| (of[0] + of[1]) * 0.5;
        let half = |of: [f32; 2]| (of[1] - of[0]) * 0.5;
        mesh.block(
            paint.index(),
            self.at(middle(run), middle(rise), middle(across)),
            self.out * half(across),
            Vec3::Y * half(rise),
            self.along * half(run),
        );
    }

    /// Its run from one of its ends `into` it.
    fn end_run(&self, end: usize, into: f32) -> [f32; 2] {
        if end == 0 {
            [0.0, into]
        } else {
            [self.length - into, self.length]
        }
    }
}

/// Her side's paint carried on up a plate that stands on her shell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Skin {
    /// Its uv at the deck, at the line's two ends.
    place: [GVec2; 2],
    /// Where her black ends at the line's two ends, over the deck; her gilt lies on it.
    black: [f32; 2],
    gilt: f32,
}

/// A plate's outboard face: white, or as her side under it is painted.
fn outside(
    mesh: &mut MeshBuilder,
    line: &Line,
    skin: Option<&Skin>,
    run: [f32; 2],
    [low, high]: [[f32; 2]; 2],
    out: f32,
) {
    let Some(skin) = skin else {
        line.leaning(mesh, run, [low, high], out, 1.0);
        return;
    };
    let share = run.map(|at| at / line.length);
    let black = share.map(|share| skin.black[0] + (skin.black[1] - skin.black[0]) * share);
    let white = black.map(|top| top + skin.gilt);
    for (paint, foot, head) in [
        (ShipPaint::Hull, low, black),
        (ShipPaint::Gilt, black, white),
        (ShipPaint::House, white, high),
    ] {
        let foot = [0, 1].map(|end| foot[end].clamp(low[end], high[end]));
        let head = [0, 1].map(|end| head[end].clamp(foot[end], high[end]));
        if (0..2).all(|end| head[end] - foot[end] < 1e-4) {
            continue;
        }
        if paint == ShipPaint::House {
            line.leaning(mesh, run, [foot, head], out, 1.0);
            continue;
        }
        let corners = [(0, foot[0]), (1, foot[1]), (1, head[1]), (0, head[0])];
        let points = corners.map(|(end, over)| line.at(run[end], over, out));
        let places = corners.map(|(end, over)| {
            skin.place[0].lerp(skin.place[1], share[end]) + GVec2::new(0.0, over)
        });
        mesh.with_outdoors(true, |mesh| {
            for half in [[0, 1, 2], [0, 2, 3]] {
                mesh.curved(
                    paint.index(),
                    half.map(|at| points[at]),
                    [line.out; 3],
                    half.map(|at| places[at]),
                );
            }
        });
    }
}

/// Plate swept from a cap's height at `foot` up to `top` at `head`, both along `line`.
pub(crate) fn sweep(
    mesh: &mut MeshBuilder,
    line: &Line,
    skin: Option<&Skin>,
    [foot, head]: [f32; 2],
    [low, cap, top]: [f32; 3],
    half: f32,
) {
    let place = |step: usize| {
        let share = step as f32 / SWEEP_STEPS as f32;
        let rise = top - (top - cap) * (1.0 - share * share).max(0.0).sqrt();
        (foot + (head - foot) * share, rise)
    };
    for step in 0..SWEEP_STEPS {
        let ((x0, y0), (x1, y1)) = (place(step), place(step + 1));
        let ((from, one), (to, two)) = if x0 < x1 {
            ((x0, y0), (x1, y1))
        } else {
            ((x1, y1), (x0, y0))
        };
        let rise = [[low; 2], [one, two]];
        outside(mesh, line, skin, [from, to], rise, half);
        line.leaning(mesh, [from, to], rise, -half, -1.0);
        let edge = (line.at(x1, y1, 0.0) - line.at(x0, y0, 0.0)).cross(line.out);
        let over = if edge.y < 0.0 { -edge } else { edge };
        mesh.quad(
            ShipPaint::House.index(),
            line.at(x0, y0, -half),
            line.at(x0, y0, half),
            line.at(x1, y1, half),
            line.at(x1, y1, -half),
            over.normalize_or(Vec3::Y),
        );
    }
}

/// A sweep a span draws, along a line of its own: foot, head and how high it comes.
struct Swept {
    line: Line,
    skin: Option<Skin>,
    run: [f32; 2],
    top: f32,
}

struct Span {
    /// One on another, round her side's curve.
    lines: Vec<(Line, Option<Skin>)>,
    /// Its plate hangs down her deck's edge, where nothing stands past it.
    overlooks: bool,
    /// The deckhead over its first end and its last, over its own deck.
    pillars: [Option<f32>; 2],
    sweep: Option<Swept>,
}

/// Her plated spans by her railings' numbers.
pub struct Bulwarks {
    spans: Vec<Option<Span>>,
}

/// Whether a deck of the railing's height goes on past it.
fn overlooks(layout: &ShipLayout, railing: &ShipRailing) -> bool {
    const PAST: f64 = 0.3;
    let deck = layout.platforms[railing.platform as usize].height;
    let past = (railing.from + railing.to) * 0.5 + railing_remains::outward(layout, railing) * PAST;
    !layout
        .platforms
        .iter()
        .any(|p| (p.height - deck).abs() < 0.1 && p.area.has_point(past))
}

/// Whether its deck goes on again past a gap: round a ladderway through it, an open rail.
fn rounds_a_ladderway(layout: &ShipLayout, railing: &ShipRailing) -> bool {
    const LONGEST: usize = 16;
    const STEP: f64 = 0.25;
    let deck = layout.platforms[railing.platform as usize].height;
    let middle = (railing.from + railing.to) * 0.5;
    let out = railing_remains::outward(layout, railing);
    (1..=LONGEST).any(|step| {
        let past = middle + out * (step as f64 * STEP);
        layout
            .platforms
            .iter()
            .any(|p| (p.height - deck).abs() < 0.1 && p.area.has_point(past))
    })
}

/// The underside of the lowest deck over a place, over the railing's own.
fn overhead(layout: &ShipLayout, deck: f64, at: Vec2) -> Option<f32> {
    layout
        .platforms
        .iter()
        .filter(|p| OVERHEAD.contains(&(p.height - deck)) && p.area.grow(0.05).has_point(at))
        .map(|p| (p.height - deck) as f32 - DECK_THICKNESS)
        .min_by(f32::total_cmp)
}

fn holds(stretches: &[Stretch], layout: &ShipLayout, railing: &ShipRailing) -> bool {
    let deck = layout.platforms[railing.platform as usize].name.as_str();
    let along = (railing.from.x + railing.to.x) * 0.5;
    stretches
        .iter()
        .any(|s| s.deck == deck && (s.from..=s.to).contains(&along))
        && balustrade::rooms_of(layout, railing).next().is_none()
}

/// Her side where a bulwark stands on it.
struct Side<'a> {
    layout: &'a ShipLayout,
    shell: HullShape,
}

impl Side<'_> {
    /// A rail's place moved out onto her shell, where that comes up to the deck beside it.
    fn out(&self, deck: f64, at: Vec2) -> Option<Vec2> {
        let way = if at.y < 0.0 { -1 } else { 1 };
        let breadth = [0.0, -SHELL_PAST, SHELL_PAST]
            .iter()
            .map(|by| self.shell.breadth(at.x + by, deck - SHELL_UNDER, way))
            .find(|breadth| breadth.is_finite())?;
        SHELL_OUT
            .contains(&(breadth - at.y.abs()))
            .then(|| Vec2::new(at.x, (breadth - PLATE as f64) * way as f64))
    }

    fn line(&self, deck: f64, ends: [Vec2; 2], toward: Vec2) -> Option<(Line, Option<Skin>)> {
        let shelled = ends.map(|at| self.out(deck, at));
        let [from, to] = [0, 1].map(|end| shelled[end].unwrap_or(ends[end]));
        let run = to - from;
        // Round a step of the deck's edge too, whose own rail looks fore or aft.
        let along_her = shelled.iter().all(Option::is_some) && run.x.abs() > run.y.abs();
        let toward = if along_her {
            Vec2::new(0.0, from.y.signum())
        } else {
            toward
        };
        let line = Line::between(
            axes::point_of(from.x, deck, from.y),
            axes::point_of(to.x, deck, to.y),
            axes::point_of(toward.x, 0.0, toward.y),
        )?;
        let skin = along_her.then(|| self.skin(deck, [from, to])).flatten();
        Some((line, skin))
    }

    fn skin(&self, deck: f64, ends: [Vec2; 2]) -> Option<Skin> {
        let white = livery::scheme(&self.layout.resource_name).white_line?;
        let waterline = self.layout.structure.as_deref()?.waterline_y;
        let boot = waterline + hull_drawing::BOOT_ABOVE;
        let place = |at: Vec2| {
            let way = if at.y < 0.0 { -1 } else { 1 };
            let v = hull_drawing::paint_v(&self.shell, at.x, deck, way, boot);
            GVec2::new(self.shell.paint_u(at.x) as f32, v as f32)
        };
        let black = |at: Vec2| (waterline + white.over_water(at.x) - white.gilt - deck) as f32;
        Some(Skin {
            place: ends.map(place),
            black: ends.map(black),
            gilt: white.gilt as f32,
        })
    }
}

/// Over her after ends stand open rails: a bulwark shuts out what is ahead and beside.
fn faces_aft(lines: &[(Line, Option<Skin>)]) -> bool {
    let way: Vec3 = lines.iter().map(|(line, _)| line.out * line.length).sum();
    way.normalize_or_zero().dot(axes::BOW) < -0.5
}

fn looks_of(layout: &ShipLayout) -> Option<&'static BulwarkLooks> {
    ship_looks::of(&layout.resource_name).bulwarks.as_ref()
}

/// Whether her open rails have a teak top rail over iron rods.
pub fn has_teak_rails(layout: &ShipLayout) -> bool {
    looks_of(layout).is_some()
}

impl Bulwarks {
    pub fn of(layout: &ShipLayout, paths: &RailPaths) -> Bulwarks {
        let mut spans: Vec<Option<Span>> = Vec::new();
        let Some(looks) = looks_of(layout) else {
            return Bulwarks { spans };
        };
        let side = Side {
            layout,
            shell: HullShape::of(layout),
        };
        let mut stood: Vec<(f64, Vec2)> = Vec::new();
        for (index, railing) in layout.railings.iter().enumerate() {
            let deck = layout.platforms[railing.platform as usize].height;
            let toward = railing_remains::outward(layout, railing);
            let path = paths.path(index);
            let lines: Vec<_> = if holds(looks.plated, layout, railing) {
                path.windows(2)
                    .filter_map(|ends| side.line(deck, [ends[0], ends[1]], toward))
                    .collect()
            } else {
                Vec::new()
            };
            let overlooks = overlooks(layout, railing);
            let open = overlooks && (faces_aft(&lines) || rounds_a_ladderway(layout, railing));
            if lines.is_empty() || open {
                spans.push(None);
                continue;
            }
            let long = (railing.to - railing.from).length() >= PILLAR_APART;
            let pillars = [path[0], path[path.len() - 1]].map(|at| {
                let shared = stood
                    .iter()
                    .any(|(on, by)| (on - deck).abs() < 0.1 && by.distance_to(at) < PILLAR_APART);
                let head = overhead(layout, deck, at).filter(|_| long && !shared)?;
                stood.push((deck, at));
                Some(head)
            });
            spans.push(Some(Span {
                lines,
                overlooks,
                pillars,
                sweep: swept(looks, &side, railing),
            }));
        }
        Bulwarks { spans }
    }

    fn span(&self, index: usize) -> Option<&Span> {
        self.spans.get(index).and_then(Option::as_ref)
    }

    pub fn stands(&self, index: usize) -> bool {
        self.span(index).is_some()
    }

    /// False: an open rail, left to `Rails`.
    pub fn draw(&self, mesh: &mut MeshBuilder, index: usize, railing_height: f64) -> bool {
        let Some(span) = self.span(index) else {
            return false;
        };
        let high = railing_height as f32;
        let under = high - CAP_THICK;
        for (piece, (line, skin)) in span.lines.iter().enumerate() {
            // Past its ends by its own thickness: two plates meet at a corner.
            let run = [-PLATE, line.length + PLATE];
            let rise = [[span.skirt(skin.as_ref()); 2], [under; 2]];
            outside(mesh, line, skin.as_ref(), run, rise, PLATE);
            line.plate(mesh, run, [0.0, under], -PLATE, -1.0);
            let cap = [-CAP_WIDE * 0.3, line.length + CAP_WIDE * 0.3];
            let across = [-CAP_WIDE * 0.5, CAP_WIDE * 0.5];
            line.boxed(mesh, ShipPaint::Joinery, cap, [under, high], across);
            if skin.is_none_or(|skin| skin.black[0] < under) {
                let bead = [PLATE, PLATE + BEAD];
                line.boxed(mesh, ShipPaint::House, run, [under - BEAD, under], bead);
            }

            // Of the short pieces round a curve only some have one.
            let least = usize::from((index + piece).is_multiple_of(3));
            let stays = ((line.length / STAY_EVERY).round() as usize).max(least);
            for stay in 0..stays {
                let at = line.length * (stay as f32 + 0.5) / stays as f32;
                let head = line.at(at, under - STAY_UNDER, -PLATE);
                let foot = line.at(at, 0.0, -STAY_IN);
                mesh.rod(ShipPaint::Rail.index(), foot, head, STAY, 8);
            }
        }
        let [first, last] = [0, span.lines.len() - 1].map(|at| &span.lines[at].0);
        for (line, along, top) in [
            (first, 0.0, span.pillars[0]),
            (last, last.length, span.pillars[1]),
        ] {
            if let Some(top) = top {
                pillar(mesh, line, along, high, top);
            }
        }
        if let Some(swept) = &span.sweep {
            let rise = [under, high, swept.top];
            sweep(
                mesh,
                &swept.line,
                swept.skin.as_ref(),
                swept.run,
                rise,
                PLATE,
            );
        }
        true
    }

    /// As `draw`, of a span torn away; `held` is the bits `railing_remains::held` gives.
    pub fn remains(
        &self,
        mesh: &mut MeshBuilder,
        index: usize,
        held: i32,
        railing_height: f64,
    ) -> bool {
        let Some(span) = self.span(index) else {
            return false;
        };
        let under = railing_height as f32 - CAP_THICK;
        let ragged = |at: f32| {
            let share = ((at * 7.3 + index as f32 * 2.1).sin() * 0.6
                + (at * 17.9 + index as f32).sin() * 0.4)
                .abs();
            TORN_LEAST + (TORN_MOST - TORN_LEAST) * share
        };
        let mut before = 0.0;
        for (line, skin) in &span.lines {
            let skirt = span.skirt(skin.as_ref());
            let pieces = (line.length / TORN_EVERY).ceil().max(1.0) as usize;
            for piece in 0..pieces {
                let run = [piece, piece + 1].map(|k| line.length * k as f32 / pieces as f32);
                let top = run.map(|at| ragged(before + at));
                outside(mesh, line, skin.as_ref(), run, [[skirt; 2], top], PLATE);
                line.leaning(mesh, run, [[0.0; 2], top], -PLATE, -1.0);
            }
            before += line.length;
        }

        let reach = (railing_remains::STUB as f32).min(before * railing_remains::STUB_SHARE as f32);
        let ends = [0, span.lines.len() - 1].map(|at| &span.lines[at]);
        for (end, (line, skin)) in ends.into_iter().enumerate() {
            if held & (1 << end) == 0 {
                continue;
            }
            for row in 0..TORN_ROWS {
                let rise = [row, row + 1].map(|k| [under * k as f32 / TORN_ROWS as f32; 2]);
                let share = 0.35 + 0.65 * ragged(row as f32 + end as f32 * 3.0) / TORN_MOST;
                let run = line.end_run(end, reach * share);
                outside(mesh, line, skin.as_ref(), run, rise, PLATE);
                line.leaning(mesh, run, rise, -PLATE, -1.0);
            }
            line.boxed(
                mesh,
                ShipPaint::Joinery,
                line.end_run(end, reach * 0.8),
                [under, under + CAP_THICK],
                [-CAP_WIDE * 0.5, CAP_WIDE * 0.5],
            );
        }
        true
    }
}

impl Span {
    /// On her shell a plate stands on her side's own top.
    fn skirt(&self, skin: Option<&Skin>) -> f32 {
        if self.overlooks && skin.is_none() {
            -SKIRT
        } else {
            0.0
        }
    }
}

fn swept(looks: &BulwarkLooks, side: &Side, railing: &ShipRailing) -> Option<Swept> {
    let layout = side.layout;
    let on = &layout.platforms[railing.platform as usize];
    let run = railing.to.x - railing.from.x;
    if run.abs() < 1e-3 || (railing.from.y - railing.to.y).abs() > 1e-6 {
        return None;
    }
    // The span its head stands on draws it whole, however far past that span its foot runs out.
    let along = |x: f64| ((x - railing.from.x) * run.signum()) as f32;
    let sweep = looks.sweeps.iter().find(|sweep| {
        sweep.on.deck == on.name && (0.0..=run.abs() as f32).contains(&along(sweep.on.to))
    })?;
    let Stretch { from, to, .. } = sweep.on;
    let top = match sweep.up {
        Some(up) => up as f32,
        None => overhead(
            layout,
            on.height,
            Vec2::new((from + to) * 0.5, railing.from.y),
        )?,
    };
    let toward = railing_remains::outward(layout, railing);
    let (line, skin) = side.line(on.height, [railing.from, railing.to], toward)?;
    let [foot, head] = [along(from), along(to)];
    Some(Swept {
        line,
        skin,
        run: [foot, head + SWEEP_ON * (head - foot).signum()],
        top,
    })
}

fn pillar(mesh: &mut MeshBuilder, line: &Line, along: f32, from: f32, top: f32) {
    let white = ShipPaint::Rail.index();
    mesh.rod(
        white,
        line.at(along, from, 0.0),
        line.at(along, top, 0.0),
        PILLAR,
        12,
    );
    let half = PILLAR_FOOT * 0.5;
    for rise in [
        [from, from + PILLAR_FOOT_THICK],
        [top - PILLAR_FOOT_THICK, top],
    ] {
        line.boxed(
            mesh,
            ShipPaint::Rail,
            [along - half, along + half],
            rise,
            [-half, half],
        );
    }
}

/// The deep white edges of her decks, over their stepped pieces' corners; part of her body.
pub fn bands(mesh: &mut MeshBuilder, layout: &ShipLayout) {
    let Some(looks) = looks_of(layout) else {
        return;
    };
    let paths = RailPaths::of(layout);
    for (index, railing) in layout.railings.iter().enumerate() {
        if !holds(looks.banded, layout, railing) || !overlooks(layout, railing) {
            continue;
        }
        let out = railing_remains::outward(layout, railing);
        let toward = axes::point_of(out.x, 0.0, out.y);
        for ends in paths.points(layout, index).windows(2) {
            let Some(line) = Line::between(ends[0], ends[1], toward) else {
                continue;
            };
            let run = [-BAND_OUT * 0.4, line.length + BAND_OUT * 0.4];
            line.boxed(
                mesh,
                ShipPaint::House,
                run,
                [-BAND_DEEP, BAND_OVER],
                [-BAND_IN, BAND_OUT],
            );
        }
    }
}
