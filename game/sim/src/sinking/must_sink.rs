//! Every draw comes before the accepted bake, so the sinking stays pure in (ship, scenario, seed).

use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::sink_scenario::SinkScenario;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hit_mapper::HitMapper;
use crate::sinking::hydrostatics::Hydrostatics;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::level_hull::LevelHull;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_motion::Lift;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_opening::{OpeningKind, OpeningStart};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_bake::SinkBake;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::sink_timeline;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::sinking::sink_timeline::TimelineEnd;
use std::sync::Arc;

/// Places in SinkTimeline.Origin, floats as bits; a still sea's ends at Width, as before waves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Origin {
    #[default]
    Draws = 0,
    Thrown = 1,
    Bakes = 2,
    Rung = 3,
    Sure = 4,
    Moment = 5,
    Start = 6,
    Width = 7,
    WaveHeight = 8,
}

impl Origin {
    pub const COUNT: i32 = 9;

    pub fn from_i32(value: i32) -> Option<Origin> {
        match value {
            0 => Some(Origin::Draws),
            1 => Some(Origin::Thrown),
            2 => Some(Origin::Bakes),
            3 => Some(Origin::Rung),
            4 => Some(Origin::Sure),
            5 => Some(Origin::Moment),
            6 => Some(Origin::Start),
            7 => Some(Origin::Width),
            8 => Some(Origin::WaveHeight),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Choice {
    pub hit: Option<Arc<IcebergHit>>,
    /// Every wound, the hit first; empty for a lone hit.
    pub wounds: Vec<Arc<IcebergHit>>,
    pub damage: Option<Arc<HitDamage>>,
    pub timeline: Option<Arc<SinkTimeline>>,
    pub draws: i32,
    /// By the quick check.
    pub thrown: i32,
    /// The accepted one's among them.
    pub bakes: i32,
    /// 0 for none.
    pub rung: i32,
    pub sure: bool,
    /// Baked by the host (Replay): drawn again here, never baked.
    pub received: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
enum Source {
    #[default]
    Given = 0,
    Drawing = 1,
    Rungs = 2,
    Sure = 3,
    Out = 4,
}

/// Bakes run in turn or side by side give the same choice to the bit; one thread asks at a time.
#[derive(Clone, Debug)]
pub struct Choosing {
    structure: Arc<ShipStructure>,
    scenario: Arc<SinkScenario>,
    stream: Option<SimRng>,
    sea: Arc<SeaPhysics>,
    bands: Arc<HitBands>,
    hull: Arc<LevelHull>,
    motion: Option<Shared<ShipMotion>>,
    source: Source,
    /// As it stands were every bake so far to leave her afloat.
    draws: i32,
    thrown: i32,
    baked: i32,
    last_hit: Option<Arc<IcebergHit>>,
    last_wounds: Vec<Arc<IcebergHit>>,
    last_damage: Option<Arc<HitDamage>>,
    rung: i32,
    weighted: Option<Arc<IcebergHit>>,
    rung_baked: bool,
    /// Drawn after the first hit's draws: every hit's damage is struck in it.
    wave_height: f64,
    bakes: Vec<Bake>,
    weighed: i32,
    /// One handed back is taken, so none after it is made.
    taking: bool,
    working: Option<usize>,
    chosen: Option<Arc<Choice>>,
    /// Work's, and those of the bakes handed back.
    steps: i64,
}

impl Choosing {
    /// No stream for an explicit hit.
    pub fn new(
        structure: Arc<ShipStructure>,
        scenario: Arc<SinkScenario>,
        sink_stream: Option<SimRng>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        let bands = scenario
            .hit
            .clone()
            .unwrap_or_else(|| Arc::new(HitBands::default()));
        let hull = Arc::new(LevelHull::new(&structure.sections));
        let mut source = Source::Drawing;
        let mut motion = None;
        if scenario.explicit_hit.is_some() {
            source = Source::Given;
        } else {
            let own = structure.total_mass() / sea.sea_density;
            motion = Some(Shared::new(ShipMotion::new(
                &structure,
                &sea,
                hull.height_of(own),
                f64::INFINITY,
            )));
        }

        Choosing {
            structure,
            scenario,
            stream: sink_stream,
            sea,
            bands,
            hull,
            motion,
            source,
            draws: 0,
            thrown: 0,
            baked: 0,
            last_hit: None,
            last_wounds: Vec::new(),
            last_damage: None,
            rung: 0,
            weighted: None,
            rung_baked: false,
            wave_height: 0.0,
            bakes: Vec::new(),
            weighed: 0,
            taking: false,
            working: None,
            chosen: None,
            steps: 0,
        }
    }

    /// First any bake made and not handed back, from where it was left; whether it is done.
    pub fn work(&mut self, steps: i64) -> bool {
        let mut left = steps;
        while self.chosen.is_none() && left > 0 {
            if self.working.is_none() {
                let found = match self.unfinished() {
                    Some(at) => Some(at),
                    None => self.next_at(),
                };
                self.working = found;
            }

            let Some(at) = self.working else {
                break;
            };

            let working = &mut self.bakes[at];
            let before = working.steps();
            working.run(left);
            let taken = (working.steps() - before) as i64;
            left -= taken;
            self.steps += taken;
            if !working.is_done() {
                break;
            }

            self.working = None;
            self.weigh(at);
        }

        self.chosen.is_some()
    }

    pub fn is_done(&self) -> bool {
        self.chosen.is_some()
    }

    pub fn steps(&self) -> i64 {
        self.steps
    }

    pub fn choice(&self) -> Option<Arc<Choice>> {
        self.chosen.clone()
    }

    /// To be run to its end and handed back (Baked); none once chosen, taking, or out of bakes.
    #[expect(
        clippy::should_implement_trait,
        reason = "C#'s Choosing.Next: one bake handed out, no iterator"
    )]
    pub fn next(&mut self) -> Option<Bake> {
        self.next_at().map(|at| self.bakes[at].clone())
    }

    /// In any order: weighed once every bake before it has been; one not over is left to Work().
    pub fn baked(&mut self, bake: Bake) {
        if self.chosen.is_some() || bake.back || !bake.is_done() {
            return;
        }

        // C# hands out the very bake it keeps; here a copy went out, and comes back run.
        let Some(at) = self.bakes.iter().position(|kept| kept.id == bake.id) else {
            return;
        };

        if self.bakes[at].back {
            return;
        }

        self.steps += bake.steps() as i64;
        self.bakes[at] = bake;
        self.weigh(at);
    }

    fn next_at(&mut self) -> Option<usize> {
        while self.chosen.is_none() && !self.taking {
            match self.source {
                Source::Given => {
                    self.source = Source::Out;
                    return Some(self.given_bake());
                }
                Source::Drawing => {
                    if let Some(drawn) = self.draw() {
                        return Some(drawn);
                    }
                }
                Source::Rungs => {
                    if let Some(rung) = self.next_rung() {
                        return Some(rung);
                    }
                }
                Source::Sure => {
                    self.source = Source::Out;
                    return Some(self.sure_bake());
                }
                Source::Out => return None,
            }
        }

        None
    }

    /// From the first not yet weighed on.
    fn unfinished(&self) -> Option<usize> {
        (self.weighed as usize..self.bakes.len()).find(|&at| !self.bakes[at].back)
    }

    /// Taken if last or played; the first taken, all before it back and dropped, is chosen.
    fn weigh(&mut self, at: usize) {
        let bake = &mut self.bakes[at];
        bake.back = true;
        let too_fast =
            bake.end() == TimelineEnd::Gone && bake.gone_at() < self.scenario.sinks_after;
        bake.taken = bake.last || (MustSink::played(bake.end()) && !too_fast);
        if bake.taken {
            self.taking = true;
        } else {
            bake.drop();
        }

        while self.chosen.is_none()
            && (self.weighed as usize) < self.bakes.len()
            && self.bakes[self.weighed as usize].back
        {
            if self.bakes[self.weighed as usize].taken {
                self.finish(self.weighed as usize);
                return;
            }

            self.weighed += 1;
        }
    }

    /// Baked to the cap, taken whatever it leaves.
    fn given_bake(&mut self) -> usize {
        let hit = self
            .scenario
            .explicit_hit
            .clone()
            .expect("the scenario's hit");
        let damage = HitMapper::map_explicit(&hit, &self.structure, &self.bands);
        let given = Choice {
            hit: Some(hit),
            damage: Some(damage),
            bakes: 1,
            ..Default::default()
        };
        let cap = self.scenario.bake_cap;
        self.made(given, cap, true)
    }

    /// Baked within the bound if it founders quickly enough, thrown if not; enough goes to rungs.
    fn draw(&mut self) -> Option<usize> {
        let stream = self.stream.as_mut().expect("the sink stream");
        let (hit, wounds, mut damage) = MustSink::drawn(&self.bands, &self.structure, stream);
        if self.draws == 0 {
            self.wave_height = self.scenario.draw_wave_height(stream);
        }

        Arc::make_mut(&mut damage).wave_height = self.wave_height;
        self.draws += 1;
        self.last_hit = Some(Arc::clone(&hit));
        self.last_wounds = wounds.clone();
        self.last_damage = Some(Arc::clone(&damage));
        let spare = self.scenario.spare_deck;
        let failing = self.scenario.quick_failing;
        let founders = {
            let mut motion = self.motion.as_ref().map(|motion| motion.borrow_mut());
            MustSink::founders(
                &self.structure,
                &damage,
                &self.hull,
                &self.sea,
                spare,
                failing,
                motion.as_deref_mut(),
            )
        };
        if founders {
            self.baked += 1;
            let drawn = Choice {
                hit: Some(hit),
                wounds,
                damage: Some(damage),
                draws: self.draws,
                thrown: self.thrown,
                bakes: self.baked,
                ..Default::default()
            };
            if self.baked >= self.scenario.bakes {
                self.onto_rungs();
            }

            let bound = self.bound();
            return Some(self.made(drawn, bound, false));
        }

        self.thrown += 1;
        if self.thrown >= self.scenario.quick_redraws {
            self.onto_rungs();
        }

        None
    }

    fn onto_rungs(&mut self) {
        self.weighted = self.last_hit.clone();
        self.rung = 0;
        self.source = Source::Rungs;
    }

    /// The next heavier hit that founders quickly enough; then, or failing that, the sure hit.
    fn next_rung(&mut self) -> Option<usize> {
        while self.rung < self.scenario.rungs {
            self.rung += 1;
            let mut weighted = MustSink::heavier(
                self.weighted.as_ref().expect("a hit to weigh"),
                &self.structure,
                self.rung,
            );
            {
                let last = self.last_damage.as_ref().expect("the last damage");
                let hit = Arc::make_mut(&mut weighted);
                hit.jammed = last.jammed.clone();
                hit.left_open = last.left_open.clone();
            }

            self.weighted = Some(Arc::clone(&weighted));
            let wounds = MustSink::with_first(&self.last_wounds, &weighted);
            let mut damage = MustSink::mapped(&weighted, &wounds, &self.structure, &self.bands);
            Arc::make_mut(&mut damage).wave_height = self.wave_height;
            let spare = self.scenario.spare_deck;
            let failing = self.scenario.quick_failing;
            let founders = {
                let mut motion = self.motion.as_ref().map(|motion| motion.borrow_mut());
                MustSink::founders(
                    &self.structure,
                    &damage,
                    &self.hull,
                    &self.sea,
                    spare,
                    failing,
                    motion.as_deref_mut(),
                )
            };
            if founders {
                self.rung_baked = true;
                self.source = Source::Sure;
                let tried = Choice {
                    hit: Some(weighted),
                    wounds,
                    damage: Some(damage),
                    draws: self.draws,
                    thrown: self.thrown,
                    bakes: self.baked + 1,
                    rung: self.rung,
                    ..Default::default()
                };
                let bound = self.bound();
                return Some(self.made(tried, bound, false));
            }
        }

        self.source = Source::Sure;
        None
    }

    /// At the last drawn hit's moment, baked to the cap.
    fn sure_bake(&mut self) -> usize {
        let mut hit = self
            .structure
            .sure_hit
            .as_ref()
            .expect("her sure hit")
            .copy();
        Arc::make_mut(&mut hit).moment = self.last_hit.as_ref().expect("a hit drawn").moment;
        let mut damage = HitMapper::map_explicit(&hit, &self.structure, &self.bands);
        Arc::make_mut(&mut damage).wave_height = self.wave_height;
        let sure = Choice {
            hit: Some(hit),
            damage: Some(damage),
            draws: self.draws,
            thrown: self.thrown,
            bakes: 1 + self.baked + i32::from(self.rung_baked),
            sure: true,
            ..Default::default()
        };
        let cap = self.scenario.bake_cap;
        self.made(sure, cap, true)
    }

    fn made(&mut self, mut choice: Choice, cap: f64, last: bool) -> usize {
        let damage = choice.damage.as_mut().expect("the choice's damage");
        Arc::make_mut(damage).sea_depth = self.scenario.sea_depth;
        let mut bake = Bake::new(
            Arc::clone(&self.structure),
            Arc::clone(&self.sea),
            cap,
            Arc::new(choice),
            last,
        );
        bake.id = self.bakes.len() as i32;
        self.bakes.push(bake);
        self.bakes.len() - 1
    }

    /// As long as she must sink within, or the cap.
    fn bound(&self) -> f64 {
        let within = self.scenario.sinks_within;
        if within > 0.0 {
            SimMath::min(within, self.scenario.bake_cap)
        } else {
            self.scenario.bake_cap
        }
    }

    fn finish(&mut self, at: usize) {
        let bake = &mut self.bakes[at];
        let mut chosen = (*bake.choice).clone();
        let mut timeline = (*bake.timeline()).clone();
        timeline.origin = MustSink::origin_of(&bake.choice);
        chosen.timeline = Some(Arc::new(timeline));
        self.chosen = Some(Arc::new(chosen));
        self.working = None;
        self.bakes.clear();
        self.source = Source::Out;
    }
}

/// Made at its first step, run a slice at a time wherever its caller runs it, one thread at once.
#[derive(Clone, Debug)]
pub struct Bake {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    cap: f64,
    bake: Option<SinkBake>,
    pub(crate) choice: Arc<Choice>,
    /// Taken whatever it leaves: the sure hit, or a given one.
    pub(crate) last: bool,
    /// Run to its end and handed back (Choosing.Baked) or ended under Work().
    pub(crate) back: bool,
    pub(crate) taken: bool,
    /// How a copy Next handed out finds its place again (Baked).
    pub(crate) id: i32,
}

impl Bake {
    pub fn new(
        structure: Arc<ShipStructure>,
        sea: Arc<SeaPhysics>,
        cap: f64,
        choice: Arc<Choice>,
        last: bool,
    ) -> Self {
        Bake {
            structure,
            sea,
            cap,
            bake: None,
            choice,
            last,
            back: false,
            taken: false,
            id: 0,
        }
    }

    /// Whether it is over.
    pub fn run(&mut self, steps: i64) -> bool {
        let bake = self.bake.get_or_insert_with(|| {
            SinkBake::of(
                &self.structure,
                self.choice.damage.as_ref().expect("the choice's damage"),
                &self.sea,
                self.cap,
            )
        });
        bake.run(steps);
        bake.is_done()
    }

    pub fn is_done(&self) -> bool {
        self.bake.as_ref().is_some_and(|bake| bake.is_done())
    }

    pub fn gone_at(&self) -> f64 {
        self.bake.as_ref().expect("a bake run").gone_at()
    }

    pub fn steps(&self) -> i32 {
        self.bake.as_ref().map_or(0, |bake| bake.steps())
    }

    /// Once it has ended.
    pub fn end(&self) -> sink_timeline::TimelineEnd {
        self.bake.as_ref().expect("a bake run").end()
    }

    /// Compacted, once it has ended.
    pub fn timeline(&mut self) -> Arc<SinkTimeline> {
        self.bake.as_mut().expect("a bake run").timeline()
    }

    /// The rule needs nothing more of a bake that left her afloat.
    #[expect(
        clippy::should_implement_trait,
        reason = "C#'s Bake.Drop: its states let go, the bake kept"
    )]
    pub fn drop(&mut self) {
        self.bake = None;
    }
}

