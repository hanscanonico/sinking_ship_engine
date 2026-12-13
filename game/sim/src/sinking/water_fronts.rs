//! A gravity current from each opening, u = Fr·√(g·h) (Huppert & Simpson 1980); ship x/z.

use crate::currents::Currents;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec4::Vec4;
use std::sync::Arc;

/// `pull`: Fr^(2/3)·g^(1/3).
#[derive(Clone, Debug)]
struct Spreading {
    pub rect: Vec4,
    pub round_it: f64,
    pub least: f64,
    pub widest: f64,
    pub farthest: f64,
    pub inflow: Vec<f64>,
    pub pull: f64,
}

/// `done`: when it covers the floor, infinity for never.
#[derive(Clone, Debug)]
struct Ran {
    pub times: Vec<f64>,
    pub reaches: Vec<f64>,
    pub done: f64,
}

/// A pure function of the timeline, made lazily once a schedule, never in a snapshot.
#[derive(Clone, Debug)]
pub struct WaterFronts {
    /// Per cell; times in physics seconds after the hit, infinity for never.
    first: Vec<i32>,
    count: Vec<i32>,
    starts: Vec<f64>,
    dones: Vec<f64>,
    spreading: Vec<i32>,
    /// Per front (low x, low z, high x, high z); samples from[front] to from[front + 1].
    rects: Vec<Vec4>,
    from: Vec<i32>,
    times: Vec<f64>,
    reaches: Vec<f64>,
    cells: Vec<i32>,
}

impl WaterFronts {
    /// Metres a front moves between samples at most: reach is read linearly between them.
    pub const STEP: f64 = 0.25;

    /// Physics seconds.
    pub const SHORTEST: f64 = 1.0 / 120.0;

