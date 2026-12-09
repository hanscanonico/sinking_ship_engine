//! Her shell as it is drawn (Unity's `HullShape`), read off the sections her structure is cut
//! in (D6). Pure, in the sim's own (z, y) section plane: nothing here goes through `axes`.

use crate::sail_rig;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use std::collections::HashMap;
use std::f64::consts::PI;

/// Her shell as it is drawn, read off the sections her structure is cut in (D6): at each
/// station — her stern's flat end, every section, her stem — the line up either side from
/// her keel to her sheer, and between stations the breadth the loft has there
/// (HullDrawing). A section's outline holds her deckhouses too; its side is the part from
/// where the outline starts, or ends, for as long as it climbs — a counter's tumblehome
/// with it — or stands out without falling: it stops where it turns in level, onto a
/// deck, or down. Her ends are drawn as a ship's, not as her data's pods (Lift): her
/// counter rounds in to her centreline under her poop, and her bow stands up to her
/// forecastle. Drawing only: the sim's own answer is ShipStructure.HalfBreadth.
#[derive(Clone, Debug)]
pub struct HullShape {
    /// Where along her each station is, aft to fore.
    pub stations: Vec<f64>,
    /// Per side — 0 starboard, 1 port — and station, the line up it in (z, y), keel to sheer.
    pub lines: [Vec<Vec<Vec2>>; 2],
    /// Whether her aft end, or her fore end, is where her hull parted, not one of hers: a
    /// piece's (PieceStructure), whose cells are torn open to the sea there. A torn end is
    /// drawn open, as her sections stand at it — no counter, no stem and no plating across
    /// it —, so her rooms show through it.
    pub torn_aft: bool,
    pub torn_fore: bool,

    /// Per side and station the lowest and the highest her line there reaches: a height
    /// further past them than BEYOND the line does not reach (At), and is not walked up it
    /// (#312).
    lowest: [Vec<f64>; 2],
    highest: [Vec<f64>; 2],
    waterline: f64,
    /// Whether her decks were given, without which no counter is cut under them (Counter).
    counter: bool,
    /// Her decks, which her counter rises no higher than (Counter).
    decks: Vec<ShipPlatform>,
    /// Keyed by the station's bits.
    bulwarks: HashMap<u64, f64>,
    clipper: bool,
    stem_head: f64,
    stem_from: f64,
    stem_to: f64,
    forefoot: f64,
    /// Where her stern rounds in to her centreline in plan, her paint's `u` at each station of
    /// the round, aft to fore (PaintU); empty for a stern that does not.
    round_u: Vec<(f64, f64)>,
}

/// Two heights, or two breadths, this close are one.
pub const LEVEL: f64 = 1e-3;

/// How much of the way out to the sheer of the section inboard of it a lifted end
/// section's side flares, from its widest point up.
pub const FLARE: f64 = 0.25;

/// How many stations her drawn stern rounds in to her centreline by under a counter:
/// a quarter of a circle in plan, from nothing at her aft end to all of her at her
/// first section, a station at each step of as much of its turn.
pub(crate) const ROUND_STEPS: usize = 10;

/// How far past the ends of a line a height is for no step of the line to be asked: far
/// more than a product of two of its rises rounds to nothing.
const BEYOND: f64 = 1e-9;

/// How far in from each of her ends her waterlines are faired (Faired): FairRun, or
/// FairShare of her length if that is more.
pub(crate) const FAIR_RUN: f64 = 4.0;
pub(crate) const FAIR_SHARE: f64 = 0.1;

/// How far under the deck over it her counter's underside stands at least: the deck's own depth.
pub(crate) const DECK_DEPTH: f64 = 0.3;

/// A ship under sail's waist has a bulwark this high over the sheer her data gives it, no
/// higher than her poop's and forecastle's.
pub const SAIL_BULWARK: f64 = 0.9;

/// Her stern's round in plan runs out where her breadth leans out no more than this a metre
/// along her (RoundsIn).
pub(crate) const ROUND_FLAT: f64 = 0.25;

/// A stern her data has narrower at her aft end than this share of her breadth at her counter's
/// fore end is rounded in plan to her centreline (RoundedInPlan): her data rounds it in already.
pub(crate) const PLAN_ROUND: f64 = 0.5;

/// How far in from her transom her counter runs, and how deep her taffrail stands under her
/// sheer there.
pub(crate) const COUNTER_RUN: f64 = 3.5;
pub(crate) const TAFFRAIL: f64 = 1.0;

/// How much narrower her counter is at its foot than at her sheer, at her taffrail: it
/// rounds in under her, the more the lower.
pub(crate) const BOWL: f64 = 0.85;

/// How far aft of her stem her bow's forefoot starts, and how its stem sweeps up and forward
/// (the more, a power over 1).
pub(crate) const BOW_RUN: f64 = 3.2;
pub(crate) const SWEEP: f64 = 1.3;

/// How deep her stem's edge is at her stemhead.
pub(crate) const STEMHEAD: f64 = 0.15;

/// How far apart along her the stations of her lofted ends are, at most.
pub(crate) const END_STEP: f64 = 0.4;