#[derive(Clone, Debug)]
struct Way {
    pub first: i32,
    pub second: i32,
    pub corners: Vec<f64>,
    /// The depth of water over its foot it passes under.
    pub under: f64,
    pub leak: bool,
}

impl Way {
    pub fn new(first: i32, second: i32, corners: &[f64], under: f64, leak: bool) -> Self {
        Way {
            first,
            second,
            corners: corners.to_vec(),
            under,
            leak,
        }
    }
}

/// Hits drawn, quick-checked and baked until one sinks her, then heavier ones, then a sure hit.
pub struct MustSink;

impl MustSink {
    /// Choosing run straight through.
    pub fn choose(
        structure: &Arc<ShipStructure>,
        scenario: &Arc<SinkScenario>,
        sink_stream: &SimRng,
        sea: &Arc<SeaPhysics>,
    ) -> Arc<Choice> {
        let mut choosing = Choosing::new(
            Arc::clone(structure),
            Arc::clone(scenario),
            Some(sink_stream.clone()),
            Arc::clone(sea),
        );
        choosing.work(SinkBake::EVERY_STEP);
        choosing.choice().expect("a choice")
    }

    /// Gone within the cap, or aground part dry (a coast wreck); still afloat, it draws again.
    pub fn played(end: sink_timeline::TimelineEnd) -> bool {
        end == TimelineEnd::Gone || end == TimelineEnd::Aground
    }

