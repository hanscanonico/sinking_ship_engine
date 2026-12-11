//! What a tick reads less of once she stands on end (ADR 0087), held to the plain answers over
//! every ship of the data along a sinking of hers, frame by frame: a zone's floor over its water
//! under a pose kept, her flooded share, a refuge chosen, the floor under a point down its column.

use crate::common;

use std::sync::Arc;

use common::bots::bot;
use common::{deck, sinking};
use indexmap::IndexMap;
use sim::ai::walk_graph::{LowestSeen, WalkGraph};
use sim::ai::walk_search::WalkSearch;
use sim::ai::BotRefuge;
use sim::faces::Up;
use sim::sinking::ship_fitting::FittingKind;
use sim::{
    BrawlRules, Faces, FunnelFall, MatchConfig, PropState, Shared, ShipLayout, ShipPose, SimMath,
    SinkSchedule, Surfaces, Ticks, Transform3D, Vec2, Vec3,
};

const DECK_UP: i32 = Up::Deck as i32;

/// The fleet's two liners: zones by the thousand, where the work counted is worth counting.
const LINERS: [&str; 2] = ["small_titanic", "titanic"];

/// Every ship a match may be played on: the fleet's, the test-only ones too.
fn fleet() -> Vec<String> {
    sinking::fleet().names()
}

