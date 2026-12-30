//! The iceberg (C4): Unity's IcebergTests, the bergs read out of assets/models/icebergs.glb.

use crate::common;
use crate::sinking_common;

use drawing::ice_carving;
use drawing::iceberg::Iceberg;
use drawing::iceberg_planner::{self as planner_mod, IcebergPlanner, Model};
use sim::ship_layout::ShipLayout;
use sim::sinking::iceberg_hit::IcebergHit;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const HIT_TICK: i32 = 1100;
const SEED: i64 = 1701;
const CAMERA_FAR: f64 = 800.0;
const SHIPS: [&str; 3] = ["trawler", "steamer", "titanic"];

/// By node name, each in the part's own frame.
fn kit() -> &'static BTreeMap<String, Model> {
    static KIT: OnceLock<BTreeMap<String, Model>> = OnceLock::new();
    KIT.get_or_init(|| {
        let path = format!(
            "{}/../../assets/models/icebergs.glb",
            env!("CARGO_MANIFEST_DIR")
        );
        let (document, buffers, _) = gltf::import(path).expect("icebergs.glb");
        let mut parts = BTreeMap::new();
        for node in document.nodes() {
            let Some(name) = node.name() else { continue };
            if !planner_mod::BERGS.contains(&name) && !planner_mod::GROWLERS.contains(&name) {
                continue;
            }

            let (mut corners, mut normals) = (Vec::new(), Vec::new());
            gather(
                &node,
                glam::Mat4::IDENTITY,
                &buffers,
                &mut corners,
                &mut normals,
            );
            parts.insert(name.to_string(), Model::new(corners, normals));
        }

        parts
    })
}

fn gather(
    node: &gltf::Node,
    to_part: glam::Mat4,
    buffers: &[gltf::buffer::Data],
    corners: &mut Vec<Vec3>,
    normals: &mut Vec<Vec3>,
) {
    if let Some(mesh) = node.mesh() {
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|b| Some(&buffers[b.index()]));
            let points: Vec<[f32; 3]> = reader.read_positions().unwrap().collect();
            let facing: Vec<[f32; 3]> = reader.read_normals().unwrap().collect();
            let order: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..points.len() as u32).collect(),
            };
            for index in order {
                let p = to_part.transform_point3(glam::Vec3::from(points[index as usize]));
                let n = to_part
                    .transform_vector3(glam::Vec3::from(facing[index as usize]))
                    .normalize();
                corners.push(Vec3::new(p.x as f64, p.y as f64, p.z as f64));
                normals.push(Vec3::new(n.x as f64, n.y as f64, n.z as f64));
            }
        }
    }

    for child in node.children() {
        let local = glam::Mat4::from_cols_array_2d(&child.transform().matrix());
        gather(&child, to_part * local, buffers, corners, normals);
    }
}

fn model(name: &str) -> Model {
    kit()
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("icebergs.glb has no {name}"))
}

/// Over the middle third of her hit zone, 0.8 m under her waterline aft, deeper forward.
fn hit(layout: &ShipLayout, side: i32) -> IcebergHit {
    let zone = layout.structure.as_ref().unwrap().hit_zone_x;
    IcebergHit {
        moment: Ticks::to_seconds(HIT_TICK),
        side,
        start_x: zone.x + (zone.y - zone.x) * 0.4,
        length: (zone.y - zone.x) * 0.3,
        depth_start: 0.8,
        depth_end: 1.4,
        width: 0.05,
        bite: 0.5,
        ..Default::default()
    }
}

fn planner(layout: &ShipLayout, side: i32, seed: i64, sea_depth: f64) -> IcebergPlanner {
    IcebergPlanner::new(
        &hit(layout, side),
        HIT_TICK,
        layout,
        seed,
        &model,
        None,
        sea_depth,
    )
}

fn steamer_planner(side: i32) -> IcebergPlanner {
    planner(&common::load_ship("steamer"), side, SEED, f64::INFINITY)
}