    /// Past the rule, so it may leave her afloat.
    pub fn given(
        structure: &Arc<ShipStructure>,
        scenario: &Arc<SinkScenario>,
        sea: &Arc<SeaPhysics>,
    ) -> Arc<Choice> {
        let mut choosing = Choosing::new(
            Arc::clone(structure),
            Arc::clone(scenario),
            None,
            Arc::clone(sea),
        );
        choosing.work(SinkBake::EVERY_STEP);
        choosing.choice().expect("a choice")
    }

    /// Drawn again, never baked or checked; None when the hit drawn is not the origin's.
    pub fn replay(
        structure: &Arc<ShipStructure>,
        scenario: &Arc<SinkScenario>,
        sink_stream: &SimRng,
        timeline: &Arc<SinkTimeline>,
    ) -> Option<Arc<Choice>> {
        let mut stream = sink_stream.clone();
        let mut choice = Choice {
            timeline: Some(Arc::clone(timeline)),
            received: true,
            ..Default::default()
        };
        let bands = scenario
            .hit
            .clone()
            .unwrap_or_else(|| Arc::new(HitBands::default()));
        let origin = &timeline.origin;
        if let Some(hit) = &scenario.explicit_hit {
            choice.damage = Some(HitMapper::map_explicit(hit, structure, &bands));
            choice.hit = Some(Arc::clone(hit));
            if origin.len() > Origin::Bakes as usize {
                choice.bakes = origin[Origin::Bakes as usize] as i32;
            }

            return Some(Arc::new(choice));
        }

        if origin.len() < Origin::WaveHeight as usize || origin[Origin::Draws as usize] < 1 {
            return None;
        }

        let mut wave_height = 0.0;
        for draw in 0..origin[Origin::Draws as usize] {
            let (hit, wounds, damage) = Self::drawn(&bands, structure, &mut stream);
            choice.damage = Some(damage);
            choice.hit = Some(hit);
            choice.wounds = wounds;
            if draw == 0 {
                wave_height = scenario.draw_wave_height(&mut stream);
            }
        }

        choice.draws = origin[Origin::Draws as usize] as i32;
        choice.thrown = origin[Origin::Thrown as usize] as i32;
        choice.bakes = origin[Origin::Bakes as usize] as i32;
        choice.rung = origin[Origin::Rung as usize] as i32;
        choice.sure = origin[Origin::Sure as usize] == 1;
        let drawn = Arc::clone(choice.hit.as_ref().expect("a hit drawn"));
        if choice.sure {
            let mut hit = structure.sure_hit.as_ref().expect("her sure hit").copy();
            Arc::make_mut(&mut hit).moment = drawn.moment;
            choice.damage = Some(HitMapper::map_explicit(&hit, structure, &bands));
            choice.hit = Some(hit);
            choice.wounds.clear();
        } else if choice.rung > 0 {
            let mut weighted = drawn;
            for rung in 1..choice.rung + 1 {
                weighted = Self::heavier(&weighted, structure, rung);
            }

            {
                let damage = choice.damage.as_ref().expect("the damage drawn");
                let hit = Arc::make_mut(&mut weighted);
                hit.jammed = damage.jammed.clone();
                hit.left_open = damage.left_open.clone();
            }

            choice.wounds = Self::with_first(&choice.wounds, &weighted);
            choice.damage = Some(Self::mapped(&weighted, &choice.wounds, structure, &bands));
            choice.hit = Some(weighted);
        }

        Arc::make_mut(choice.damage.as_mut().expect("the damage")).wave_height = wave_height;
        let bits = Self::hit_bits(&choice);
        if origin.len() - Origin::Moment as usize != bits.len() {
            return None;
        }

        for (index, &bit) in bits.iter().enumerate() {
            if origin[Origin::Moment as usize + index] != bit {
                return None;
            }
        }

        Some(Arc::new(choice))
    }