/// Every layout of the data's ships folder, those no match sinks too.
fn ships() -> Vec<String> {
    let folder = common::data_root().join("ships");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .expect("the data's ships")
        .map(|entry| entry.expect("a ship").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A ship as a match of seed 1 sinks her: her poses, and the floors of each frame she turns onto.
struct Sunk {
    rules: Arc<BrawlRules>,
    schedule: Arc<SinkSchedule>,
    faces: Faces,
    graphs: IndexMap<i32, Shared<WalkGraph>>,
}

impl Sunk {
    fn new(name: &str) -> Sunk {
        let match_rules = Arc::new(sinking::match_rules("default"));
        let config = MatchConfig::from_rules(&match_rules, 1, 4, name, Some(&sinking::fleet()));
        let ship = Arc::clone(&config.ship);
        let faces = Faces::new(
            Arc::clone(&ship),
            Shared::new(deck::surfaces(&ship)),
            config.rules.brace_holds_to,
            true,
            None,
            0,
        );
        Sunk {
            rules: Arc::clone(&config.rules),
            schedule: config.schedule(),
            faces,
            graphs: IndexMap::new(),
        }
    }

    /// So many moments evenly apart from her sinking's first tick to its last, each with the
    /// ticks `after` it too: the tick, the frame she stands in by then, her pose read in it.
    fn stops(&mut self, count: i32, after: &[i32]) -> Vec<(i32, i32, Arc<ShipPose>)> {
        let last = SimMath::max_i32(self.schedule.end_tick() - 1, 0) as i64;
        let mut up = DECK_UP;
        let mut stops = Vec::new();
        for stop in 0..count {
            let from = (last * stop as i64 / (count - 1) as i64) as i32;
            for tick in std::iter::once(from).chain(after.iter().map(|more| from + more)) {
                let pose = self.schedule.pose_at(tick).of_piece(0);
                up = Faces::up_after(&pose, up, self.rules.brace_holds_to);
                stops.push((tick, up, self.faces.framed(&pose, up)));
            }
        }

        stops
    }

    /// The walk graph of a frame of hers, built the first time she stands in it.
    fn graph(&mut self, up: i32) -> Shared<WalkGraph> {
        if let Some(built) = self.graphs.get(&up) {
            return built.clone();
        }

        let layout = self.faces.layout(up);
        let surfaces = self.faces.surfaces(up, None);
        let graph = Shared::new(WalkGraph::new(layout, surfaces, Arc::clone(&self.rules)));
        self.graphs.insert(up, graph.clone());
        graph
    }
}

#[test]
fn a_points_height_alone_is_the_whole_points_to_the_bit() {
    let mut sunk = Sunk::new("steamer");
    let layout = sunk.faces.layout(DECK_UP);
    let mut asked = 0;
    for (_, _, pose) in sunk.stops(40, &[]) {
        for deck in &layout.platforms {
            for corner in [deck.area.position, deck.area.end(), deck.area.get_center()] {
                let point = Vec3::new(corner.x, deck.height, corner.y);
                let whole: Vec3 = pose.transform * point;
                assert_eq!(pose.transform.height_of(point).to_bits(), whole.y.to_bits());
                asked += 1;
            }
        }
    }

    assert!(asked > 0);
    let lifted = Transform3D::new(sim::Basis::IDENTITY, Vec3::new(0.0, -0.0, 0.0));
    let on = Vec3::new(1.0, -0.0, 2.0);
    assert_eq!(
        lifted.height_of(on).to_bits(),
        (lifted * on).y.to_bits(),
        "and a zero's sign"
    );
}

/// Every zone's floor over its water asked of a pose kept (WalkGraph::lowest_under) is what the
/// graph answers of every zone at once under that pose, to the bit: under the pose it knows, and
/// under the poses of earlier stops once it knows a later one — as a refuge asks them.
#[test]
fn a_zones_floor_over_its_water_under_a_pose_kept_is_the_graphs_of_every_zone() {
    let (mut awash, mut turned) = (0, 0);
    for name in fleet() {
        let mut sunk = Sunk::new(&name);
        let mut kept: Vec<(i32, LowestSeen, Vec<f64>)> = Vec::new();
        let mut asked = 0;
        for (tick, up, pose) in sunk.stops(12, &[]) {
            let graph = sunk.graph(up);
            let plain = graph.borrow_mut().lowest_all(&pose).to_vec();
            kept.push((up, graph.borrow().lowest_seen(&pose), plain));
            let graph = graph.borrow();
            for (_, seen, plain) in kept.iter().rev().take(3).filter(|(of, ..)| *of == up) {
                for (zone, &lowest) in plain.iter().enumerate() {
                    let under = graph.lowest_under(zone as i32, seen);
                    assert_eq!(
                        under.to_bits(),
                        lowest.to_bits(),
                        "{name} at tick {tick}, frame {up}: zone {zone}"
                    );
                    asked += 1;
                    awash += usize::from(lowest < 0.0);
                    turned += usize::from(up != DECK_UP);
                }
            }
        }

        assert!(asked > 0, "{name}: no zone asked");
    }

    assert!(awash > 0, "no floor of any of them under its water");
    assert!(turned > 0, "none of them asked in a frame she turned onto");
}

/// Her flooded share, its areas read off her layout once (WalkGraph::flooded_share), is the sum
/// platform by platform of each area whose middle the pose has wet (ShipPose::wet_at, in the
/// cell its 32-bit point lies in, where StillPoints looks for it), to the bit.
#[test]
fn her_flooded_share_is_her_platforms_summed_one_by_one() {
    let mut under = 0;
    for name in fleet() {
        let mut sunk = Sunk::new(&name);
        for (tick, up, pose) in sunk.stops(12, &[]) {
            let graph = sunk.graph(up);
            let layout = sunk.faces.layout(up);
            let mut flooded = 0.0;
            let mut whole = 0.0;
            for (platform, deck) in layout.platforms.iter().enumerate() {
                let area = graph.borrow().platform_area(platform as i32);
                let middle = deck.area.get_center();
                let at = Vec3::new(middle.x, deck.height, middle.y);
                let wet = pose.wet_at(at, pose.world_height(at), pose.cell_at(at.held()));
                whole += area;
                flooded += if wet { area } else { 0.0 };
            }

            let plain = if whole > 0.0 { flooded / whole } else { 0.0 };
            let share = graph.borrow_mut().flooded_share(&pose);
            assert_eq!(
                share.to_bits(),
                plain.to_bits(),
                "{name} at tick {tick}, frame {up}"
            );
            under += usize::from(share > 0.0);
        }
    }

    assert!(under > 0, "none of them ever flooded");
}

/// BotRefuge as it chose before ADR 0087: every zone's floor over its water copied at each
/// look, and every zone reached marked down by the water seen rising.
struct PlainRefuge {
    window: i32,
    rise_seconds: f64,
    keep: f64,
    then: Vec<f64>,
    then_tick: i32,
    now: Vec<f64>,
    now_tick: i32,
}

impl PlainRefuge {
    fn new() -> PlainRefuge {
        let profile = bot();
        PlainRefuge {
            window: Ticks::from_seconds(profile.refuge_window_s),
            rise_seconds: profile.refuge_rise_s,
            keep: profile.refuge_keep_m,
            then: Vec::new(),
            then_tick: -1,
            now: Vec::new(),
            now_tick: -1,
        }
    }

    fn choose(
        &mut self,
        graph: &mut WalkGraph,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        tick: i32,
        kept: i32,
    ) -> i32 {
        if tick != self.now_tick {
            let passed = self.then_tick < 0 || tick - self.then_tick >= self.window;
            if self.now_tick >= 0 && passed {
                std::mem::swap(&mut self.then, &mut self.now);
                self.then_tick = self.now_tick;
            }

            self.now = graph.lowest_all(pose).to_vec();
            self.now_tick = tick;
        }

        let mut best = WalkGraph::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let mut kept_height = f64::NEG_INFINITY;
        let reached = found.reached().to_vec();
        for (at, &reach) in reached.iter().enumerate() {
            let zone = at as i32;
            if reach == 0 || graph.doomed(zone, pose) {
                continue;
            }

            let mut rise = 0.0;
            if self.then_tick >= 0 && self.now_tick > self.then_tick {
                let seconds = Ticks::to_seconds(self.now_tick - self.then_tick);
                rise = SimMath::max((self.then[at] - self.now[at]) / seconds, 0.0);
            }

            let height = graph.world_height(zone, pose) - (rise * self.rise_seconds);
            if zone == kept {
                kept_height = height;
            }

            if height > best_height {
                best = zone;
                best_height = height;
            }
        }

        if kept_height > f64::NEG_INFINITY
            && (pose.lurch != 0.0 || best_height <= kept_height + self.keep)
        {
            return kept;
        }

        best
    }
}

/// A body searching from the middles of three floors of each frame she stands in, a look every
/// think of a few and then a window later: the refuge chosen is the one chosen with every zone
/// marked down, its last kept; and on a liner it marks down a small share of the zones reached.
#[test]
fn a_refuge_is_chosen_as_with_every_zone_marked_down_and_marks_down_few() {
    let step = deck::rules().step_height;
    for name in fleet() {
        let mut sunk = Sunk::new(&name);
        let mut bodies: IndexMap<(i32, usize), (BotRefuge, PlainRefuge, i32)> = IndexMap::new();
        let (mut chosen_some, mut reached_all, mut marked_all) = (0, 0u64, 0u64);
        let stops = if LINERS.contains(&name.as_str()) {
            16
        } else {
            30
        };
        for (tick, up, pose) in sunk.stops(stops, &[8, 16]) {
            let graph = sunk.graph(up);
            let layout = sunk.faces.layout(up);
            let surfaces = graph.borrow().surfaces();
            let floors = layout.platforms.len();
            for start in [0, floors / 2, floors.saturating_sub(1)] {
                let Some(deck) = layout.platforms.get(start) else {
                    continue;
                };
                let middle = deck.area.get_center();
                let at = Vec3::new(middle.x, deck.height, middle.y);
                let on = surfaces.borrow().under(at, step, Surfaces::NONE);
                let (refuge, plain, kept) = bodies.entry((up, start)).or_insert_with(|| {
                    let refuge = BotRefuge::new(graph.clone(), bot());
                    (refuge, PlainRefuge::new(), WalkGraph::NONE)
                });
                let mut found = graph.borrow_mut().search(at, on, &pose, true, false, None);
                let before = refuge.marked_down();
                let chosen = refuge.choose(&mut found, &pose, tick, *kept);
                let plainly = plain.choose(&mut graph.borrow_mut(), &mut found, &pose, tick, *kept);
                assert_eq!(
                    chosen, plainly,
                    "{name} at tick {tick}, frame {up}, from floor {start}"
                );
                *kept = chosen;
                chosen_some += usize::from(chosen != WalkGraph::NONE);
                marked_all += refuge.marked_down() - before;
                reached_all += found.reached().iter().map(|&one| one as u64).sum::<u64>();
            }
        }

        assert!(chosen_some > 0, "{name}: no refuge chosen");
        assert!(marked_all <= reached_all, "{name}");
        if LINERS.contains(&name.as_str()) {
            assert!(
                marked_all > 0 && marked_all * 20 < reached_all,
                "{name}: {marked_all} zones marked down of {reached_all} reached"
            );
        }
    }
}

/// A ship as a late pose leaves her (floor_plan's): every third deck by name collapsed, her
/// funnels down toward her bow, a railing in five broken, her crates where they started.
fn wrecked(layout: &Arc<ShipLayout>) -> Surfaces {
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let mut decks: Vec<&String> = Vec::new();
    for platform in &layout.platforms {
        if !decks.contains(&&platform.name) {
            decks.push(&platform.name);
        }
    }

    pose.collapsed = decks
        .iter()
        .skip(2)
        .step_by(3)
        .map(|&n| n.clone())
        .collect();
    if let Some(structure) = &layout.structure {
        for fitting in &structure.fittings {
            if fitting.kind == FittingKind::Funnel {
                let fall = FunnelFall::new(fitting, Vec2::new(1.0, 0.0), 0, 30, 60);
                pose.felled.push(fall);
            }
        }
    }

    pose.falls = pose.felled.clone();
    let broken: Vec<i32> = (1..layout.railings.len() as i32).step_by(5).collect();
    let mut surfaces = deck::surfaces(layout);
    surfaces.honour(
        &Arc::new(pose),
        Some(&broken),
        Some(&PropState::from_layout(layout)),
        false,
    );
    surfaces
}

/// Points over a layout's floors — each floor's middle, a corner of it, a point off its edge,
/// one floor in `stride` — and a grid over all of her; each at heights about its floor's.
fn points_over(layout: &ShipLayout, stride: usize, step: f64) -> Vec<Vec3> {
    let mut points = Vec::new();
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let rises = [0.0, 1.0e-7, -1.0e-7, step, -step, 2.9, 60.0];
    for (index, deck) in layout.platforms.iter().enumerate() {
        let (from, to) = (deck.area.position, deck.area.end());
        low = Vec3::new(
            SimMath::min(low.x, from.x),
            SimMath::min(low.y, deck.height),
            SimMath::min(low.z, from.y),
        );
        high = Vec3::new(
            SimMath::max(high.x, to.x),
            SimMath::max(high.y, deck.height),
            SimMath::max(high.z, to.y),
        );
        if index % stride != 0 {
            continue;
        }

        let middle = deck.area.get_center();
        let inside = from + Vec2::new(0.05, 0.05);
        let outside = to + Vec2::new(0.05, 0.0);
        for over in [middle, from, inside, outside] {
            for rise in rises {
                points.push(Vec3::new(over.x, deck.height + rise, over.y));
            }
        }
    }

    if points.is_empty() {
        return points;
    }

    for along in 0..=20 {
        for across in 0..=12 {
            for up in 0..=6 {
                let share = Vec3::new(along as f64 / 20.0, up as f64 / 6.0, across as f64 / 12.0);
                points.push(Vec3::new(
                    SimMath::lerp(low.x - 1.0, high.x + 1.0, share.x),
                    SimMath::lerp(low.y - 1.0, high.y + 4.0, share.y),
                    SimMath::lerp(low.z - 1.0, high.z + 1.0, share.z),
                ));
            }
        }
    }

    points
}

/// How many of the points have a floor under them, each asked down its column and by a scan
/// (Surfaces::highest_scanned) with her own floors alone, her blockers' tops, her crates' lids,
/// and with her first crate's lid left out: the same surface every time.
fn landings(name: &str, surfaces: &Surfaces, layout: &ShipLayout, points: &[Vec3]) -> usize {
    let floors = (layout.platforms.len() + layout.ramps.len()) as i32;
    let all = surfaces.count() + surfaces.stands.count();
    let mut found = 0;
    for &point in points {
        for (bound, except) in [
            (floors, Surfaces::NONE),
            (surfaces.count(), Surfaces::NONE),
            (all, Surfaces::NONE),
            (all, 0),
        ] {
            let down = surfaces.highest_at_or_below(point, bound, except);
            let scanned = surfaces.highest_scanned(point, bound, except);
            assert_eq!(
                down, scanned,
                "{name}: under {point:?} of her first {bound} surfaces, crate {except} left out"
            );
            found += usize::from(down != Surfaces::NONE);
        }

        assert_eq!(surfaces.landing(point, Surfaces::NONE), {
            surfaces.highest_scanned(point, all, Surfaces::NONE)
        });
    }

    found
}

/// The floor under a point, found down its column of levels (LevelColumns), is the one a scan
/// of the column finds: on every ship whole and wrecked, and in each frame she may turn onto,
/// where a column stands hundreds of floors high. A column is read once, however often asked.
#[test]
fn the_floor_under_a_point_is_found_down_its_column_as_by_a_scan() {
    let step = deck::rules().step_height;
    for name in ships() {
        let liner = LINERS.contains(&name.as_str());
        let layout = Arc::new(deck::layout(&name));
        let points = points_over(&layout, if liner { 23 } else { 1 }, step);
        let mut whole = deck::surfaces(&layout);
        let stood = PropState::from_layout(&layout);
        let pose = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
        whole.honour(&pose, Some(&[]), Some(&stood), false);
        assert_eq!(whole.level_columns_read(), 0, "{name}: none read unasked");
        let found = landings(&name, &whole, &layout, &points);
        assert!(found > 0, "{name}: a floor under some point");
        let read = whole.level_columns_read();
        assert!(read > 0, "{name}: columns read");
        landings(&name, &whole, &layout, &points);
        assert_eq!(whole.level_columns_read(), read, "{name}: each read once");
        landings(&name, &wrecked(&layout), &layout, &points);

        let mut faces = Faces::new(
            Arc::clone(&layout),
            Shared::new(deck::surfaces(&layout)),
            deck::rules().brace_holds_to,
            true,
            None,
            0,
        );
        for up in 1..Up::COUNT {
            let framed = faces.layout(up);
            let surfaces = faces.surfaces(up, None);
            let points = points_over(&framed, if liner { 23 } else { 1 }, step);
            let found = landings(&name, &surfaces.borrow(), &framed, &points);
            assert!(found > 0 || points.is_empty(), "{name}, frame {up}");
        }
    }
}
