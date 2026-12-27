//! Her water as a shot has it (ADR 0369): how high it stands in her, where it falls, who wades it.

use super::cast::Extra;
use super::pace::Pace;
use super::spaces::On;
use crate::sinking::water::{Pour, Stands, Told, WADER_HEIGHT, WADER_RADIUS};
use drawing::axes::to_sim;
use drawing::flood_field::{Head, Wader};
use glam::Vec3;
use serde::Deserialize;

/// Seconds over which a wader's pace is measured.
const PACED: f64 = 0.05;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flood {
    /// A box in her, lowest corner and highest: every space of hers reaching into it.
    pub within: [[f32; 3]; 2],
    /// Along her and across, where its face is measured.
    pub by: [f32; 2],
    /// The shot's seconds, and metres over her main deck.
    pub stands: Vec<[f32; 2]>,
    #[serde(default)]
    pub lands: Vec<Lands>,
    #[serde(default)]
    pub dams: Vec<Dam>,
    #[serde(default)]
    pub bursts: Vec<Burst>,
}

/// The sea thrown in through a hole in her.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    pub from: f64,
    pub seconds: f64,
    /// The hole's middle.
    pub at: [f32; 3],
    pub toward: [f32; 3],
    /// Metres across it, and over.
    pub size: [f64; 2],
    /// Metres out it lands on the floor.
    pub carries: f64,
}

/// Water stood high over a box of her floor and let go: it runs down the deck as a wave.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dam {
    pub from: f64,
    pub seconds: f64,
    pub within: [[f32; 3]; 2],
    /// Metres over her main deck, by the box's middle.
    pub stands: f32,
    /// m/s that side of it comes on, as high there as it stood: a wall of water.
    #[serde(default)]
    pub goes: [f32; 3],
}

/// Water falling into it, beating it white.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lands {
    pub from: f64,
    pub seconds: f64,
    pub at: [f32; 3],
    /// m³ a second.
    pub flow: f64,
    /// m/s.
    pub speed: f64,
}

impl Flood {
    fn stands(&self, seconds: f64) -> Option<f32> {
        let seconds = seconds as f32;
        let first = self.stands.first()?;
        let mut now = first[1];
        for pair in self.stands.windows(2) {
            let ([from, was], [to, is]) = (pair[0], pair[1]);
            let share = ((seconds - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
            now += (is - was) * share;
        }
        Some(now)
    }
}

/// None for a shot that leaves her water to the match.
pub fn told(on: On, floods: &[Flood], extras: &[Extra], pace: &Pace, seconds: f64) -> Option<Told> {
    if on != On::Her || floods.is_empty() {
        return None;
    }
    let point = |at: [f32; 3]| to_sim(Vec3::from(at));
    let stands = floods.iter().filter_map(|flood| {
        let [x, z] = flood.by;
        Some(Stands {
            within: flood.within.map(point),
            face: point([x, flood.stands(seconds)?, z]),
        })
    });
    let falls = floods.iter().flat_map(|flood| &flood.lands);
    let falls = falls.filter(|fall| (fall.from..fall.from + fall.seconds).contains(&seconds));
    let dams = floods.iter().flat_map(|flood| &flood.dams);
    let dams = dams.filter(|dam| (dam.from..dam.from + dam.seconds).contains(&seconds));
    let heads = dams.map(|dam| {
        let [low, high] = dam.within.map(Vec3::from);
        let gone = Vec3::from(dam.goes) * (seconds - dam.from) as f32;
        let grown = [low + gone.min(Vec3::ZERO), high + gone.max(Vec3::ZERO)];
        Head {
            within: grown.map(to_sim),
            face: to_sim(((low + high) * 0.5).with_y(dam.stands) + gone),
            comes: to_sim(Vec3::from(dam.goes)),
        }
    });
    let bursts = floods.iter().flat_map(|flood| &flood.bursts);
    let bursts = bursts.filter(|burst| (burst.from..burst.from + burst.seconds).contains(&seconds));
    let pours = bursts.map(|burst| Pour {
        mouth: point(burst.at),
        forward: to_sim(Vec3::from(burst.toward).normalize_or(Vec3::X)),
        width: burst.size[0],
        deep: burst.size[1],
        thrown: burst.carries,
        since: pace.ran(seconds) - pace.ran(burst.from),
    });
    // Her water runs by the match's clock, its people by the shot's.
    let paced = PACED * pace.at(seconds);
    let wades = extras.iter().map(|extra| {
        let (was, is) = (extra.feet(seconds - PACED), extra.feet(seconds));
        Wader {
            feet: to_sim(is),
            vel: to_sim((is - was) / paced as f32),
            radius: WADER_RADIUS,
            height: WADER_HEIGHT,
        }
    });
    Some(Told {
        stands: stands.collect(),
        falls: falls.map(|f| (point(f.at), f.flow, f.speed)).collect(),
        waders: wades.collect(),
        heads: heads.collect(),
        pours: pours.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::reel::Shot;
    use super::*;

    fn shot(more: &str) -> Shot {
        serde_json::from_str(&format!(
            r#"{{"name": "a", "at": 1, "seconds": 4, "pace": 0.5, "eye": [[0, 0, 0]],
                "look": [[1, 0, 0]], "fov": [40, 40] {more}}}"#
        ))
        .expect("a shot")
    }

    #[test]
    fn its_water_rises_as_told_and_its_people_wade_it_at_their_own_pace() {
        let shot = shot(
            r#", "on": "her", "extras": [{"who": "a", "at": [0, 0, 0], "faces": 0,
                "walks": [{"from": 0, "seconds": 4, "to": [8, 0, 0]}]}],
                "floods": [{"within": [[0, 0, 0], [9, 3, 9]], "by": [4, 5],
                    "stands": [[1, 0.5], [3, 2.5], [4, 2.5]],
                    "lands": [{"from": 2, "seconds": 1, "at": [3, 0, 3], "flow": 1, "speed": 6}],
                    "dams": [{"from": 3, "seconds": 9, "within": [[7, -1, 0], [9, 1, 9]], "stands": 2,
                        "goes": [-2, 0, 0]}]}]"#,
        );
        let heads = |seconds| shot.water(seconds).expect("a flood").heads;
        assert!(heads(2.9).is_empty());
        let head = |seconds: f64| {
            let Head { within, face, .. } = heads(seconds)[0];
            (within[0].x, within[1].x, face.x, face.y)
        };
        assert_eq!(head(3.0), (7.0, 9.0, 8.0, 2.0));
        assert_eq!(head(4.0), (5.0, 9.0, 6.0, 2.0), "it does not come on");
        let face = |seconds| shot.water(seconds).expect("a flood").stands[0].face;
        assert_eq!([face(0.0).y, face(2.0).y, face(9.0).y], [0.5, 1.5, 2.5]);
        assert_eq!((face(0.0).x, face(0.0).z), (4.0, 5.0));
        let now = shot.water(2.0).expect("a flood");
        assert_eq!(now.falls.len(), 1);
        assert!(shot.water(3.5).expect("a flood").falls.is_empty());
        // 8 m in four of the shot's seconds, two of the match's.
        assert!(
            (4.0..5.5).contains(&now.waders[0].vel.x),
            "{:?}",
            now.waders
        );
    }

    #[test]
    fn a_shot_that_says_nothing_of_it_leaves_it_to_the_match() {
        assert!(shot("").water(1.0).is_none());
    }
}
