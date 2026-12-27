//! What a frame of the film, or its log, reads of a shot.

use super::reel::{Lamp, Shot};
use super::spaces::{placed, Hers, On, Set};
use super::{cast, looks, COOLED, FILAMENT};
use crate::her_lights::ids;
use drawing::sprites::Sprite;
use glam::{Mat4, Vec3};
use shoal_render::{kelvin, LightKind, LightShadow, LocalLight, LAYER_INSIDE, LAYER_OPEN_AIR};
use sim::ticks::Ticks;

/// Of each of its extras, `Acted::nearest`: looked for along the whole shot, its eye and theirs.
pub(crate) fn nearest(shot: &Shot, set: &Set, hers: &Hers) -> Vec<f32> {
    const LOOKS: u8 = 12;
    let looks = (0..=LOOKS).map(|look| {
        let seconds = shot.seconds * f64::from(look) / f64::from(LOOKS);
        (seconds, shot.camera(seconds, set))
    });
    let looks: Vec<_> = looks.collect();
    let of = |one: &cast::Extra| {
        let (on, her) = hers.space(shot.on, one.piece, one.rides);
        let off = looks.iter().map(|(seconds, eye)| {
            one.eyes(*seconds, on, her).distance(eye.position) * (eye.fov_y * 0.5).tan()
        });
        off.fold(f32::MAX, f32::min)
    };
    shot.extras.iter().map(of).collect()
}

/// A shot's frames, each in seconds, as one line of a log.
pub(crate) fn frames_told(frames: &mut [f64]) -> String {
    let along = by_parts(frames);
    frames.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let index = (share * frames.len() as f64) as usize;
        1e3 * frames[index.min(frames.len() - 1)]
    };
    if frames.is_empty() {
        return "no frames".into();
    }
    let late = frames.iter().filter(|&&seconds| seconds > 1.0 / 30.0);
    format!(
        "{} frames: median {:.1} ms, p95 {:.1} ms, worst {:.1} ms, {} over 33 ms; along it {along}",
        frames.len(),
        at(0.5),
        at(0.95),
        at(1.0),
        late.count()
    )
}

/// The mean of its frames in milliseconds in each part of a shot, one after another.
pub(crate) fn by_parts(frames: &[f64]) -> String {
    const PARTS: usize = 10;
    let part = frames.iter().sum::<f64>() / PARTS as f64;
    let (mut gone, mut counts) = (0.0, [0u32; PARTS]);
    for seconds in frames {
        counts[((gone / part) as usize).min(PARTS - 1)] += 1;
        gone += seconds;
    }
    let mean = |count: u32| format!("{:.0}", 1e3 * part / f64::from(count.max(1)));
    counts.map(mean).join(" ")
}

/// Whether what has its middle `at` in her space is struck from the set.
pub(crate) fn cleared(boxes: &[[[f32; 3]; 2]], at: Vec3) -> bool {
    let within = |[low, high]: &[[f32; 3]; 2]| {
        at.cmpge(Vec3::from(*low)).all() && at.cmple(Vec3::from(*high)).all()
    };
    boxes.iter().any(within)
}

/// A splash or a puff thins out as the eye comes into it: on the lens it would be one smear.
pub(crate) fn clear_of_the_lens(grains: &mut [Sprite], eye: Vec3) {
    for grain in grains {
        let off = grain.at.distance(eye) / (1.5 + 3.0 * grain.size);
        grain.fade *= ((off - 0.35) / 0.65).clamp(0.0, 1.0);
    }
}

/// How much of itself a lamp gives: all of it on the first frame of a shot it is lit in.
pub(crate) fn glows(lit: Option<[f64; 2]>, seconds: f64) -> f32 {
    let Some([from, to]) = lit else {
        return 1.0;
    };
    let since = |at: f64| ((seconds - at) / FILAMENT).clamp(0.0, 1.0) as f32;
    let up = if from > 0.0 { since(from) } else { 1.0 };
    up * (1.0 - since(to))
}

pub(crate) fn lit(
    index: usize,
    lamp: &Lamp,
    (on, her): (On, Mat4),
    seconds: f64,
) -> Option<LocalLight> {
    let glows = glows(lamp.lit, seconds);
    if glows <= 0.0 {
        return None;
    }
    let position = placed(on, lamp.at, her);
    let toward = lamp.toward.map(|at| placed(on, at, her) - position);
    let edge = (lamp.spread.clamp(1.0, 170.0) * 0.5).to_radians();
    let flicker = looks::flicker(seconds + index as f64 * 7.3) * lamp.flickers;
    Some(LocalLight {
        id: ids::film(index),
        kind: match toward {
            Some(_) => LightKind::Spot {
                inner_cos: (edge * 0.35).cos(),
                outer_cos: edge.cos(),
            },
            None => LightKind::Point,
        },
        position,
        direction: toward.map_or(Vec3::NEG_Y, |way| way.normalize_or(Vec3::NEG_Y)),
        color: kelvin(lamp.kelvin * (COOLED + (1.0 - COOLED) * glows)),
        intensity: lamp.candela * (1.0 - flicker) * glows,
        range: lamp.range,
        radius: lamp.globe,
        shadow: lamp.casts.then(|| LightShadow {
            frame: match on {
                On::Sea => glam::Quat::IDENTITY,
                On::Her => her.to_scale_rotation_translation().1,
            },
            // Drawn anew each tick: whoever it lights moves.
            version: (seconds.max(0.0) * f64::from(Ticks::RATE)) as u64,
            people: true,
        }),
        layers: LAYER_INSIDE | LAYER_OPEN_AIR,
        bounces: false,
    })
}