#[test]
fn every_berg_and_growler_is_in_the_kit() {
    for name in planner_mod::BERGS {
        let m = model(name);
        assert!(m.corners.len() > 300, "{name}");
        assert!(
            (m.most.y - planner_mod::BERG_HEIGHT).abs() < 0.05,
            "{name}: 10 m over the sea"
        );
        assert!((m.least.y + 21.0).abs() < 0.05, "{name}: 21 m under it");
        assert!(
            m.most.z > -m.least.z,
            "{name}: its spur along +z, toward her"
        );
    }

    for name in planner_mod::GROWLERS {
        assert!(model(name).corners.len() > 100, "{name}");
    }
}

#[test]
fn it_looms_ahead_off_the_struck_side_and_closes_in() {
    let layout = common::load_ship("steamer");
    let struck = hit(&layout, 1);
    for side in [1, -1] {
        let p = planner(&layout, side, SEED, f64::INFINITY);
        let fore = p.spur_at(HIT_TICK as f64);
        let mut last = f64::INFINITY;
        for tick in (0..HIT_TICK).step_by(50) {
            let spur = p.spur_at(tick as f64);
            assert!(spur.x > struck.end_x(), "ahead of the gash's fore end");
            assert!(
                spur.z * side as f64 > fore.z * side as f64,
                "off her struck side"
            );
            assert!(
                p.pose_at(tick as f64).origin.z * side as f64 > 0.0,
                "the berg itself on that side"
            );
            let off = spur.distance_to(fore);
            assert!(off < last, "closing in");
            last = off;
        }

        assert!(
            p.pose_at(0.0).origin.length() < CAMERA_FAR,
            "short of the far plane"
        );
    }
}

/// Metres a second along her.
fn her_speed(p: &IcebergPlanner, tick: i32) -> f64 {
    let along = |tick: i32| p.spur_at(tick as f64).x;
    (along(tick) - along(tick + 1)) * Ticks::RATE as f64
}

#[test]
fn she_comes_to_the_ice_as_fast_as_a_ship_steams_and_slows_till_she_strikes() {
    for name in SHIPS {
        let layout = common::load_ship(name);
        let p = planner(&layout, 1, SEED, f64::INFINITY);
        let scrapes = her_speed(&p, HIT_TICK + 30);
        let cruise = her_speed(&p, 0);
        assert!(
            (planner_mod::CRUISE_LEAST - 0.01..12.0).contains(&cruise),
            "{name}: {cruise} m/s"
        );
        assert!((her_speed(&p, 600) - cruise).abs() < 1e-6, "{name}: steady");
        let mut last = cruise;
        for tick in (HIT_TICK - 240..HIT_TICK).step_by(30) {
            let speed = her_speed(&p, tick);
            assert!(speed <= last + 1e-6, "{name}: slowing, {speed} at {tick}");
            last = speed;
        }
        let strikes = her_speed(&p, HIT_TICK - 1);
        assert!((strikes - scrapes).abs() < 0.1, "{name}: no jump");
        assert!(p.way(0.0) > 0.99, "{name}: at her full way");
        assert!(p.way(HIT_TICK as f64 + 36_000.0) < 0.01, "{name}: at rest");
    }
}

#[test]
fn the_sea_goes_by_her_as_the_ice_in_it_does() {
    let (config, schedule) = sinking_common::sim("steamer", "1701");
    let berg = Iceberg::make(&schedule, &config.ship, config.match_seed, &model)
        .expect("the steamer is struck");
    let lies = |tick: f64| {
        let at = berg.show(tick).berg.origin;
        glam::Vec2::new(at.x as f32, at.z as f32) - berg.stream(tick).gone
    };
    let struck = schedule.hit_tick() as f64;
    assert_eq!(berg.stream(0.0).gone, glam::Vec2::ZERO);
    for tick in [0.0, 100.5, struck, struck + 100.0, struck + 3000.0] {
        let off = lies(tick).distance(lies(0.0));
        assert!(off < 1e-3, "it lies still in the water: {off} m at {tick}");
        let (here, next) = (berg.stream(tick), berg.stream(tick + 1.0));
        let went = (next.gone - here.gone) * Ticks::RATE as f32;
        assert!(went.distance(here.going) < 0.01, "as fast as it is told");
    }
}