    pub fn origin_of(choice: &Arc<Choice>) -> Vec<i64> {
        let mut origin = vec![
            choice.draws as i64,
            choice.thrown as i64,
            choice.bakes as i64,
            choice.rung as i64,
            i64::from(choice.sure),
        ];
        origin.extend(Self::hit_bits(choice));
        origin
    }

    fn hit_bits(choice: &Choice) -> Vec<i64> {
        let hit = choice.hit.as_ref().expect("the choice's hit");
        let mut numbers = vec![
            hit.moment.to_bits() as i64,
            hit.start_x.to_bits() as i64,
            hit.width.to_bits() as i64,
        ];
        let damage = choice.damage.as_ref().expect("the choice's damage");
        if damage.wave_height != 0.0 {
            numbers.push(damage.wave_height.to_bits() as i64);
        }

        for wound in choice.wounds.iter().skip(1) {
            numbers.push(wound.start_x.to_bits() as i64);
            numbers.push(wound.width.to_bits() as i64);
        }

        numbers
    }

    /// The hit, every wound with it first (none for a lone hit from the bands), their damage.
    pub fn drawn(
        bands: &Arc<HitBands>,
        structure: &Arc<ShipStructure>,
        sink_stream: &mut SimRng,
    ) -> (Arc<IcebergHit>, Vec<Arc<IcebergHit>>, Arc<HitDamage>) {
        if bands.causes.is_empty() {
            let hit = Arc::new(IcebergHit::draw(bands, sink_stream));
            let damage = HitMapper::map(&hit, structure, bands, sink_stream);
            return (hit, Vec::new(), damage);
        }

        let wounds = IcebergHit::draw_wounds(bands, sink_stream);
        let damage = HitMapper::map_wounds(&wounds, structure, bands, Some(sink_stream));
        (Arc::clone(&wounds[0]), wounds, damage)
    }