    /// Cells wet at the hit (1) have none; `rises`, per kept state, the height a head stands over.
    #[expect(
        clippy::too_many_arguments,
        reason = "the C# constructor's parameters one to one"
    )]
    pub fn new(
        timeline: Arc<SinkTimeline>,
        structure: Arc<ShipStructure>,
        more: Vec<ShipOpening>,
        at: &[i32],
        wet: &[u8],
        froude: f64,
        gravity: f64,
        rises: Option<&[f64]>,
    ) -> Self {
        let rises = rises.unwrap_or(&[]);
        let cell_count = structure.cells.len();
        let mut fronts = WaterFronts {
            first: vec![0; cell_count],
            count: vec![0; cell_count],
            starts: vec![f64::INFINITY; cell_count],
            dones: vec![f64::INFINITY; cell_count],
            spreading: Vec::new(),
            rects: Vec::new(),
            from: vec![0],
            times: Vec::new(),
            reaches: Vec::new(),
            cells: Vec::new(),
        };
        let stride = timeline.passages.len();
        if stride == 0 || timeline.count() < 2 {
            return fronts;
        }

        let pull = SimMath::pow(froude, 2.0 / 3.0) * SimMath::pow(gravity, 1.0 / 3.0);
        let joined = Currents::new(None, Arc::clone(&structure), Some(more), 9.81)
            .joined(&timeline.passages);

        let flooding = Flooding {
            timeline: &timeline,
            structure: &structure,
            at,
            rises,
        };

        let mut found: Vec<Vec<(Vec4, Ran)>> = vec![Vec::new(); cell_count];
        for each in &joined {
            for side in 0..2 {
                let cell = if side == 0 { each.first } else { each.second };
                let other = if side == 0 { each.second } else { each.first };
                if cell == -1 || wet[cell as usize] == 1 {
                    continue;
                }

                let spread = spread(&flooding, &each.opening, each.passage, cell, other);
                if let Some(mut spread) = spread {
                    spread.pull = pull;
                    let made = run(&timeline, &spread);
                    if !made.times.is_empty() {
                        found[cell as usize].push((spread.rect, made));
                    }
                }
            }
        }

        for (cell, cell_fronts) in found.into_iter().enumerate() {
            fronts.first[cell] = fronts.rects.len() as i32;
            for (rect, made) in cell_fronts {
                fronts.rects.push(rect);
                fronts.times.extend_from_slice(&made.times);
                fronts.reaches.extend_from_slice(&made.reaches);
                fronts.from.push(fronts.times.len() as i32);
                fronts.cells.push(cell as i32);
                fronts.starts[cell] = SimMath::min(fronts.starts[cell], made.times[0]);
                fronts.dones[cell] = SimMath::min(fronts.dones[cell], made.done);
            }

            fronts.count[cell] = fronts.rects.len() as i32 - fronts.first[cell];
            if fronts.count[cell] > 0 {
                fronts.spreading.push(cell as i32);
            }
        }

        fronts
    }

    /// `rect`: low x, low z, high x, high z.
    pub fn apart(rect: Vec4, x: f64, z: f64) -> f64 {
        let dx = SimMath::max(SimMath::max(rect.x - x, x - rect.z), 0.0);
        let dz = SimMath::max(SimMath::max(rect.y - z, z - rect.w), 0.0);
        SimMath::sqrt((dx * dx) + (dz * dz))
    }

    pub fn is_empty(&self) -> bool {
        self.spreading.is_empty()
    }

    /// Ascending.
    pub fn spreading_cells(&self) -> &[i32] {
        &self.spreading
    }

    /// For a cell already wet (leak, deck gaps: no front) as its first front starts: wet all over.
    pub fn drop(&mut self, cell: i32) {
        self.count[cell as usize] = 0;
        self.starts[cell as usize] = f64::INFINITY;
        self.dones[cell as usize] = f64::INFINITY;
        let at = self
            .spreading
            .iter()
            .position(|&spreading| spreading == cell)
            .expect("a cell spreading");
        self.spreading.remove(at);
    }

    /// Sets ShipPose.Spreading and Reaches; nothing where no cell is spreading then.
    pub fn pose(self: &Arc<Self>, pose: &mut ShipPose, seconds: f64) {
        for &cell in &self.spreading {
            let at = cell as usize;
            if seconds < self.starts[at] || seconds >= self.dones[at] {
                continue;
            }

            if pose.spreading.is_empty() {
                pose.spreading = vec![0; self.first.len()];
                pose.reaches = vec![0.0; self.rects.len()];
                pose.fronts = Some(Arc::clone(self));
            }

            pose.spreading[at] = 1;
            pose.spread_cells.push(cell);
            for front in self.first[at]..self.first[at] + self.count[at] {
                pose.reaches[front as usize] = self.reach_of(front, seconds);
            }
        }
    }

    /// -1 before it starts.
    pub fn reach_of(&self, front: i32, seconds: f64) -> f64 {
        let mut low = self.from[front as usize] as usize;
        let mut high = self.from[front as usize + 1] as usize - 1;
        if seconds < self.times[low] {
            return -1.0;
        }

        if seconds >= self.times[high] {
            return self.reaches[high];
        }

        while high - low > 1 {
            let middle = (low + high) >> 1;
            if self.times[middle] <= seconds {
                low = middle;
            } else {
                high = middle;
            }
        }

        let span = self.times[high] - self.times[low];
        let weight = if span > 0.0 {
            (seconds - self.times[low]) / span
        } else {
            1.0
        };
        SimMath::lerp(self.reaches[low], self.reaches[high], weight)
    }

    pub fn within(&self, cell: i32, x: f64, z: f64, reaches: &[f64]) -> bool {
        self.margin(cell, x, z, reaches) >= 0.0
    }

    /// Below 0 beyond every front: what InnerWater's mask reads.
    pub fn margin(&self, cell: i32, x: f64, z: f64, reaches: &[f64]) -> f64 {
        let mut best = f64::NEG_INFINITY;
        let at = cell as usize;
        for front in self.first[at]..self.first[at] + self.count[at] {
            let reach = reaches[front as usize];
            if reach >= 0.0 {
                best = SimMath::max(best, reach - Self::apart(self.rects[front as usize], x, z));
            }
        }

        best
    }

    /// First front and count.
    pub fn of_cell(&self, cell: i32) -> Vec2i {
        Vec2i::new(self.first[cell as usize], self.count[cell as usize])
    }

    pub fn rect_of(&self, front: i32) -> Vec4 {
        self.rects[front as usize]
    }

    /// Start and cover, each as the nearest f32, as the Godot game hands them out.
    pub fn span_of(&self, cell: i32) -> Vec2 {
        Vec2::new(
            SimMath::round_to_single(self.starts[cell as usize]),
            SimMath::round_to_single(self.dones[cell as usize]),
        )
    }
}

/// `at`: each cell's place in the timeline's rows.
#[derive(Clone, Copy)]
struct Flooding<'a> {
    timeline: &'a SinkTimeline,
    structure: &'a ShipStructure,
    at: &'a [i32],
    rises: &'a [f64],
}