#[test]
fn its_spur_scrapes_the_gash_fore_to_aft_through_the_strike() {
    let layout = common::load_ship("steamer");
    let structure = layout.structure.clone().unwrap();
    for side in [1, -1] {
        let struck = hit(&layout, side);
        let p = planner(&layout, side, SEED, f64::INFINITY);
        assert_eq!(
            p.scrape_end - p.hit_tick,
            Ticks::from_seconds(planner_mod::GASH_SECONDS)
        );
        assert!(
            (p.spur_at(HIT_TICK as f64).x - struck.end_x()).abs() < 0.01,
            "from its fore end"
        );
        assert!(
            (p.spur_at(p.scrape_end as f64).x - struck.start_x).abs() < 0.01,
            "to its aft"
        );
        let mut last = f64::INFINITY;
        for tick in (HIT_TICK..=p.scrape_end).step_by(15) {
            let spur = p.spur_at(tick as f64);
            assert!(spur.x <= last, "running aft");
            last = spur.x;
            assert!(
                (spur.y + struck.depth_at(spur.x)).abs() < 0.01,
                "at the gash's depth"
            );
            let shell = structure
                .section_at(spur.x)
                .unwrap()
                .shell_at(spur.y + structure.waterline_y, side);
            assert!(
                (spur.z - shell).abs() < 0.25,
                "on her shell, as sampled every 2 m"
            );
            let blade = p.pose_at(tick as f64) * p.spur(spur.y);
            assert!(blade.distance_to(spur) < 0.01, "the berg's spur is there");
        }
    }
}

#[test]
fn nothing_of_it_over_the_sea_cuts_into_her() {
    for name in SHIPS {
        let layout = common::load_ship(name);
        let structure = layout.structure.clone().unwrap();
        let aft = structure
            .sections
            .iter()
            .fold(f64::INFINITY, |m, s| m.min(s.x - s.length * 0.5));
        let fore = structure
            .sections
            .iter()
            .fold(f64::NEG_INFINITY, |m, s| m.max(s.x + s.length * 0.5));
        for side in [1, -1] {
            let p = planner(&layout, side, SEED, f64::INFINITY);
            let mut over: Vec<Vec3> = p.shape().iter().copied().filter(|c| c.y >= 0.0).collect();
            over.sort_by_key(|c| [c.x, c.y, c.z].map(f64::to_bits));
            over.dedup();
            for tick in (0..p.scrape_end + 600).step_by(20) {
                let pose = p.pose_at(tick as f64);
                for &corner in &over {
                    let at = pose * corner;
                    if at.x < aft || at.x > fore {
                        continue;
                    }

                    assert!(
                        at.z * side as f64 > planner_mod::beam_at(&structure, at.x),
                        "{name}: clear of her side at tick {tick}"
                    );
                }
            }
        }
    }
}

#[test]
fn it_drifts_astern_and_away_and_stays_in_sight() {
    let layout = common::load_ship("steamer");
    for side in [1, -1] {
        let struck = hit(&layout, side);
        let p = planner(&layout, side, SEED, f64::INFINITY);
        let mut last = p.spur_at(p.scrape_end as f64);
        for seconds in [1.0, 5.0, 20.0, 60.0, 300.0] {
            let spur = p.spur_at((p.scrape_end + Ticks::from_seconds(seconds)) as f64);
            assert!(spur.x < last.x, "falling astern");
            assert!(spur.x < struck.start_x, "astern of the gash");
            assert!(
                spur.z * side as f64 > last.z * side as f64,
                "and away from her"
            );
            last = spur;
        }

        let hours = p.pose_at((p.scrape_end + Ticks::from_seconds(7200.0)) as f64);
        assert!(
            hours.origin.length() < CAMERA_FAR * 0.75,
            "still in sight hours on"
        );
        assert!(
            hours.origin.length() > planner_mod::DRIFT_LEAST * 0.5,
            "well astern"
        );
    }
}

#[test]
fn it_goes_off_at_the_speed_it_scraped_at() {
    for name in SHIPS {
        let p = planner(&common::load_ship(name), 1, SEED, f64::INFINITY);
        let end = p.scrape_end as f64;
        let scraping = p.spur_at(end - 1.0).distance_to(p.spur_at(end));
        let going = p.spur_at(end).distance_to(p.spur_at(end + 1.0));
        assert!(
            (going - scraping).abs() <= scraping * 0.05,
            "{name}: no jolt"
        );
    }
}

