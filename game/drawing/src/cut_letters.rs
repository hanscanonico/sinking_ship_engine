//! Her name in raised letters along her bows and round her counter (ADR 0385).

use crate::axes;
use crate::fittings::{stand_scaled, Fittings};
use crate::hull_shape::HullShape;
use crate::livery;
use crate::ship_looks;
use glam::{Mat4, Vec3};
use sim::ship_layout::ShipLayout;

/// Metres; the words are her livery's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutLooks {
    pub bows: CutLine,
    /// Where along her the middle of the name on her bows is.
    pub bow_middle: f64,
    pub stern: CutLine,
    pub port_of: CutLine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutLine {
    pub high: f64,
    /// Its letters' heads under her white.
    pub under: f64,
    /// From one letter's middle to the next.
    pub apart: f64,
}

/// How far either side of a letter's middle her plating's facing is taken.
const REACH: f64 = 0.15;

/// How far forward of her taffrail her counter is looked for, and how far aside.
const COUNTER_LONG: f64 = 8.0;
const COUNTER_HALF: f64 = 6.0;
const ROUND_STEP: f64 = 0.05;

/// A point on her plating so far along (or aside) and so high; None past it.
type Face<'f> = dyn Fn(f64, f64) -> Option<Vec3> + 'f;

/// A letter a metre high set to `high`, its head at `top`, read with `right` to the right.
fn set(face: &Face, along: f64, top: f64, high: f64, right: Vec3) -> Option<Mat4> {
    let middle = top - high * 0.5;
    let run = face(along + REACH, middle)? - face(along - REACH, middle)?;
    let rise = face(along, middle + REACH)? - face(along, middle - REACH)?;
    let run = run * run.dot(right).signum();
    let outward = run.cross(rise).normalize();
    let up = (Vec3::Y - outward * outward.y).normalize();
    let foot = face(along, top - high * f64::from(up.y))?;
    let size = Vec3::splat(high as f32);
    Some(stand_scaled(foot, up.cross(outward), outward, up, size))
}

fn add(fittings: &mut Fittings, letter: char, place: Option<Mat4>) {
    let part = format!("letter_{}", letter.to_ascii_lowercase());
    if let Some(place) = place.filter(|_| fittings.kit().has(&part)) {
        fittings.add(part, place, false);
    }
}

fn bows(layout: &ShipLayout, shape: &HullShape, looks: &CutLooks, fittings: &mut Fittings) {
    let words = ship_looks::of(&layout.resource_name).scheme.bow;
    for way in [1, -1] {
        let face = |x: f64, y: f64| {
            let breadth = shape.breadth(x, y, way);
            (!breadth.is_nan()).then(|| axes::point_of(x, y, f64::from(way) * breadth))
        };
        for (letter, on) in spaced(words, looks.bows.apart) {
            let x = looks.bow_middle + on * f64::from(way);
            let top = livery::black_at(layout, x) - looks.bows.under;
            let right = axes::BOW * way as f32;
            add(fittings, letter, set(&face, x, top, looks.bows.high, right));
        }
    }
}

/// Each letter, and how far on it is read from the middle of them all.
fn spaced(words: &str, apart: f64) -> impl Iterator<Item = (char, f64)> + '_ {
    let middle = (words.chars().count() as f64 - 1.0) * 0.5;
    words
        .chars()
        .enumerate()
        .map(move |(index, letter)| (letter, (index as f64 - middle) * apart))
}

fn stern(
    layout: &ShipLayout,
    shape: &HullShape,
    words: &str,
    line: &CutLine,
    fittings: &mut Fittings,
) {
    let top = livery::black_at(layout, shape.stations[0]) - line.under;
    let face = |z: f64, y: f64| aft_of(shape, y, z).map(|x| axes::point_of(x, y, z));
    let round = Round::at(&|z| face(z, top - line.high * 0.5));
    for (letter, on) in spaced(words, line.apart) {
        let place = round
            .aside(on)
            .and_then(|z| set(&face, z, top, line.high, axes::STARBOARD));
        add(fittings, letter, place);
    }
}

/// How far round her counter from her centre line each breadth is.
struct Round(Vec<(f64, f64)>);

impl Round {
    fn at(face: &dyn Fn(f64) -> Option<Vec3>) -> Round {
        let mut round: Vec<(f64, f64)> = Vec::new();
        let mut last: Option<(Vec3, f64)> = None;
        for step in 0..=(COUNTER_HALF / ROUND_STEP) as usize {
            let z = step as f64 * ROUND_STEP;
            let Some(point) = face(z) else { break };
            let far = last.map_or(0.0, |(before, far)| far + f64::from(before.distance(point)));
            round.push((far, z));
            last = Some((point, far));
        }
        Round(round)
    }

    /// To port if under 0; None past what was measured.
    fn aside(&self, far: f64) -> Option<f64> {
        let within = |pair: &&[(f64, f64)]| (pair[0].0..=pair[1].0).contains(&far.abs());
        let pair = self.0.windows(2).find(within)?;
        let share = (far.abs() - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-9);
        Some((pair[0].1 + (pair[1].1 - pair[0].1) * share) * far.signum())
    }
}

/// Where her counter's plating stands so high and so far aside: her sections rise as they go aft.
fn aft_of(shape: &HullShape, y: f64, z: f64) -> Option<f64> {
    let (mut aft, mut fore) = (shape.stations[0], shape.stations[0] + COUNTER_LONG);
    let clear = |x: f64| underside(shape, x, z).is_none_or(|under| under > y);
    if clear(fore) || !clear(aft) {
        return None;
    }
    for _ in 0..40 {
        let middle = (aft + fore) * 0.5;
        if clear(middle) {
            aft = middle;
        } else {
            fore = middle;
        }
    }
    Some(fore)
}

/// The height her section at x first comes so far out; None where it never does.
fn underside(shape: &HullShape, x: f64, z: f64) -> Option<f64> {
    let fore = shape.fore(x);
    let side = usize::from(z < 0.0);
    let at = |station: usize| HullShape::under(&shape.lines[side][station], z.abs());
    let (from, to) = (shape.stations[fore - 1], shape.stations[fore]);
    let (aft, ahead) = (at(fore - 1)?, at(fore)?);
    Some(aft + (ahead - aft) * (x - from) / (to - from).max(1e-9))
}

pub fn dress(layout: &ShipLayout, shape: Option<&HullShape>, fittings: &mut Fittings) {
    let looks = ship_looks::of(&layout.resource_name);
    let (Some(cut), Some(shape)) = (looks.cut_letters.as_ref(), shape) else {
        return;
    };
    if !shape.torn_fore {
        bows(layout, shape, cut, fittings);
    }
    if !shape.torn_aft {
        stern(layout, shape, looks.scheme.stern, &cut.stern, fittings);
        stern(layout, shape, looks.scheme.port_of, &cut.port_of, fittings);
    }
}