/// A counter's run is CounterRun on a ship this long or longer, less in proportion on a
/// shorter one; never less than Overhang of her length.
pub const REACH: f64 = 40.0;
pub(crate) const OVERHANG: f64 = 0.03;

/// How high over her waterline her taffrail stands at least, no higher than her lowest deck
/// over it.
pub(crate) const CLEARANCE: f64 = 0.5;

/// How steeply her counter's underside rises aft of a deck over it at most: so far up a metre aft.
pub(crate) const RISE: f64 = 2.5;

/// How high up her side, of the way from her counter's underside to her sheer, its rounded
/// bottom meets her side at her taffrail.
pub(crate) const KNEE: f64 = 0.6;

/// How many corners a counter's rounded bottom is drawn in.
const BILGE: usize = 8;

/// C#'s `Math.Sign`: 0 for 0.
fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// A C# `SortedSet<double>`'s order: ascending, each value once.
fn sorted_set(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup();
    values
}

impl HullShape {
    /// Her shell as it is drawn: her ends faired (Faired) and, her decks given, her stern
    /// cut up under them into a counter (Counter), a ship under sail's (Sail) more of a
    /// ship's lines if told; plain, as her data's sections have her, with her ends only
    /// lifted and her counter rounded in plan.
    pub fn new(
        structure: &ShipStructure,
        sail: bool,
        plain: bool,
        decks: Option<&[ShipPlatform]>,
    ) -> HullShape {
        let mut shape = HullShape {
            stations: Vec::new(),
            lines: [Vec::new(), Vec::new()],
            torn_aft: false,
            torn_fore: false,
            lowest: [Vec::new(), Vec::new()],
            highest: [Vec::new(), Vec::new()],
            waterline: structure.waterline_y,
            counter: decks.is_some(),
            decks: decks.map(<[ShipPlatform]>::to_vec).unwrap_or_default(),
            bulwarks: HashMap::new(),
            clipper: false,
            stem_head: f64::NAN,
            stem_from: 0.0,
            stem_to: 0.0,
            forefoot: 0.0,
            round_u: Vec::new(),
        };
        let sections = &structure.sections;
        let first = &sections[0];
        let last = &sections[sections.len() - 1];
        let aft_end = first.x - first.length * 0.5;
        let fore_end = last.x + last.length * 0.5;
        for opening in &structure.openings {
            if opening.kind == OpeningKind::Torn {
                shape.torn_aft |= (opening.centre.x - aft_end).abs() < LEVEL;
                shape.torn_fore |= (opening.centre.x - fore_end).abs() < LEVEL;
            }
        }

        for side in 0..2 {
            let way = if side == 0 { 1.0 } else { -1.0 };
            let mut lines: Vec<Vec<Vec2>> = sections
                .iter()
                .map(|s| Self::side(&s.outline, way))
                .collect();
            let counter = lift(&mut lines, way) && !shape.torn_aft;
            for step in 0..(if counter { ROUND_STEPS } else { 1 }) {
                // A quarter of a circle in plan: nothing at her aft end, all of it at her section.
                let turn = PI * 0.5 * step as f64 / ROUND_STEPS as f64;
                let share = if counter { 1.0 - turn.cos() } else { 0.0 };
                if side == 0 {
                    shape.stations.push(aft_end + (first.x - aft_end) * share);
                }

                // Its bottom rounded up into her side, the more the further aft (Rounded).
                let round = if counter && !plain {
                    rounded(
                        &lines[0],
                        &lines[0],
                        KNEE * (top(&lines[0]) - lines[0][0].y) * (1.0 - share),
                    )
                } else {
                    lines[0].clone()
                };
                shape.lines[side].push(narrowed(&round, if counter { turn.sin() } else { 1.0 }));
            }

            for (index, section) in sections.iter().enumerate() {
                if side == 0 {
                    shape.stations.push(section.x);
                }
                shape.lines[side].push(lines[index].clone());
            }

            if side == 0 {
                shape.stations.push(fore_end);
            }
            let fore_share = if shape.torn_fore { 1.0 } else { 0.0 };
            shape.lines[side].push(narrowed(&lines[sections.len() - 1], fore_share));
        }

        if !plain && sail {
            shape.sail();
        } else if !plain {
            shape.faired();
            if shape.counter {
                shape.counter();
            }
        }

        // Kept once she is shaped, for what she is asked at every point sorted indoors or out.
        for side in 0..2 {
            let count = shape.lines[side].len();
            shape.lowest[side] = Vec::with_capacity(count);
            shape.highest[side] = Vec::with_capacity(count);
            for line in &shape.lines[side] {
                let mut lowest = f64::INFINITY;
                let mut highest = f64::NEG_INFINITY;
                for point in line {
                    lowest = lowest.min(point.y);
                    highest = highest.max(point.y);
                }
                shape.lowest[side].push(lowest);
                shape.highest[side].push(highest);
            }
        }
        shape.round_u = shape.rounds_in();
        shape
    }