#[test]
fn its_pose_is_a_pure_function_of_the_tick() {
    let ticks = [0.0, 500.0, 1099.5, 1100.0, 1180.25, 1310.0, 5000.0, 90000.0];
    let forward = steamer_planner(1);
    let backward = steamer_planner(1);
    let seen: Vec<_> = ticks.iter().map(|&t| forward.pose_at(t)).collect();
    for index in (0..ticks.len()).rev() {
        assert_eq!(
            backward.pose_at(ticks[index]),
            seen[index],
            "the same whenever it is asked"
        );
    }

    assert_eq!(
        backward.shape(),
        forward.shape(),
        "the same berg for the same seed"
    );
    let between = forward.spur_at(1180.5);
    assert!(
        between.x >= forward.spur_at(1181.0).x && between.x <= forward.spur_at(1180.0).x,
        "drawn between"
    );
}

#[test]
fn it_towers_over_each_ships_deck_and_is_sized_to_her() {
    let mut heights = Vec::new();
    for name in SHIPS {
        let layout = common::load_ship(name);
        let p = planner(&layout, 1, SEED, f64::INFINITY);
        let top = layout
            .platforms
            .iter()
            .fold(f64::NEG_INFINITY, |m, pl| m.max(pl.height));
        let waterline = layout.structure.as_ref().unwrap().waterline_y;
        assert!(
            p.height > (top - waterline) * 1.3,
            "{name}: towering over her decks"
        );
        assert!(p.depth > p.height, "mostly under the sea");
        heights.push(p.height);
        let lowest = p.shape().iter().fold(f64::INFINITY, |m, c| m.min(c.y));
        assert!(
            (lowest + p.depth * planner_mod::FOOT).abs() < 0.01,
            "down to its foot"
        );
    }

    assert!(
        heights[0] < heights[1],
        "a trawler's berg under a steamer's"
    );
    assert!(heights[1] < heights[2], "a steamer's under the Titanic's");
}

#[test]
fn it_stands_on_shallow_ground_without_going_through_it() {
    let p = planner(&common::load_ship("steamer"), 1, SEED, 12.0);
    assert!(p.depth <= 12.0 * planner_mod::SEA_SHARE + 1e-9);
}

#[test]
fn a_growler_floats_awash_not_on_top_of_the_sea() {
    let p = steamer_planner(1);
    assert!(!p.floating().is_empty());
    for growler in p.floating() {
        let m = model(&growler.model);
        let top = growler.at.y + m.most.y * growler.size;
        let foot = growler.at.y + m.least.y * growler.size;
        assert!(
            (top / (top - foot) - planner_mod::GROWLER_FREEBOARD).abs() < 1e-9,
            "{}",
            growler.model
        );
    }
}

#[test]
fn its_growlers_float_clear_of_it_on_its_side_away_from_her() {
    let p = steamer_planner(1);
    let growlers = p.floating();
    let count = growlers.len() as i32;
    assert!((planner_mod::GROWLER_COUNT_LEAST..=planner_mod::GROWLER_COUNT_MOST).contains(&count));
    for growler in growlers {
        assert!(growler.at.z < 0.0, "away from her, behind its spur");
        assert!(
            Vec3::new(growler.at.x, 0.0, growler.at.z).length() > p.radius,
            "clear of its foot"
        );
    }

    assert_eq!(
        p.growler_at(0, 123.0),
        p.growler_at(0, 123.0),
        "rocking the same whenever asked"
    );
}

#[test]
fn the_berg_of_a_match_is_drawn_at_sea_level() {
    let (config, schedule) = sinking_common::sim("steamer", "1701");
    let berg = Iceberg::make(&schedule, &config.ship, config.match_seed, &model)
        .expect("the steamer is struck");
    let shown = berg.show(schedule.hit_tick() as f64);
    assert!(shown.berg.origin.y.abs() < 1e-9, "on the sea");
    assert_eq!(shown.growlers.len(), berg.planner().floating().len());
    let (vertices, order) = berg.berg_mesh();
    assert!(vertices.len() > berg.planner().shape().len(), "cut finer");
    assert_eq!(order.len(), vertices.len());
}