    fn with_first(wounds: &[Arc<IcebergHit>], first: &Arc<IcebergHit>) -> Vec<Arc<IcebergHit>> {
        let mut weighted = wounds.to_vec();
        if let Some(head) = weighted.first_mut() {
            *head = Arc::clone(first);
        }

        weighted
    }

    /// Without draws.
    fn mapped(
        hit: &Arc<IcebergHit>,
        wounds: &[Arc<IcebergHit>],
        structure: &Arc<ShipStructure>,
        bands: &Arc<HitBands>,
    ) -> Arc<HitDamage> {
        if wounds.is_empty() {
            return HitMapper::map_explicit(hit, structure, bands);
        }

        HitMapper::map_wounds(wounds, structure, bands, None)
    }

    /// The quick check: the gash's cells flooded, then each they overflow into, without a bake.
    pub fn founders(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        hull: &Arc<LevelHull>,
        sea: &Arc<SeaPhysics>,
        spare: f64,
        failing: f64,
        motion: Option<&mut ShipMotion>,
    ) -> bool {
        let mut made;
        let mut motion: Option<&mut ShipMotion> = match motion {
            Some(motion) => Some(motion),
            None if sea.attitude => {
                made = ShipMotion::new(
                    structure,
                    sea,
                    hull.height_of(Self::own(structure, sea)),
                    f64::INFINITY,
                );
                Some(&mut made)
            }
            None => None,
        };

        let count = structure.cells.len();
        let mut flooded = vec![0u8; count];
        for opening in &damage.openings {
            flooded[structure.cell_named(&opening.joins[0]) as usize] = 1;
        }

        let ways = Self::ways(structure, damage, if sea.failures { failing } else { 0.0 });
        let own = Self::own(structure, sea);
        let mut tilt = vec![0.0, 0.0, 0.0];
        for pass in 0..2 {
            let leaks = pass == 1;
            let mut changed = true;
            while changed {
                let level = Self::level(structure, sea, hull, &flooded, own);
                if level.is_infinite() {
                    return true;
                }

                if let Some(motion) = motion.as_deref_mut() {
                    tilt = Self::tilt(structure, sea, motion, &flooded, level);
                }

                if Self::short(
                    structure,
                    sea,
                    &flooded,
                    level,
                    &tilt,
                    motion.as_deref(),
                    spare,
                ) {
                    return true;
                }

                changed = false;
                for way in &ways {
                    if (way.leak && !leaks)
                        || Self::clearance(&way.corners, &tilt, motion.as_deref(), level)
                            >= -way.under
                    {
                        continue;
                    }

                    let first = way.first;
                    let second = way.second;
                    let first_wet = first == SinkStepper::OUTSIDE || flooded[first as usize] == 1;
                    let second_wet =
                        second == SinkStepper::OUTSIDE || flooded[second as usize] == 1;
                    if first_wet != second_wet {
                        flooded[if first_wet { second } else { first } as usize] = 1;
                        changed = true;
                    }
                }
            }
        }

        false
    }