    /// Her paint's `u` at each station of her stern where it rounds in to her centreline in
    /// plan, aft to fore: so far short of the station where her round runs out — where her
    /// breadth at her sheer leans out no more than ROUND_FLAT a metre along her — as her sheer
    /// runs round in plan from there, so her paint's `u` runs round her counter as its length
    /// does and not as her length does (all of it within the round's last metres, her stern
    /// name squeezed to a sliver across her sternpost). Empty where her stern does not close.
    fn rounds_in(&self) -> Vec<(f64, f64)> {
        if self.torn_aft || self.stations.len() < 2 {
            return Vec::new();
        }
        let breadth = |station: usize| {
            0.5 * (widest(&self.lines[0][station]) + widest(&self.lines[1][station]))
        };
        if breadth(0) > LEVEL {
            return Vec::new();
        }
        let mut last = 0;
        while last + 1 < self.stations.len() {
            let run = self.stations[last + 1] - self.stations[last];
            let rise = breadth(last + 1) - breadth(last);
            if run > LEVEL && rise <= ROUND_FLAT * run {
                break;
            }
            last += 1;
        }
        if last == 0 {
            return Vec::new();
        }
        let mut u = vec![(self.stations[last], self.stations[last])];
        for station in (0..last).rev() {
            let run = self.stations[station + 1] - self.stations[station];
            let rise = breadth(station + 1) - breadth(station);
            let next = u[u.len() - 1].1;
            u.push((self.stations[station], next - run.hypot(rise)));
        }
        u.reverse();
        u
    }

    /// Her paint's `u` at a place along her: her length, but where her stern rounds in to her
    /// centreline in plan, the length round it from where it runs out (RoundsIn).
    pub fn paint_u(&self, x: f64) -> f64 {
        let round = &self.round_u;
        if round.is_empty() || x >= round[round.len() - 1].0 {
            return x;
        }
        if x <= round[0].0 {
            return round[0].1 - (round[0].0 - x);
        }
        for pair in round.windows(2) {
            let ((x0, u0), (x1, u1)) = (pair[0], pair[1]);
            if x <= x1 {
                let t = if x1 - x0 > 1e-12 {
                    (x - x0) / (x1 - x0)
                } else {
                    1.0
                };
                return u0 + (u1 - u0) * t;
            }
        }
        x
    }

    /// Her paint's `u` where her stern closes on her centreline: where a name across her
    /// rounded counter is centred; None where it does not close.
    pub fn stern_u(&self) -> Option<f64> {
        self.round_u.first().map(|&(_, u)| u)
    }

    /// How far round her sheer in plan from her centreline her stern's round runs, either
    /// side (RoundsIn); 0 where it does not close.
    pub fn round_reach(&self) -> f64 {
        match (self.round_u.first(), self.round_u.last()) {
            (Some(first), Some(last)) => last.1 - first.1,
            _ => 0.0,
        }
    }

    /// Her shell as drawn for the layout given: a ship under sail's (SailRig.UnderSail) with her lines.
    pub fn of(layout: &ShipLayout) -> HullShape {
        HullShape::new(
            layout
                .structure
                .as_ref()
                .expect("a layout with a structure"),
            sail_rig::under_sail(layout),
            false,
            Some(&layout.platforms),
        )
    }

    /// The outermost a side's line at a station stands at a height (At); NaN without asking
    /// where the height is past the line's ends.
    fn line_at(&self, side: usize, station: usize, y: f64, way: i32) -> f64 {
        if y > self.highest[side][station] + BEYOND || y < self.lowest[side][station] - BEYOND {
            return f64::NAN;
        }
        Self::at(&self.lines[side][station], y, way as f64)
    }

    /// Her ends faired: stations put in no further apart than EndStep over the last of her
    /// at either end, each a monotone cubic through her own (Fair), so her bow and her run
    /// close in curves and not in the straight facets of a few stations. Never further
    /// out at a height than the further out of the two stations about it.
    fn faired(&mut self) {
        let length = self.stations[self.stations.len() - 1] - self.stations[0];
        let run = FAIR_RUN.max(FAIR_SHARE * length);
        if !self.torn_fore {
            let last = self.stations.len() - 1;
            let mut start = last;
            while start > 0 && self.stations[start - 1] >= self.stations[last] - run {
                start -= 1;
            }
            self.refine(start, last, true);
        }

        if !self.torn_aft {
            let mut end = 0;
            while end + 1 < self.stations.len() && self.stations[end + 1] <= self.stations[0] + run
            {
                end += 1;
            }
            self.refine(0, end, true);
        }
    }

    /// How high the lowest of her decks stands across her at x, a station's length either
    /// way; infinity where none does.
    fn deck(&self, x: f64) -> f64 {
        let mut lowest = f64::INFINITY;
        for deck in &self.decks {
            if deck.area.position.x <= x + END_STEP && deck.area.end().x >= x - END_STEP {
                lowest = lowest.min(deck.height);
            }
        }
        lowest
    }