fn drawn_bergs() -> Vec<(String, Iceberg)> {
    SHIPS
        .iter()
        .map(|&name| {
            let (config, schedule) = sinking_common::sim(name, "1701");
            let berg = Iceberg::make(&schedule, &config.ship, config.match_seed, &model)
                .unwrap_or_else(|| panic!("{name} is struck"));
            (name.to_string(), berg)
        })
        .collect()
}

#[test]
fn the_drawn_ice_is_carved_within_its_budget_and_faceted() {
    for (name, berg) in drawn_bergs() {
        let (vertices, _) = berg.berg_mesh();
        let faces = vertices.len() / 3;
        assert!(
            faces <= ice_carving::BERG_TRIANGLES,
            "{name}: {faces} faces"
        );
        assert!(faces > berg.planner().shape().len(), "{name}: cut finer");
        // Facets: three corners facing within half a degree of one another.
        let near = |a: [f32; 3], b: [f32; 3]| {
            a.iter().zip(&b).map(|(x, y)| x * y).sum::<f32>() > 0.5f32.to_radians().cos()
        };
        let flat = vertices
            .chunks(3)
            .filter(|c| near(c[0].normal, c[1].normal) && near(c[1].normal, c[2].normal))
            .count();
        assert!(flat * 6 > faces, "{name}: {flat} of {faces} faces flat");
        for v in vertices {
            assert!(v
                .pos
                .iter()
                .chain(&v.normal)
                .chain(&v.uv)
                .all(|x| x.is_finite()));
            let curve = v.tangent[3] - ice_carving::CARRIER;
            assert!((-1.0..=1.0).contains(&curve), "{name}: curve {curve}");
        }
        // Mostly white: a crease or a vein of deep blue here and there.
        let deep = vertices
            .iter()
            .filter(|v| v.tangent[3] < ice_carving::CARRIER - 0.5)
            .count();
        assert!(
            deep * 10 < vertices.len(),
            "{name}: {deep} deep blue corners"
        );
        let blue = vertices
            .iter()
            .filter(|v| v.tangent[3] < ice_carving::CARRIER - 0.3)
            .count();
        let edges = vertices
            .iter()
            .filter(|v| v.tangent[3] > ice_carving::CARRIER + 0.3)
            .count();
        assert!(blue > 0 && edges > 0, "{name}: creases and edges");
        for index in 0..berg.planner().floating().len() {
            let (growler, _) = berg.growler_mesh(index);
            assert!(
                growler.len() / 3 <= ice_carving::GROWLER_TRIANGLES,
                "{name}"
            );
            assert!(!growler.is_empty());
        }
    }
}

#[test]
fn the_carving_never_reaches_further_toward_her_and_keeps_the_spur() {
    for (name, berg) in drawn_bergs() {
        let p = berg.planner();
        let reach = p.spur(0.0).z;
        let front = p
            .shape()
            .iter()
            .filter(|c| c.y >= 0.0 && c.z < reach - 1e-6)
            .fold(f64::NEG_INFINITY, |m, c| m.max(c.z));
        let (vertices, _) = berg.berg_mesh();
        for v in vertices {
            let z = v.pos[2] as f64;
            if v.pos[1] >= 0.0 && z < reach - 1e-3 {
                assert!(z <= front + 1e-3, "{name}: {z} past {front}");
            }
            assert!(z <= reach + 1e-3, "{name}: past the spur");
        }
        for y in [p.spur(-1e9).y, p.spur(1e9).y] {
            let blade = vertices.iter().any(|v| {
                v.pos[0].abs() < 1e-4
                    && (v.pos[1] as f64 - y).abs() < 1e-3
                    && (v.pos[2] as f64 - reach).abs() < 1e-3
            });
            assert!(blade, "{name}: the blade's end at {y} drawn where it is");
        }
    }
}

#[test]
fn the_same_match_carves_the_same_ice() {
    let (config, schedule) = sinking_common::sim("steamer", "1701");
    let make = || Iceberg::make(&schedule, &config.ship, config.match_seed, &model).unwrap();
    let a = make();
    let b = make();
    let bytes = |m: (&[drawing::DrawVertex], &[u32])| bytemuck::cast_slice::<_, u8>(m.0).to_vec();
    assert_eq!(bytes(a.berg_mesh()), bytes(b.berg_mesh()));
    for index in 0..a.planner().floating().len() {
        assert_eq!(bytes(a.growler_mesh(index)), bytes(b.growler_mesh(index)));
    }
}