    /// A main-deck corner under `spare` over the sea, the sea within spare, or no stability left.
    fn short(
        structure: &ShipStructure,
        sea: &SeaPhysics,
        flooded: &[u8],
        level: f64,
        tilt: &[f64],
        motion: Option<&ShipMotion>,
        spare: f64,
    ) -> bool {
        for cell in &structure.cells {
            if cell.high.y != SinkTimeline::MAIN_DECK {
                continue;
            }

            for corner in 0..4 {
                let x = if corner & 1 == 0 {
                    cell.low.x
                } else {
                    cell.high.x
                };
                let z = if corner & 2 == 0 {
                    cell.low.z
                } else {
                    cell.high.z
                };
                let deck = [x, cell.high.y, z, x, cell.high.y, z];
                if Self::clearance(&deck, tilt, motion, level) < spare {
                    return true;
                }
            }
        }

        if level > -spare {
            return true;
        }

        Self::stability(structure, sea, flooded, level) <= 0.0
    }

    fn own(structure: &ShipStructure, sea: &SeaPhysics) -> f64 {
        structure.total_mass() / sea.sea_density
    }

    /// The box's lowest corner over the sea; tilt is rise, pitch and roll slopes about her centre.
    fn clearance(corners: &[f64], tilt: &[f64], motion: Option<&ShipMotion>, level: f64) -> f64 {
        let Some(motion) = motion else {
            return corners[1] - level;
        };

        let centre = motion.centre();
        let mut lowest = f64::INFINITY;
        for corner in 0..4 {
            let x = corners[if corner & 1 == 0 { 0 } else { 3 }] - centre[0];
            let z = corners[if corner & 2 == 0 { 2 } else { 5 }] - centre[2];
            lowest = SimMath::min(lowest, corners[1] + (tilt[1] * x) - (tilt[2] * z));
        }

        lowest + tilt[0] - level
    }