    /// A ship under sail drawn with a ship's lines where her data's sections end square: a
    /// bulwark round her waist, a rounded counter rising aft from her run to a taffrail
    /// under her poop in place of a flat transom down into the sea, and a stem sweeping
    /// up and forward from her forefoot to her stemhead in place of one standing upright
    /// over the water. All of it inside her data's shell but the waist's bulwark, which
    /// stands over her sheer and no higher than her poop and forecastle: her decks, her
    /// rails and her rooms stand where they stood (D6).
    fn sail(&mut self) {
        let count = self.stations.len();

        // The waist's bulwark: a side lower than her sheer both aft and fore of it.
        let tops: Vec<f64> = (0..count).map(|s| top(&self.lines[0][s])).collect();
        for station in 1..count.saturating_sub(1) {
            let mut aft_high = f64::NEG_INFINITY;
            let mut fore_high = f64::NEG_INFINITY;
            for (other, &t) in tops.iter().enumerate() {
                if other < station {
                    aft_high = aft_high.max(t);
                } else if other > station {
                    fore_high = fore_high.max(t);
                }
            }

            let raise = SAIL_BULWARK.min(aft_high.min(fore_high) - tops[station]);
            if raise <= LEVEL {
                continue;
            }

            self.bulwarks
                .insert(self.stations[station].to_bits(), raise);
            for side in 0..2 {
                let line = &mut self.lines[side][station];
                let last = line[line.len() - 1];
                line.push(Vec2::new(last.x, last.y + raise));
            }
        }

        self.counter();

        // Her stem, sweeping up and forward from her forefoot.
        if !self.torn_fore {
            let mut last = self.stations.len() - 1;
            let mut start = last;
            while start > 0 && self.stations[start - 1] >= self.stations[last] - BOW_RUN {
                start -= 1;
            }

            if start < last {
                last = self.refine(start, last, false);
                let from = self.stations[start];
                let to = self.stations[last];
                let forefoot = self.lines[0][start][0].y;
                let head = top(&self.lines[0][last]) - STEMHEAD;
                self.clipper = true;
                self.stem_from = from;
                self.stem_to = to;
                self.forefoot = forefoot;
                self.stem_head = head;
                for station in start + 1..=last {
                    let u = (self.stations[station] - from) / (to - from);
                    let stem = forefoot + (head - forefoot) * u.powf(1.0 / SWEEP);
                    for side in 0..2 {
                        self.lines[side][station] = cut(&self.lines[side][station], stem);
                    }
                }
            }
        }
    }