#[test]
fn making_the_berg_leaves_its_carving_to_a_thread_of_its_own() {
    // The match's first step makes it, so it must not wait the carving's fifth of a second.
    let (config, schedule) = sinking_common::sim("titanic", "1701");
    kit();
    let started = std::time::Instant::now();
    let berg = Iceberg::make(&schedule, &config.ship, config.match_seed, &model).unwrap();
    let made = started.elapsed();
    assert!(!berg.berg_mesh().0.is_empty());
    let carved = started.elapsed();
    assert!(made * 4 < carved, "made in {made:?}, carved in {carved:?}");
}

/// (folded back past `FOLD_DEG`, slivers, looked at) of the faces over the sea, off the blade.
fn folds_and_slivers(
    vertices: &[drawing::DrawVertex],
    blade: Option<(f32, f32)>,
) -> (usize, usize, usize) {
    const FOLD_DEG: f32 = 100.0;
    const SLIVER: f32 = 0.05;
    let point = |v: &drawing::DrawVertex| glam::Vec3::from(v.pos);
    let key = |v: &drawing::DrawVertex| v.pos.map(f32::to_bits);
    let mut sides: BTreeMap<([u32; 3], [u32; 3]), Vec<usize>> = BTreeMap::new();
    let mut fronts = Vec::new();
    let mut looked = Vec::new();
    for (face, c) in vertices.chunks(3).enumerate() {
        let [a, b, d] = [point(&c[0]), point(&c[1]), point(&c[2])];
        fronts.push((b - a).cross(d - a).normalize_or_zero());
        let middle = (a + b + d) / 3.0;
        let near_blade = blade.is_some_and(|(reach, keep)| {
            (middle.x * middle.x + (reach - middle.z).powi(2)).sqrt() < keep
        });
        looked.push(middle.y > 0.0 && !near_blade);
        for (p, q) in [(0, 1), (1, 2), (2, 0)] {
            let (kp, kq) = (key(&c[p]), key(&c[q]));
            sides
                .entry((kp.min(kq), kp.max(kq)))
                .or_default()
                .push(face);
        }
    }
    let fold = FOLD_DEG.to_radians().cos();
    let folds = sides
        .values()
        .filter(|f| f.len() == 2 && looked[f[0]] && looked[f[1]])
        .filter(|f| fronts[f[0]].dot(fronts[f[1]]) < fold)
        .count();
    let slivers = vertices
        .chunks(3)
        .enumerate()
        .filter(|(face, _)| looked[*face])
        .filter(|(_, c)| {
            let [a, b, d] = [point(&c[0]), point(&c[1]), point(&c[2])];
            let longest = (b - a).length().max((d - b).length()).max((a - d).length());
            (b - a).cross(d - a).length() / (longest * longest) < SLIVER
        })
        .count();
    (folds, slivers, looked.iter().filter(|&&l| l).count())
}

#[test]
fn the_carving_leaves_no_stepped_rim_folds_or_slivers() {
    // The models alone: a berg 0.6 % folds and 0.5 % slivers, a growler up to 4 % slivers.
    for (name, berg) in drawn_bergs() {
        let reach = berg.planner().spur(0.0).z as f32;
        let keep = (ice_carving::KEEP * berg.planner().height) as f32;
        let (vertices, _) = berg.berg_mesh();
        let (folds, slivers, looked) = folds_and_slivers(vertices, Some((reach, keep)));
        assert!(
            folds * 200 < looked,
            "{name}: {folds} of {looked} faces folded"
        );
        assert!(
            slivers * 133 < looked,
            "{name}: {slivers} of {looked} faces slivers"
        );
        for index in 0..berg.planner().floating().len() {
            let (vertices, _) = berg.growler_mesh(index);
            let (folds, slivers, looked) = folds_and_slivers(vertices, None);
            assert!(
                folds * 100 < looked,
                "{name} growler {index}: {folds} folded"
            );
            assert!(
                slivers * 25 < looked,
                "{name} growler {index}: {slivers} slivers"
            );
        }
    }
}