    /// Her upright lift less the water and its free surface, turned to rest (ShipMotion.RestTurn).
    fn tilt(
        structure: &ShipStructure,
        sea: &SeaPhysics,
        motion: &mut ShipMotion,
        flooded: &[u8],
        level: f64,
    ) -> Vec<f64> {
        let upright = Attitude::level();
        let mut lift = motion.lift_under(&upright, level, None);
        let centre = motion.centre().to_vec();
        let mut volume = lift[Lift::Volume as usize];
        let mut moment = [
            volume * lift[Lift::X as usize],
            volume * lift[Lift::Y as usize],
            volume * lift[Lift::Z as usize],
        ];
        for (index, &wet) in flooded.iter().enumerate() {
            if wet == 0 {
                continue;
            }

            let cell = &structure.cells[index];
            let water = Self::water(cell, sea, level);
            if water <= 0.0 {
                continue;
            }

            let top = SimMath::min(level, cell.high.y);
            volume -= water;
            moment[0] -= water * (cell.low.x + cell.high.x) * 0.5;
            moment[1] -= water * (cell.low.y + top) * 0.5;
            moment[2] -= water * (cell.low.z + cell.high.z) * 0.5;
            if level >= cell.high.y {
                continue;
            }

            let share = cell.permeability_in(sea) * cell.shape;
            let x0 = cell.low.x - centre[0];
            let x1 = cell.high.x - centre[0];
            let z0 = cell.low.z - centre[2];
            let z1 = cell.high.z - centre[2];
            let plan = (x1 - x0) * (z1 - z0) * share;
            lift[Lift::Area as usize] -= plan;
            lift[Lift::Ahead as usize] -= plan * (x0 + x1) * 0.5;
            lift[Lift::Abeam as usize] -= plan * (z0 + z1) * 0.5;
            lift[Lift::AheadAhead as usize] -= plan * ((x0 * x0) + (x0 * x1) + (x1 * x1)) / 3.0;
            lift[Lift::AheadAbeam as usize] -= plan * (x0 + x1) * (z0 + z1) * 0.25;
            lift[Lift::AbeamAbeam as usize] -= plan * ((z0 * z0) + (z0 * z1) + (z1 * z1)) / 3.0;
        }

        lift[Lift::Volume as usize] = volume;
        for axis in 0..3 {
            lift[Lift::X as usize + axis] = moment[axis] / volume;
        }

        motion.rest_turn(&upright, &lift)
    }

    /// A shut one passes under its failing head times `failing`; one that never gives is no way.
    fn ways(structure: &ShipStructure, damage: &HitDamage, failing: f64) -> Vec<Way> {
        let mut ways = Vec::new();
        let mut openings = structure.openings.clone();
        openings.extend(damage.openings.iter().cloned());
        if failing > 0.0 {
            openings.extend(SinkFailures::panels(structure));
        }

        for opening in &openings {
            let mut shut =
                opening.starts == OpeningStart::Shut && !damage.left_open.contains(&opening.name);
            shut = shut || (opening.shuts_at_hit && !damage.jammed.contains(&opening.name));
            let mut under = 0.0;
            if shut {
                let kept = SinkFailures::kept_share(structure, damage, opening);
                under = if opening.collapse_head > 0.0 {
                    opening.collapse_head * kept
                } else {
                    f64::INFINITY
                };
                let hinged = !opening.opens_toward.is_empty();
                if opening.leak_head > 0.0 && (opening.leak_area > 0.0 || hinged) {
                    under = SimMath::min(under, opening.leak_head);
                }

                if failing <= 0.0 || under.is_infinite() {
                    continue;
                }

                under *= failing;
            }

            let sides: Vec<i32> = opening
                .joins
                .iter()
                .map(|join| {
                    let cell = structure.cell_named(join);
                    if cell != -1 {
                        cell
                    } else {
                        SinkStepper::OUTSIDE
                    }
                })
                .collect();
            let half = opening.size * 0.5;
            let corners = [
                opening.centre.x - half.x,
                opening.centre.y - half.y,
                opening.centre.z - half.z,
                opening.centre.x + half.x,
                opening.centre.y + half.y,
                opening.centre.z + half.z,
            ];
            ways.push(Way::new(
                sides[0],
                sides[1],
                &corners,
                under,
                opening.kind == OpeningKind::Leak,
            ));
        }

        ways
    }

    /// Upright, by halving; infinity where even her top under leaves her short.
    fn level(
        structure: &ShipStructure,
        sea: &SeaPhysics,
        hull: &LevelHull,
        flooded: &[u8],
        own: f64,
    ) -> f64 {
        let mut low = hull.bottom();
        let mut high = hull.top();
        if Self::spare(structure, sea, hull, flooded, own, high) < 0.0 {
            return f64::INFINITY;
        }

        for _ in 0..Hydrostatics::SOLVE_STEPS {
            let middle = (low + high) * 0.5;
            if Self::spare(structure, sea, hull, flooded, own, middle) < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }

        high
    }

