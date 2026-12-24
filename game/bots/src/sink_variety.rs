//! How she went, one way per sinking, so a census can tell whether her sinkings look alike.

use sim::sim_math::SimMath;
use sim::sinking::must_sink::Choice;
use sim::sinking::outcome_classifier::{Outcome, OutcomeClassifier};
use sim::sinking::sink_timeline::{EventKind, SinkTimeline};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Way {
    Capsized,
    Listed,
    ByTheHead,
    ByTheStern,
    Level,
    Aground,
    Afloat,
}

impl Way {
    pub fn name(self) -> &'static str {
        match self {
            Way::Capsized => "capsized",
            Way::Listed => "on her side",
            Way::ByTheHead => "by the head",
            Way::ByTheStern => "by the stern",
            Way::Level => "level",
            Way::Aground => "aground",
            Way::Afloat => "afloat",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sinking {
    /// How she lay halfway from her main deck under to gone (ADR 0166).
    pub way: Way,
    pub broke: bool,
    /// The weak spots she parted at, and the seconds.
    pub parted: Vec<(String, f64)>,
    /// Physics seconds; infinite when she never went.
    pub gone_at: f64,
    /// Degrees, the most until her main deck went under.
    pub most_trim: f64,
    pub most_heel: f64,
    pub labels: Vec<Outcome>,
    /// A mirrored wound counts its two sides.
    pub gashes: usize,
    /// Each wound's, the first drawn first.
    pub causes: Vec<String>,
    pub rung: i32,
    pub sure: bool,
    pub draws: i32,
    pub thrown: i32,
    pub bakes: i32,
}

impl Sinking {
    /// Under this much trim, and no list to speak of, she went level.
    pub const LEVEL_DEG: f64 = 8.0;

    pub const FAST_SECONDS: f64 = 1200.0;
    pub const SLOW_SECONDS: f64 = 3600.0;

    pub fn of(choice: &Choice) -> Sinking {
        let timeline = choice.timeline.as_ref().expect("a baked choice");
        let mut sinking = Self::of_timeline(timeline);
        sinking.gashes = choice.wounds.len().max(1);
        sinking.causes = choice
            .wounds
            .iter()
            .map(|wound| wound.cause.clone())
            .collect();
        sinking.rung = choice.rung;
        sinking.sure = choice.sure;
        sinking.draws = choice.draws;
        sinking.thrown = choice.thrown;
        sinking.bakes = choice.bakes;
        sinking
    }

    pub fn of_timeline(timeline: &Arc<SinkTimeline>) -> Sinking {
        let labels = OutcomeClassifier::labels(timeline);
        let gone_at = if timeline.is_gone() {
            timeline.gone_at
        } else {
            f64::INFINITY
        };
        let plunges = timeline
            .events
            .iter()
            .find(|happened| happened.kind == EventKind::Plunging)
            .map_or(gone_at, |happened| happened.seconds);
        let (mut most_trim, mut most_heel) = (0.0, 0.0);
        for frame in 0..timeline.count() {
            if timeline.times[frame as usize] > plunges {
                break;
            }

            let leans = OutcomeClassifier::leans_at(timeline, frame);
            most_trim = SimMath::max(most_trim, SimMath::abs(leans[0]));
            most_heel = SimMath::max(most_heel, SimMath::abs(leans[1]));
        }

        let last = timeline.times[timeline.count() as usize - 1];
        let halfway = SimMath::min((plunges + gone_at) * 0.5, last);
        let half = OutcomeClassifier::leans_at(timeline, timeline.frame_at(halfway));
        let has = |label: Outcome| labels.contains(&label);
        let list = SimMath::abs(half[1]);
        let way = if has(Outcome::Capsized) {
            Way::Capsized
        } else if has(Outcome::Aground) {
            Way::Aground
        } else if !timeline.is_gone() {
            Way::Afloat
        } else if list >= OutcomeClassifier::HEAVY_LIST_DEG && list > SimMath::abs(half[0]) {
            Way::Listed
        } else if half[0] >= Self::LEVEL_DEG {
            Way::ByTheHead
        } else if half[0] <= -Self::LEVEL_DEG {
            Way::ByTheStern
        } else {
            Way::Level
        };
        Sinking {
            way,
            broke: has(Outcome::BrokeInTwo) || has(Outcome::BrokeInThree),
            parted: (timeline.events.iter())
                .filter(|happened| happened.kind == EventKind::Parted)
                .map(|happened| (happened.name.clone(), happened.seconds))
                .collect(),
            gone_at,
            most_trim,
            most_heel,
            labels,
            gashes: 1,
            causes: Vec::new(),
            rung: 0,
            sure: false,
            draws: 0,
            thrown: 0,
            bakes: 0,
        }
    }

    /// What the census counts: how she lay going down, and whether she broke.
    pub fn told(&self) -> String {
        if self.broke {
            format!("{}, broke up", self.way.name())
        } else {
            self.way.name().to_string()
        }
    }

    pub fn pace(&self) -> &'static str {
        if self.gone_at <= Self::FAST_SECONDS {
            "fast"
        } else if self.gone_at <= Self::SLOW_SECONDS {
            "steady"
        } else {
            "slow"
        }
    }

    pub fn origin(&self) -> &'static str {
        if self.sure {
            "sure hit"
        } else if self.rung > 0 {
            "heavier rung"
        } else {
            "drawn"
        }
    }

    pub fn line(&self) -> String {
        format!(
            "{:<24} gone {:>6.0} s  trim {:>5.1}  heel {:>5.1}  gashes {}  {:<12} {}d {}t {}b  {}  {}",
            self.told(),
            self.gone_at,
            self.most_trim,
            self.most_heel,
            self.gashes,
            self.origin(),
            self.draws,
            self.thrown,
            self.bakes,
            OutcomeClassifier::told(&self.labels),
            self.causes.join("+")
        )
    }
}

/// Each seed's sinking on her own open sea or the scenario named, in the seeds' order.
pub fn census(
    ship: &str,
    setting: Option<&str>,
    seeds: &[i64],
    pool: &shoal_jobs::JobPool,
) -> Vec<Sinking> {
    use sim::sinking::must_sink::MustSink;
    use sim::sinking::SeaPhysics;
    use sim::{Fleet, SeedStreams};
    let root = crate::data_root();
    let fleet = Fleet::new(&root, None);
    let layout = fleet
        .layout(ship)
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no ship {ship}"));
    let structure = Arc::clone(layout.structure.as_ref().expect("her structure"));
    let scenario = match setting {
        Some(name) => fleet.setting(name),
        None => fleet.scenario(ship),
    };
    let scenario = Arc::new(
        scenario
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("her scenario"),
    );
    let sea = SeaPhysics::load_default(&root).unwrap_or_else(|error| panic!("{error}"));
    let sea = Arc::new(sea);
    pool.par_map(seeds, 1, |&seed| {
        let stream = SeedStreams::derive(seed, "sink");
        Sinking::of(&MustSink::choose(&structure, &scenario, &stream, &sea))
    })
}

/// The share of the census the commonest way takes.
pub fn top_share(sinkings: &[Sinking]) -> f64 {
    let mut ways: std::collections::BTreeMap<String, usize> = Default::default();
    for sinking in sinkings {
        *ways.entry(sinking.told()).or_default() += 1;
    }
    ways.values().copied().max().unwrap_or(0) as f64 / sinkings.len().max(1) as f64
}