    /// Her counter, where her stern stands square and whole across her: her run rising aft
    /// to a taffrail under her sheer — Taffrail under it, or Clearance over her waterline
    /// if that is higher —, rounded in under her, in place of a flat transom down into
    /// the sea. Inside her data's shell: her decks, her rails and her rooms stand where
    /// they stood (D6), a room under it brought in onto it (MeshBuilder.Fit).
    fn counter(&mut self) {
        if self.torn_aft || widest(&self.lines[0][0]) <= LEVEL {
            return;
        }
        // Her run: as long as CounterRun on a ship of Reach or longer, in proportion on a
        // shorter one, never less than Overhang of her.
        let length = self.stations[self.stations.len() - 1] - self.stations[0];
        let run = (COUNTER_RUN * (length / REACH).min(1.0)).max(OVERHANG * length);
        let mut end = 0;
        while end + 1 < self.stations.len() && self.stations[end + 1] <= self.stations[0] + run {
            end += 1;
        }

        if end == 0 {
            return;
        }
        end = self.refine(0, end, false);
        let from = self.stations[0];
        let to = self.stations[end];

        // Under her lowest deck at each station, if that is lower than her sheer: her
        // taffrail Taffrail under it, or Clearance over her waterline if that is higher;
        // and under every deck forward of it by Rise a metre aft of that deck, so it
        // does not stand up in a fin aft of a deck.
        let mut tops = vec![0.0; end + 1];
        let mut cuts = vec![0.0; end + 1];
        let mut under = f64::INFINITY;
        for station in (0..=end).rev() {
            let t = (self.stations[station] - from) / (to - from);
            let top = top(&self.lines[0][station])
                .min(top(&self.lines[1][station]))
                .min(self.deck(self.stations[station]) - DECK_DEPTH);
            let foot = self.lines[0][station][0].y.min(self.lines[1][station][0].y);
            let taffrail = top.min((top - TAFFRAIL).max(self.waterline + CLEARANCE));
            let cut = top.min(foot + (foot.max(taffrail) - foot) * (1.0 - t * t).max(0.0).sqrt());
            under = if station == end {
                top
            } else {
                top.min(under + RISE * (self.stations[station + 1] - self.stations[station]))
            };
            tops[station] = top;
            cuts[station] = cut.min(under);
        }

        for station in 0..end {
            let t = (self.stations[station] - from) / (to - from);
            for side in 0..2 {
                let top = tops[station];
                let line = cornered(&self.lines[side][station], top);
                let foot = line[0].y;
                let cut_at = cuts[station];
                if cut_at <= foot + LEVEL {
                    continue;
                }

                let mut counter = rounded(
                    &cut(&line, cut_at),
                    &line,
                    KNEE * (top - cut_at) * (1.0 - t),
                );
                for point in counter.iter_mut() {
                    let low = if top - cut_at > LEVEL {
                        ((top - point.y) / (top - cut_at)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let narrow = 1.0 - BOWL * (1.0 - t) * low * low;
                    *point = Vec2::new(point.x * narrow, point.y);
                }

                self.lines[side][station] = counter;
            }
        }
        self.rounded_in_plan(end);
    }

    /// Her counter closed in plan where her data rounds her stern in under her poop but stops
    /// short of her centreline (a Titanic's elliptical counter: her data's sections every 0.4 m,
    /// the last still a few metres broad, so her end stood flat across, a box): from the station
    /// inboard of her end, her data's last, in to her centreline at her end on the curve her data
    /// rounds in on — her breadth as the root of the way from her end (a parabola, standing
    /// square to her centreline at her end and leaning out as her data's next stretch does) —,
    /// in ROUND_STEPS stations, the closer the nearer her end. Never out of her data's shell: her
    /// decks and rails stand where they stood. A stern her data keeps square across, no narrower
    /// at her end than PLAN_ROUND of her breadth at her counter's fore end (`end`), is left so.
    fn rounded_in_plan(&mut self, end: usize) {
        if end < 1 || self.stations[1] - self.stations[0] <= LEVEL {
            return;
        }
        for side in &self.lines {
            if widest(&side[0]) >= PLAN_ROUND * widest(&side[end]) || widest(&side[1]) <= LEVEL {
                return;
            }
        }

        let (from, next) = (self.stations[0], self.stations[1]);
        let ends = [0, 1].map(|station| [0, 1].map(|side| self.lines[side][station].clone()));
        for step in (0..ROUND_STEPS).rev() {
            let share = (step as f64 / ROUND_STEPS as f64).powi(2);
            for side in 0..2 {
                let line = blend(&ends[0][side], &ends[1][side], share);
                let reach = widest(&ends[1][side]) * share.sqrt();
                let line = narrowed(&line, (reach / widest(&line).max(LEVEL)).min(1.0));
                if step == 0 {
                    self.lines[side][0] = line;
                } else {
                    self.lines[side].insert(1, line);
                }
            }
            if step > 0 {
                self.stations.insert(1, from + (next - from) * share);
            }
        }
    }

    /// How high a ship under sail's waist bulwark stands over her data's sheer at a station
    /// of hers (Sail); 0 for none.
    pub(crate) fn bulwark(&self, station: f64) -> f64 {
        self.bulwarks
            .get(&station.to_bits())
            .copied()
            .unwrap_or(0.0)
    }

    /// Whether her stem sweeps up from her forefoot (Sail).
    pub(crate) fn clipper(&self) -> bool {
        self.clipper
    }

    /// Her swept stem's edge's top; NaN for none.
    pub(crate) fn stem_head(&self) -> f64 {
        self.stem_head
    }

    /// Where along her her swept stem's edge stands at a height: her forefoot's station under
    /// it, her stem's over its head; NaN for no swept stem.
    pub(crate) fn stem_x(&self, y: f64) -> f64 {
        if !self.clipper {
            return f64::NAN;
        }
        let share = ((y - self.forefoot) / (self.stem_head - self.forefoot)).clamp(0.0, 1.0);
        self.stem_from + (self.stem_to - self.stem_from) * share.powf(SWEEP)
    }

    /// Stations put in between two of hers, none further apart than EndStep, each with the
    /// lines blended from the two about it — faired, if told, through the station either
    /// side of those two as well (Fair). Returns where the second now is.
    fn refine(&mut self, from: usize, to: usize, fair: bool) -> usize {
        let stations = self.stations.clone();
        let lines = self.lines.clone();
        let mut added = 0;
        let mut station = to;
        while station > from {
            let aft = self.stations[station - 1];
            let fore = self.stations[station];
            let parts = ((fore - aft) / END_STEP).ceil() as i64;

            // A step in her sheer is drawn halfway between its stations (HullDrawing): faired,
            // it stays there.
            if fair
                && ((top(&self.lines[0][station - 1]) - top(&self.lines[0][station])).abs() > LEVEL
                    || (top(&self.lines[1][station - 1]) - top(&self.lines[1][station])).abs()
                        > LEVEL)
            {
                station -= 1;
                continue;
            }

            let before = station.saturating_sub(2);
            let after = (station + 1).min(stations.len() - 1);
            let xs = [stations[before], aft, fore, stations[after]];
            let mut part = parts - 1;
            while part >= 1 {
                let share = part as f64 / parts as f64;
                let blended: [Vec<Vec2>; 2] = std::array::from_fn(|side| {
                    let four = [
                        &lines[side][before],
                        &lines[side][station - 1],
                        &lines[side][station],
                        &lines[side][after],
                    ];
                    if fair {
                        fair_line(four, xs, share)
                    } else {
                        blend(four[1], four[2], share)
                    }
                });

                self.stations.insert(station, aft + (fore - aft) * share);
                let [starboard, port] = blended;
                self.lines[0].insert(station, starboard);
                self.lines[1].insert(station, port);
                added += 1;
                part -= 1;
            }
            station -= 1;
        }
        to + added
    }

    /// One side of an outline — side 1 for starboard, -1 for port — from her keel up to her sheer.
    pub fn side(outline: &[Vec2], side: f64) -> Vec<Vec2> {
        let count = outline.len();
        let mut points: Vec<Vec2> = Vec::new();
        for step in 0..count {
            let point = outline[if side > 0.0 {
                step
            } else {
                (count - step) % count
            }];
            if let Some(&before) = points.last() {
                let climbs = point.y > before.y + LEVEL;
                let stands_out =
                    point.y >= before.y - LEVEL && point.x * side >= before.x * side - LEVEL;
                if (!climbs && !stands_out) || point.x * side < -LEVEL {
                    break;
                }
            }
            points.push(point);
        }

        if points[0].x.abs() > LEVEL {
            points.insert(0, Vec2::new(0.0, points[0].y));
        }
        points
    }

    /// How far out her drawn shell stands at (x, y) on the side a way points to — 1 for
    /// starboard, -1 for port; NaN past her ends, under her keel or over her sheer there.
    /// Where only one of the two stations about x reaches y — a step in her sheer — that
    /// one's breadth, as far as halfway to the other.
    pub fn breadth(&self, x: f64, y: f64, way: i32) -> f64 {
        let stations = &self.stations;
        if x < stations[0] || x > stations[stations.len() - 1] {
            return f64::NAN;
        }
        let fore = self.fore(x);
        let side = if way > 0 { 0 } else { 1 };
        let aft_reach = self.line_at(side, fore - 1, y, way);
        let fore_reach = self.line_at(side, fore, y, way);
        let span = stations[fore] - stations[fore - 1];
        let share = if span > 0.0 {
            (x - stations[fore - 1]) / span
        } else {
            0.0
        };
        if aft_reach.is_nan() || fore_reach.is_nan() {
            return if share <= 0.5 { aft_reach } else { fore_reach };
        }
        aft_reach + (fore_reach - aft_reach) * share
    }

    /// Whether Breadth is a number at (x, y) on the side a way points to — whether her drawn
    /// shell stands there —, without walking her lines up to y: a line of two points or more
    /// reaches every height from its lowest point's to its highest's and no other (At), so
    /// whether each station about x reaches y is those two compared. Her eaves ask it four
    /// times of every point a face of hers is sorted by, only to learn whether the open air
    /// is past it, and walking her lines for it was most of what they cost (#312).
    pub fn reaches(&self, x: f64, y: f64, way: i32) -> bool {
        let stations = &self.stations;
        if x < stations[0] || x > stations[stations.len() - 1] {
            return false;
        }
        let fore = self.fore(x);
        let span = stations[fore] - stations[fore - 1];
        let share = if span > 0.0 {
            (x - stations[fore - 1]) / span
        } else {
            0.0
        };
        self.reaches_between(fore, share, y, way)
    }

    /// Whether a point is in the open air as her shell alone has it (Eaves.OpenAir), its x held
    /// between her ends: over her keel there (Keel), and no side of hers standing at its height
    /// (Reaches) — her stations searched once for both. Her eaves ask it of every point past a
    /// side of a cell a face of hers looks into, millions of a Titanic's (#312).
    pub(crate) fn over_keel_clear(&self, x: f64, y: f64, way: i32) -> bool {
        let stations = &self.stations;
        let x = x.clamp(stations[0], stations[stations.len() - 1]);
        if x < stations[0] || x > stations[stations.len() - 1] || x.is_nan() {
            return false;
        }
        let fore = self.fore(x);
        let span = stations[fore] - stations[fore - 1];
        let share = if span > 0.0 {
            (x - stations[fore - 1]) / span
        } else {
            0.0
        };
        let aft_keel = self.lines[0][fore - 1][0].y;
        let fore_keel = self.lines[0][fore][0].y;
        let keel = aft_keel + (fore_keel - aft_keel) * share;
        !keel.is_nan() && y > keel && !self.reaches_between(fore, share, y, way)
    }

    /// Whether a side of hers stands at a height between the station forward of x and the one
    /// aft of it, so far from that one (Reaches).
    fn reaches_between(&self, fore: usize, share: f64, y: f64, way: i32) -> bool {
        let side = if way > 0 { 0 } else { 1 };
        let aft_reaches = self.reached(side, fore - 1, y);
        let fore_reaches = self.reached(side, fore, y);
        if aft_reaches && fore_reaches {
            return true;
        }
        if share <= 0.5 {
            aft_reaches
        } else {
            fore_reaches
        }
    }

    /// Whether a side's line at a station reaches a height: LineAt a number there.
    fn reached(&self, side: usize, station: usize, y: f64) -> bool {
        self.lines[side][station].len() > 1
            && y >= self.lowest[side][station]
            && y <= self.highest[side][station]
    }

    /// The higher of the sheers of the two stations about x — over it she has no side —; NaN
    /// past her ends.
    pub fn sheer(&self, x: f64) -> f64 {
        if x < self.stations[0] || x > self.stations[self.stations.len() - 1] {
            return f64::NAN;
        }
        let fore = self.fore(x);

        // Each side's two lines in turn, as they always were: nothing made for it, as every
        // point of hers in none of her cells asks it (DrawnCellAt).
        let mut top = f64::NEG_INFINITY;
        for side in &self.lines {
            top = top.max(side[fore - 1][side[fore - 1].len() - 1].y);
            top = top.max(side[fore][side[fore].len() - 1].y);
        }
        top
    }

    /// How high her keel is at x: the foot of her drawn shell there; NaN past her ends.
    pub fn keel(&self, x: f64) -> f64 {
        let stations = &self.stations;
        if x < stations[0] || x > stations[stations.len() - 1] {
            return f64::NAN;
        }
        let fore = self.fore(x);
        let aft_keel = self.lines[0][fore - 1][0].y;
        let fore_keel = self.lines[0][fore][0].y;
        let span = stations[fore] - stations[fore - 1];
        aft_keel
            + (fore_keel - aft_keel)
                * if span > 0.0 {
                    (x - stations[fore - 1]) / span
                } else {
                    0.0
                }
    }

    /// The station forward of x, of the two about it: the first from the second on that
    /// stands at x or forward of it, else the last — found by halves, her stations running
    /// aft to forward (a long ship has hundreds, and her shell is asked of at every point
    /// sorted indoors or out).
    fn fore(&self, x: f64) -> usize {
        let stations = &self.stations;
        let mut low = 1;
        let mut high = stations.len() - 1;
        while low < high {
            let middle = (low + high) / 2;
            if stations[middle] < x {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The outermost a side's line stands at a height; NaN where it does not reach it.
    pub fn at(line: &[Vec2], y: f64, side: f64) -> f64 {
        let mut outermost = f64::NAN;
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a.y - y) * (b.y - y) > 0.0 {
                continue;
            }
            let z = if (b.y - a.y).abs() < 1e-9 {
                (a.x * side).max(b.x * side)
            } else {
                (a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)) * side
            };
            outermost = if outermost.is_nan() {
                z
            } else {
                outermost.max(z)
            };
        }
        outermost
    }
}

/// A counter's cut line with its bottom rounded: a quarter of an ellipse from her
/// centreline at its underside out to where it meets her side so high over it, never
/// further out than her data's line stands there, then her side on up as it was.
fn rounded(cut: &[Vec2], data: &[Vec2], rise: f64) -> Vec<Vec2> {
    let bottom = cut[0].y;
    let knee = bottom + rise;
    if rise <= LEVEL || knee >= top(cut) - LEVEL {
        return cut.to_vec();
    }

    let side = sign(outermost(data));
    let reach = HullShape::at(cut, knee, side);
    if reach.is_nan() || reach <= LEVEL {
        return cut.to_vec();
    }

    let mut points = Vec::new();
    for step in 0..=BILGE {
        let angle = PI * 0.5 * step as f64 / BILGE as f64;
        let y = bottom + rise * (1.0 - angle.cos());
        let mut z = reach * angle.sin();
        let bound = HullShape::at(data, y, side);
        if !bound.is_nan() {
            z = z.min(bound);
        }
        points.push(Vec2::new(z.max(0.0) * side, y));
    }

    points.extend(cut.iter().copied().filter(|p| p.y > knee + LEVEL));
    points
}

/// The heights a blend of two lines is read at: from the foot up to the lower top, and every
/// corner of either between.
fn blend_heights(one: &[Vec2], other: &[Vec2], foot: f64, top: f64) -> Vec<f64> {
    let mut heights = vec![foot, top];
    for line in [one, other] {
        for point in line {
            if point.y > foot && point.y < top {
                heights.push(point.y);
            }
        }
    }
    sorted_set(heights)
}

/// The line a share of the way from one line to another, height by height as her
/// breadth is read (Breadth): at every height either has a corner, as far out as the
/// two stand there, a line that does not reach it standing at her centreline. From
/// her keel between the two up to the lower top.
fn blend(one: &[Vec2], other: &[Vec2], share: f64) -> Vec<Vec2> {
    let side = if widest(one) > LEVEL {
        sign(outermost(one))
    } else {
        sign(outermost(other))
    };
    let foot = one[0].y + (other[0].y - one[0].y) * share;
    let top = top(one).min(top(other));
    let heights = blend_heights(one, other, foot, top);

    let mut blended = vec![Vec2::new(0.0, foot)];
    for y in heights {
        let a = HullShape::at(one, y, side);
        let b = HullShape::at(other, y, side);
        let a = if a.is_nan() { 0.0 } else { a };
        let b = if b.is_nan() { 0.0 } else { b };
        let z = a + (b - a) * share;
        blended.push(Vec2::new(z.max(0.0) * side, y));
    }
    blended
}

/// The line a share of the way from the second of four lines to the third, height by
/// height as Blend, each breadth on a curve through all four's there that never runs
/// past the two about it (a monotone cubic, Fritsch and Carlson's), nor in of the
/// straight line between them: her waterlines fair through her stations, not broken
/// at each.
fn fair_line(four: [&Vec<Vec2>; 4], xs: [f64; 4], share: f64) -> Vec<Vec2> {
    let one = four[1];
    let other = four[2];
    let side = if widest(one) > LEVEL {
        sign(outermost(one))
    } else {
        sign(outermost(other))
    };
    let foot = one[0].y + (other[0].y - one[0].y) * share;
    let top = top(one).min(top(other));
    let heights = blend_heights(one, other, foot, top);

    let span = xs[2] - xs[1];
    let mut faired = vec![Vec2::new(0.0, foot)];
    let mut v = [0.0; 4];
    for y in heights {
        for at in 0..4 {
            let reach = HullShape::at(four[at], y, side);
            v[at] = if reach.is_nan() { 0.0 } else { reach };
        }

        let slope = if span > LEVEL {
            (v[2] - v[1]) / span
        } else {
            0.0
        };
        let aft_slope = if xs[1] - xs[0] > LEVEL {
            (v[1] - v[0]) / (xs[1] - xs[0])
        } else {
            slope
        };
        let fore_slope = if xs[3] - xs[2] > LEVEL {
            (v[3] - v[2]) / (xs[3] - xs[2])
        } else {
            slope
        };
        let m1 = tangent(aft_slope, slope);
        let m2 = tangent(slope, fore_slope);
        let t = share;
        let t2 = t * t;
        let t3 = t2 * t;
        let mut z = (2.0 * t3 - 3.0 * t2 + 1.0) * v[1]
            + (t3 - 2.0 * t2 + t) * span * m1
            + (-2.0 * t3 + 3.0 * t2) * v[2]
            + (t3 - t2) * span * m2;
        // Out to her straight loft at least, so nothing that stood within her stands past
        // her; to the further out of the two at most.
        z = v[1].max(v[2]).min((v[1] + (v[2] - v[1]) * share).max(z));
        faired.push(Vec2::new(z * side, y));
    }
    faired
}

/// A monotone cubic's slope at a station between two of its spans' slopes: none where they
/// turn, else their harmonic mean.
fn tangent(before: f64, after: f64) -> f64 {
    if before * after <= 0.0 {
        0.0
    } else {
        2.0 * before * after / (before + after)
    }
}

fn outermost(line: &[Vec2]) -> f64 {
    let mut outermost = line[0];
    for &point in line {
        if point.x.abs() > outermost.x.abs() {
            outermost = point;
        }
    }
    outermost.x
}

/// A side's line cut from under a height: from her centreline there, out to where the line
/// crosses it, and on up.
fn cut(line: &[Vec2], height: f64) -> Vec<Vec2> {
    let height = height.min(top(line) - LEVEL);
    if height <= line[0].y + LEVEL {
        return line.to_vec();
    }

    let mut points = vec![Vec2::new(0.0, height)];
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.y <= height {
            continue;
        }
        if a.y < height {
            let at = (height - a.y) / (b.y - a.y);
            points.push(Vec2::new(a.x + (b.x - a.x) * at, height));
        }
        points.push(b);
    }
    points
}

/// A side's line with a corner put in at a height, so what stands over it is left as it is.
fn cornered(line: &[Vec2], height: f64) -> Vec<Vec2> {
    for index in 1..line.len() {
        let a = line[index - 1];
        let b = line[index];
        if a.y < height - LEVEL && b.y > height + LEVEL {
            let at = (height - a.y) / (b.y - a.y);
            let mut points = line.to_vec();
            points.insert(index, Vec2::new(a.x + (b.x - a.x) * at, height));
            return points;
        }
    }
    line.to_vec()
}

fn top(line: &[Vec2]) -> f64 {
    line[line.len() - 1].y
}

fn widest(line: &[Vec2]) -> f64 {
    line.iter().fold(0.0, |w: f64, p| w.max(p.x.abs()))
}

/// Whether a side's line closes over itself onto her centreline: the section of a
/// counter or of a bow under her forecastle, which her data has as the pod it floats
/// by and no more.
fn closed(line: &[Vec2]) -> bool {
    let top = line[line.len() - 1];
    line.len() > 2 && top.x.abs() < LEVEL && top.y > line[0].y + LEVEL
}

/// Draws her ends as a ship has them: a run of closed sections at her stern, or at her
/// bow, has each one's side carried from its widest point straight up, flaring, to the
/// sheer of the first whole section inboard, so her counter and her bow stand under
/// her poop and her forecastle and not as a pod past a cut-off hull. Whether her
/// stern was lifted.
fn lift(lines: &mut [Vec<Vec2>], way: f64) -> bool {
    let mut aft = 0;
    while aft < lines.len() && closed(&lines[aft]) {
        aft += 1;
    }
    if aft == lines.len() {
        return false;
    }

    let mut fore = lines.len() - 1;
    while fore > aft && closed(&lines[fore]) {
        fore -= 1;
    }

    for index in 0..aft {
        lines[index] = lifted(&lines[index], &lines[aft], way);
    }
    for index in fore + 1..lines.len() {
        lines[index] = lifted(&lines[index], &lines[fore], way);
    }
    aft > 0
}

fn lifted(line: &[Vec2], inboard: &[Vec2], way: f64) -> Vec<Vec2> {
    let mut widest = 0;
    for index in 1..line.len() {
        // The last of the points that stand as far out as any: the top of her side there.
        if line[index].x.abs() >= line[widest].x.abs() - LEVEL {
            widest = index;
        }
    }

    let sheer = inboard[inboard.len() - 1];
    if sheer.y <= line[widest].y + LEVEL {
        return line.to_vec();
    }

    let widest_out = line[widest].x.abs();
    let top = widest_out + (sheer.x.abs() - widest_out).max(0.0) * FLARE;
    let mut points: Vec<Vec2> = line[..=widest].to_vec();
    points.push(Vec2::new(top * way, sheer.y));
    points
}

/// A side's line a share as far out from her centreline.
fn narrowed(line: &[Vec2], share: f64) -> Vec<Vec2> {
    line.iter().map(|p| Vec2::new(p.x * share, p.y)).collect()
}