    fn spare(
        structure: &ShipStructure,
        sea: &SeaPhysics,
        hull: &LevelHull,
        flooded: &[u8],
        own: f64,
        height: f64,
    ) -> f64 {
        let mut spare = hull.volume(height) - own;
        for (cell, &wet) in flooded.iter().enumerate() {
            if wet == 1 {
                spare -= Self::water(&structure.cells[cell], sea, height);
            }
        }

        spare
    }

    fn water(cell: &FloodCell, sea: &SeaPhysics, height: f64) -> f64 {
        let depth = SimMath::clamp(height - cell.low.y, 0.0, cell.high.y - cell.low.y);
        let plan = (cell.high.x - cell.low.x) * (cell.high.z - cell.low.z);
        plan * cell.permeability_in(sea) * cell.shape * depth
    }

    /// Upright metacentric height, less the flooded cells' free surfaces.
    fn stability(structure: &ShipStructure, sea: &SeaPhysics, flooded: &[u8], height: f64) -> f64 {
        let mut displaced = structure.total_mass() / sea.sea_density;
        let mut centre = structure.mass_centre();
        for axis in centre.iter_mut().take(3) {
            *axis *= displaced;
        }

        let mut loose = 0.0;
        for (index, &wet) in flooded.iter().enumerate() {
            if wet == 0 {
                continue;
            }

            let cell = &structure.cells[index];
            let water = Self::water(cell, sea, height);
            if water <= 0.0 {
                continue;
            }

            let top = SimMath::min(height, cell.high.y);
            centre[0] += water * (cell.low.x + cell.high.x) * 0.5;
            centre[1] += water * (cell.low.y + top) * 0.5;
            centre[2] += water * (cell.low.z + cell.high.z) * 0.5;
            displaced += water;
            if height < cell.high.y {
                let breadth = cell.high.z - cell.low.z;
                let length = cell.high.x - cell.low.x;
                loose +=
                    cell.permeability_in(sea) * cell.shape * length * breadth * breadth * breadth
                        / 12.0;
            }
        }

        for axis in centre.iter_mut().take(3) {
            *axis /= displaced;
        }

        let level = Hydrostatics::level(height);
        let upright =
            Hydrostatics::metacentric_height(&structure.sections, displaced, &centre, &level);
        upright - (loose / displaced)
    }

    /// Twice as wide and a cell longer, forward on odd rungs and aft on even, within her hit zone.
    pub fn heavier(
        hit: &Arc<IcebergHit>,
        structure: &Arc<ShipStructure>,
        rung: i32,
    ) -> Arc<IcebergHit> {
        let mut made = (**hit).clone();
        made.width = hit.width * 2.0;
        let zone = structure.hit_zone_x;
        let fore = SimMath::min(hit.end_x(), zone.y);
        let aft = SimMath::max(hit.start_x, zone.x);
        let mut ends = Vec::new();
        for cell in &structure.cells {
            ends.push(cell.low.x);
            ends.push(cell.high.x);
        }

        ends.sort_by(f64::total_cmp);
        let ahead = SimMath::min(Self::past(&ends, fore, 2), zone.y);
        let astern = SimMath::max(Self::before(&ends, aft, 2), zone.x);
        let mut forward = rung % 2 == 1;
        if (forward && ahead <= fore) || (!forward && astern >= aft) {
            forward = !forward;
        }

        if forward {
            made.start_x = aft;
            made.length = ahead - aft;
        } else {
            made.start_x = astern;
            made.length = fore - astern;
        }

        made.depth_start = hit.depth_at(made.start_x);
        made.depth_end = hit.depth_at(made.start_x + made.length);
        Arc::new(made)
    }

    /// Each more than a sliver past the one before; infinity for none.
    fn past(ends: &[f64], x: f64, nth: i32) -> f64 {
        let mut found = 0;
        let mut last = x;
        for &end in ends {
            if end > last + HitMapper::SLIVER {
                found += 1;
                last = end;
                if found == nth {
                    return end;
                }
            }
        }

        f64::INFINITY
    }

    /// Each more than a sliver before the one after; minus infinity for none.
    fn before(ends: &[f64], x: f64, nth: i32) -> f64 {
        let mut found = 0;
        let mut last = x;
        for &end in ends.iter().rev() {
            if end < last - HitMapper::SLIVER {
                found += 1;
                last = end;
                if found == nth {
                    return end;
                }
            }
        }

        f64::NEG_INFINITY
    }
}