/// `other` -1: the sea. None if nothing enters.
fn spread(
    flooding: &Flooding<'_>,
    opening: &ShipOpening,
    passage: i32,
    cell: i32,
    other: i32,
) -> Option<Spreading> {
    let Flooding {
        timeline,
        structure,
        at,
        rises,
    } = *flooding;
    let stride = timeline.passages.len();
    let mut inflow = vec![0.0; timeline.count() as usize - 1];
    let mut any = false;
    let count = timeline.cells as usize;
    for stretch in 0..inflow.len() {
        let flow = timeline.flows[((stretch + 1) * stride) + passage as usize];
        if flow <= 0.0 {
            continue;
        }

        let here = at[cell as usize] as usize;
        let mine = timeline.heads[(stretch * count) + here]
            + timeline.heads[((stretch + 1) * count) + here];
        if other == -1 {
            if !rises.is_empty() && mine + rises[stretch] + rises[stretch + 1] >= 0.0 {
                continue;
            }
        } else {
            let there = at[other as usize] as usize;
            let theirs = timeline.heads[(stretch * count) + there]
                + timeline.heads[((stretch + 1) * count) + there];
            if mine >= theirs {
                continue;
            }
        }

        inflow[stretch] = flow;
        any = true;
    }

    if !any {
        return None;
    }

    let box_ = &structure.cells[cell as usize];
    let half = opening.size * 0.5;
    let rect = Vec4::new(
        SimMath::max(opening.centre.x - half.x, box_.low.x),
        SimMath::max(opening.centre.z - half.z, box_.low.z),
        SimMath::min(opening.centre.x + half.x, box_.high.x),
        SimMath::min(opening.centre.z + half.z, box_.high.z),
    );
    let rect = Vec4::new(
        rect.x,
        rect.y,
        SimMath::max(rect.z, rect.x),
        SimMath::max(rect.w, rect.y),
    );
    let axis = opening.facing();
    let mut round_it = SimMath::TAU;
    let mut least = 2.0 * ((rect.z - rect.x) + (rect.w - rect.y));
    let mut widest = 2.0 * SimMath::min(box_.high.x - box_.low.x, box_.high.z - box_.low.z);
    if axis != 1 {
        round_it = SimMath::PI;
        let along = if axis == 0 { 2 } else { 0 };
        least = opening.size[along];
        widest = box_.high[along] - box_.low[along];
    }

    least = SimMath::max(least, 0.01);
    widest = SimMath::max(widest, least);
    let mut farthest: f64 = 0.0;
    let corners = [
        Vec2::new(box_.low.x, box_.low.z),
        Vec2::new(box_.high.x, box_.low.z),
        Vec2::new(box_.low.x, box_.high.z),
        Vec2::new(box_.high.x, box_.high.z),
    ];
    for corner in corners {
        farthest = SimMath::max(farthest, WaterFronts::apart(rect, corner.x, corner.y));
    }

    Some(Spreading {
        rect,
        round_it,
        least,
        widest,
        farthest,
        inflow,
        pull: 0.0,
    })
}

fn run(timeline: &SinkTimeline, spread: &Spreading) -> Ran {
    let mut ran = Ran {
        times: Vec::new(),
        reaches: Vec::new(),
        done: f64::INFINITY,
    };
    let mut reach = 0.0;
    for stretch in 0..spread.inflow.len() {
        let from = timeline.times[stretch];
        let to = timeline.times[stretch + 1];
        let flow = spread.inflow[stretch];
        if ran.times.is_empty() {
            if flow <= 0.0 {
                continue;
            }
        } else if ran.times[ran.times.len() - 1] < from {
            ran.times.push(from);
            ran.reaches.push(reach);
        }

        if ran.times.is_empty() {
            ran.times.push(from);
            ran.reaches.push(0.0);
        }

        if flow <= 0.0 || to <= from {
            continue;
        }

        let mut now = from;
        while now < to {
            let speed = speed(reach, flow, spread);
            let span = SimMath::min(
                to - now,
                SimMath::max(WaterFronts::STEP / speed, WaterFronts::SHORTEST),
            );
            let half = self::speed(reach + (speed * span * 0.5), flow, spread);
            let next = reach + (half * span);
            if next >= spread.farthest {
                ran.done = now + ((spread.farthest - reach) / half);
                ran.times.push(ran.done);
                ran.reaches.push(spread.farthest);
                return ran;
            }

            reach = next;
            now += span;
            ran.times.push(now);
            ran.reaches.push(reach);
        }
    }

    ran
}

/// Its width: round the opening as far as it has come, held within least and widest.
fn speed(reach: f64, flow: f64, spread: &Spreading) -> f64 {
    let wide = SimMath::clamp(spread.round_it * reach, spread.least, spread.widest);
    spread.pull * SimMath::pow(flow / wide, 1.0 / 3.0)
}
