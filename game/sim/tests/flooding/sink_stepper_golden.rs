//! SinkStepper and what it steps with held to the Godot game's stepper on the same hull and hit:
//! the barge and the ships to the last bit, each state chained into a digest; the ships as loaded
//! within LoadedShare.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::{self, root, structure_as_godot_steps};
use crate::common::golden_text::{self, near, near_all, number, numbers, same, same_all, words};
use crate::common::sha256;
use sim::sim_math::SimMath;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::ship_wall::WallAxis;
use sim::sinking::{
    FloodState, FunnelStays, GirderStrength, HitDamage, SeaPhysics, ShipFitting, ShipOpening,
    ShipStructure, ShipWall, SinkFailures, SinkStepper,
};
use sim::{Vec2, Vec3};

/// The share a real ship's state may differ by as the sim loads her, of each number's size or
/// of its scale on her, while what has given way in her is what has in Godot's.
const LOADED_SHARE: f64 = 1e-4;

/// The share of the second Godot's ship is gone that the ship as the sim loads her may be gone
/// sooner or later by.
const GONE_SHARE: f64 = 1e-4;

/// The share of her length a lamp's gap may differ by where every other number is Godot's to
/// the last bit: a 32-bit float's rounding of the middle of a cell.
const LAMP_SHARE: f64 = 1e-7;

fn goldens() -> Vec<String> {
    golden_text::lines("sink_stepper")
}

#[test]
fn the_barge_level_floods_as_godots_to_the_last_bit() {
    Flood::new("barge_level", barge(), true).run();
}

#[test]
fn the_barge_floods_as_godots_to_the_last_bit() {
    Flood::new("barge", barge(), true).run();
}

#[test]
fn the_steamer_as_godot_steps_her_floods_as_godots_to_the_last_bit() {
    crate::common::on_reference(|| {
        Flood::new("steamer", structure_as_godot_steps("steamer"), true).run();
    });
}

#[test]
fn the_titanic_as_godot_steps_her_floods_as_godots_to_the_last_bit() {
    Flood::new("titanic", structure_as_godot_steps("titanic"), true).run();
}

#[test]
fn the_trawler_as_godot_steps_her_floods_as_godots_to_the_last_bit() {
    crate::common::on_reference(|| {
        Flood::new("trawler", structure_as_godot_steps("trawler"), true).run();
    });
}

#[test]
fn the_steamer_as_loaded_floods_as_godots_while_the_same_things_give_way() {
    crate::common::on_reference(|| {
        a_ship_as_loaded_floods_as_godots_while_the_same_things_give_way("steamer", 9);
    });
}

#[test]
fn the_titanic_as_loaded_floods_as_godots_while_the_same_things_give_way() {
    a_ship_as_loaded_floods_as_godots_while_the_same_things_give_way("titanic", 12);
}

#[test]
fn the_trawler_as_loaded_floods_as_godots_while_the_same_things_give_way() {
    crate::common::on_reference(|| {
        a_ship_as_loaded_floods_as_godots_while_the_same_things_give_way("trawler", 19);
    });
}

fn a_ship_as_loaded_floods_as_godots_while_the_same_things_give_way(ship: &str, held: i32) {
    let mut flood = Flood::new(ship, flooding::structure(ship), false);
    flood.run();
    assert!(
        flood.keyframes_held >= held,
        "the keyframes she is Godot's flood for: {}",
        flood.keyframes_held
    );
    assert!(
        flood.gone_off < GONE_SHARE,
        "gone when Godot's is: {}",
        flood.gone_off
    );
}

#[test]
fn the_steamers_panels_are_godots_to_a_floats_precision() {
    crate::common::on_reference(|| {
        her_panels_are_godots_to_a_floats_precision("steamer");
    });
}

#[test]
fn the_titanics_panels_are_godots_to_a_floats_precision() {
    her_panels_are_godots_to_a_floats_precision("titanic");
}

#[test]
fn the_trawlers_panels_are_godots_to_a_floats_precision() {
    crate::common::on_reference(|| {
        her_panels_are_godots_to_a_floats_precision("trawler");
    });
}

fn her_panels_are_godots_to_a_floats_precision(ship: &str) {
    let structure = flooding::structure(ship);
    let panels = SinkFailures::panels(&structure);
    let damage = Flood::damage_of(ship);
    let mut read = 0;
    for line in goldens() {
        let words = words(&line);
        if words[0] != "panel" || words[1] != ship {
            continue;
        }

        let panel = &panels[read];
        assert_eq!(panel.name, words[2], "{line}");
        assert_eq!(panel.joins.join(","), words[3], "{line}");
        let given = numbers(&words, 4, 10);

        // Godot keeps a panel's centre and size as 32-bit floats; the sim as it works them out.
        let placed = [
            panel.centre.x,
            panel.centre.y,
            panel.centre.z,
            panel.size.x,
            panel.size.y,
            panel.size.z,
        ];
        for at in 0..6 {
            assert_eq!(f64::from(placed[at] as f32), given[at], "{line} [{at}]");
        }

        same(panel.leak_head, given[6], &format!("{line}: leak head"));
        same(
            panel.collapse_head,
            given[7],
            &format!("{line}: collapse head"),
        );
        same(panel.leak_area, given[8], &format!("{line}: leak area"));
        same(
            SinkFailures::kept_share(&structure, &damage, panel),
            given[9],
            &format!("{line}: kept share"),
        );
        read += 1;
    }

    assert_eq!(read, panels.len(), "every panel was read");
    assert!(read > 0, "she has panels");
}

pub fn barge() -> ShipStructure {
    let mut barge = BoxBarge::new(48.0, 12.0, 8.0, 3.0, 3.0);
    barge.section_length = 2.0;
    let low = Vec3::new;
    barge
        .cell("fore_peak", low(16.0, -3.0, -6.0), low(24.0, 2.0, 6.0), 1.0)
        .leak_area = 0.0005;
    barge.cell("hold", low(4.0, -3.0, -6.0), low(16.0, 1.0, 6.0), 0.75);
    barge
        .cell(
            "engine_room",
            low(-8.0, -3.0, -6.0),
            low(4.0, 1.0, 6.0),
            1.0,
        )
        .rooms = vec!["engine room".to_string()];
    barge
        .cell(
            "aft_tank",
            low(-16.0, -3.0, -6.0),
            low(-8.0, -1.0, 6.0),
            1.0,
        )
        .leak_area = 0.001;
    barge.cell(
        "aft_store",
        low(-16.0, -1.0, -6.0),
        low(-8.0, 1.0, 6.0),
        1.0,
    );
    let tween = barge.cell("tween", low(-8.0, 1.0, -6.0), low(16.0, 3.0, 6.0), 1.0);
    tween.rooms = vec!["tween deck".to_string()];
    tween.sideways = 0.5;
    let well = barge.cell("well", low(16.0, 2.0, -6.0), low(24.0, 3.0, 6.0), 1.0);
    well.kind = CellKind::OpenWell;
    well.shipping_edges = vec![
        Vec3::new(16.0, 3.0, -6.0),
        Vec3::new(24.0, 3.0, -6.0),
        Vec3::new(16.0, 3.0, 6.0),
        Vec3::new(24.0, 2.75, 6.0),
    ];
    let mut openings = vec![
        opening(
            "wtd_a",
            OpeningKind::WatertightDoor,
            "hold",
            "engine_room",
            Vec3::new(4.0, -2.0, -2.0),
            Vec3::new(0.0, 2.0, 1.0),
        ),
        opening(
            "wtd_b",
            OpeningKind::WatertightDoor,
            "hold",
            "engine_room",
            Vec3::new(4.0, -2.0, 2.0),
            Vec3::new(0.0, 2.0, 1.0),
        ),
        opening(
            "manhole",
            OpeningKind::Hatch,
            "aft_store",
            "aft_tank",
            Vec3::new(-12.0, -1.0, 0.0),
            Vec3::new(0.5, 0.0, 0.5),
        ),
        opening(
            "engine_stair",
            OpeningKind::Stairwell,
            "engine_room",
            "tween",
            Vec3::new(-2.0, 1.0, 3.0),
            Vec3::new(1.0, 0.0, 2.0),
        ),
        opening(
            "tween_hatch",
            OpeningKind::Hatch,
            "tween",
            ShipOpening::SKY,
            Vec3::new(0.0, 3.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
        ),
        opening(
            "hold_hatch",
            OpeningKind::Hatch,
            "tween",
            "hold",
            Vec3::new(10.0, 1.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
        ),
        opening(
            "store_door",
            OpeningKind::Door,
            "aft_store",
            "engine_room",
            Vec3::new(-8.0, 0.0, 1.0),
            Vec3::new(0.0, 2.0, 1.0),
        ),
        opening(
            "peak_hatch",
            OpeningKind::Hatch,
            "fore_peak",
            "well",
            Vec3::new(20.0, 2.0, 0.0),
            Vec3::new(0.5, 0.0, 0.5),
        ),
        opening(
            "freeing_port",
            OpeningKind::FreeingPort,
            "well",
            ShipOpening::SEA,
            Vec3::new(20.0, 2.125, 6.0),
            Vec3::new(2.0, 0.25, 0.0),
        ),
        opening(
            "store_port",
            OpeningKind::Porthole,
            "aft_store",
            ShipOpening::SEA,
            Vec3::new(-12.0, 0.25, 6.0),
            Vec3::new(0.5, 0.5, 0.0),
        ),
    ];
    for door in openings.iter_mut().take(2) {
        door.shuts_at_hit = true;
        door.shut_time = 30.0;
        door.leak_head = 2.0;
        door.collapse_head = 5.0;
        door.leak_area = 0.01;
    }

    let hold_hatch = &mut openings[5];
    hold_hatch.starts = OpeningStart::Shut;
    hold_hatch.leak_head = 0.5;
    hold_hatch.collapse_head = 1.5;
    hold_hatch.leak_area = 0.02;
    openings[2].starts = OpeningStart::Shut;
    let store_door = &mut openings[6];
    store_door.starts = OpeningStart::Shut;
    store_door.leak_head = 0.5;
    store_door.collapse_head = 2.5;
    store_door.leak_area = 0.005;
    store_door.opens_toward = "aft_store".to_string();
    let store_port = &mut openings[9];
    store_port.starts = OpeningStart::Shut;
    store_port.collapse_head = 1.0;
    barge.openings = openings;
    let generator = ShipFitting {
        kind: FittingKind::Generator,
        name: "generator".to_string(),
        cell: "engine_room".to_string(),
        base: Vec3::new(-2.0, -3.0, 2.0),
        drowns_at: 0.5,
        list_limit_deg: 25.0,
        trim_limit_deg: 12.0,
        recovers_deg: 3.0,
        emergency_minutes: 2.0,
        emergency_cells: vec!["engine_room".to_string()],
        ..ShipFitting::default()
    };
    let pump = ShipFitting {
        kind: FittingKind::Pump,
        name: "pump".to_string(),
        cell: "engine_room".to_string(),
        rate: 0.05,
        ..ShipFitting::default()
    };
    let funnel = ShipFitting {
        kind: FittingKind::Funnel,
        name: "funnel".to_string(),
        base: Vec3::new(-2.0, 3.0, 0.0),
        list_limit_deg: 20.0,
        trim_limit_deg: 4.0,
        ..ShipFitting::default()
    };
    barge.lifeboat(1, 15.0);
    barge.fittings.push(generator);
    barge.fittings.push(pump);
    barge.fittings.push(funnel);
    let mut structure = barge.structure();
    structure.walls = vec![
        wall("collision", 16.0, &["fore_peak", "hold"], 1.0, 3.0),
        wall("bulkhead_mid", 4.0, &["hold", "engine_room"], 2.0, 5.0),
        wall(
            "bulkhead_aft",
            -8.0,
            &["engine_room", "aft_tank", "aft_store"],
            1.5,
            4.0,
        ),
    ];
    structure.strength = Some(Arc::new(GirderStrength {
        hog: 50e6,
        sag: 40e6,
        ..GirderStrength::default()
    }));
    structure
}

fn opening(
    name: &str,
    kind: OpeningKind,
    first: &str,
    second: &str,
    centre: Vec3,
    size: Vec3,
) -> ShipOpening {
    ShipOpening {
        name: name.to_string(),
        kind,
        joins: vec![first.to_string(), second.to_string()],
        centre,
        size,
        ..ShipOpening::default()
    }
}

fn wall(name: &str, at: f64, cells: &[&str], leak_head: f64, collapse_head: f64) -> ShipWall {
    ShipWall {
        name: name.to_string(),
        axis: WallAxis::Across,
        at,
        span: Vec2::new(-6.0, 6.0),
        bottom: -3.0,
        top: 1.0,
        leak_head,
        collapse_head,
        leak_area: 0.02,
        cells: cells.iter().map(|cell| cell.to_string()).collect(),
    }
}

pub struct Flood {
    pub keyframes_held: i32,
    pub keyframes: i32,
    pub gone_off: f64,
    run: String,
    structure: Arc<ShipStructure>,
    exact: bool,
    sea: Arc<SeaPhysics>,
    damage: Arc<HitDamage>,
    cells: usize,
    steps: i32,
    marks: i32,
    worst: f64,
    gone_at: f64,
}

impl Flood {
    pub fn new(run: &str, structure: ShipStructure, exact: bool) -> Self {
        let mut sea = SeaPhysics::load_default(&root()).expect("the sea");
        sea.attitude = run != "barge_level";
        Flood {
            keyframes_held: 0,
            keyframes: 0,
            gone_off: 0.0,
            run: run.to_string(),
            structure: Arc::new(structure),
            exact,
            sea: Arc::new(sea),
            damage: Arc::new(Self::damage_of(run)),
            cells: 0,
            steps: 0,
            marks: 0,
            worst: 0.0,
            gone_at: -1.0,
        }
    }

    /// The hit the script built for a run and printed: its gash and damage lines.
    pub fn damage_of(run: &str) -> HitDamage {
        let mut damage = HitDamage::default();
        for line in goldens() {
            let words = words(&line);
            if words[1] != run {
                continue;
            }

            if words[0] == "gash" {
                let given = numbers(&words, 3, 7);
                damage.openings.push(ShipOpening {
                    name: format!("gash_{}", words[2]),
                    kind: OpeningKind::Gash,
                    joins: vec![words[2].to_string(), ShipOpening::SEA.to_string()],
                    centre: Vec3::new(given[0], given[1], given[2]),
                    size: Vec3::new(given[3], given[4], given[5]),
                    area: given[6],
                    ..ShipOpening::default()
                });
            } else if words[0] == "damage" {
                damage.weakened_to = number(words[2]);
                damage.wave_height = number(words[3]);
                damage.sea_depth = number(words[4]);
                damage.weakened = names(words[5]);
                damage.jammed = names(words[6]);
                damage.left_open = names(words[7]);
            }
        }

        damage
    }

    /// Steps the run and holds it to every line of its own.
    pub fn run(&mut self) {
        let mut stepper = SinkStepper::new(
            self.structure.clone(),
            self.damage.clone(),
            self.sea.clone(),
        );
        let mut state = stepper.start();
        let mut digest: Vec<u8> = Vec::new();
        let mut compiled = false;
        let mut ended = false;
        let mut together = true;
        for line in goldens() {
            let words = words(&line);
            if words[1] != self.run {
                continue;
            }

            match words[0] {
                "compiled" => {
                    self.compiled(&stepper, &words, &line);
                    compiled = true;
                }
                "mark" | "state" => {
                    let until: i32 = words[2].parse().expect("a step");
                    while state.steps < until {
                        state = stepper.advance(&state);
                        digest = chained(&digest, &state);
                        self.gone(&state);
                    }

                    self.steps = state.steps;
                    if words[0] == "mark" {
                        if self.exact {
                            assert_eq!(hex(&digest), words[3], "{line}: every state up to here");
                            self.marks += 1;
                        }

                        continue;
                    }

                    self.keyframes += 1;
                    if self.exact {
                        self.state(&state, &stepper, &words, 0.0);
                        self.keyframes_held += 1;
                    } else if together {
                        together = self.same_given_way(&state, &words);
                        if together {
                            self.state(&state, &stepper, &words, LOADED_SHARE);
                            self.keyframes_held += 1;
                        }
                    }
                }
                "asked" => {
                    if self.exact || together {
                        let share = if self.exact { 0.0 } else { LOADED_SHARE };
                        self.asked(&state, &mut stepper, &line, share);
                    }
                }
                "summary" => {
                    assert_eq!(
                        state.steps,
                        words[3].parse::<i32>().expect("steps"),
                        "{line}: steps"
                    );
                    if self.exact {
                        summary(&state, &words, &line);
                    } else {
                        state = self.ended(state, &mut stepper, &words);
                    }

                    ended = true;
                }
                _ => {}
            }
        }

        assert!(compiled && ended, "{}: its lines were read", self.run);
        println!(
            "{} {}: {} steps, {} digests, {} of {} keyframes held; worst share off {}",
            self.run,
            if self.exact {
                "to the last bit"
            } else {
                "as loaded"
            },
            self.steps,
            self.marks,
            self.keyframes_held,
            self.keyframes,
            self.worst
        );
    }

    /// Notes the second a state is first gone: wholly under by the sea's gone depth.
    fn gone(&mut self, state: &FloodState) {
        if self.gone_at < 0.0 && state.above < -self.sea.gone_depth {
            self.gone_at = state.seconds;
        }
    }

    /// As loaded, where Godot's run ended gone: stepped on until she is gone here too, and how
    /// far apart the two seconds are, as a share of Godot's.
    fn ended(
        &mut self,
        mut state: FloodState,
        stepper: &mut SinkStepper,
        words: &[&str],
    ) -> FloodState {
        let seconds = number(words[18]);
        if number(words[19]) >= -self.sea.gone_depth {
            return state;
        }

        let most = state.steps * 2;
        while self.gone_at < 0.0 && state.steps < most {
            state = stepper.advance(&state);
            self.gone(&state);
        }

        assert!(self.gone_at > 0.0, "{}: gone as Godot's is", self.run);
        self.gone_off = (self.gone_at - seconds).abs() / seconds;
        state
    }

    fn compiled(&mut self, stepper: &SinkStepper, words: &[&str], line: &str) {
        self.cells = words[2].parse().expect("cells");
        assert_eq!(self.structure.cells.len(), self.cells, "{line}: cells");
        let names = stepper.opening_names();
        assert_eq!(
            names.len(),
            words[3].parse::<usize>().expect("openings"),
            "{line}: openings"
        );
        let mut compiled = Vec::new();
        for (index, name) in names.iter().enumerate() {
            let sides = stepper.opening_sides(index as i32);
            compiled.push(format!(
                "{}:{}:{}:{}",
                name,
                stepper.opening_kind(index as i32) as i32,
                sides.x,
                sides.y
            ));
        }

        let digest = hex(&sha256(compiled.join(",").as_bytes()));
        assert_eq!(
            digest, words[4],
            "{line}: every opening's name, kind and sides"
        );
        same(
            stepper.last_door(),
            number(words[5]),
            &format!("{line}: last door"),
        );
    }

    fn same_given_way(&self, state: &FloodState, words: &[&str]) -> bool {
        let at = 22 + (self.cells * 3);
        digits(&state.fallen) == words[at]
            && state.power == words[at + 1].parse::<i32>().expect("power")
            && opened(state) == words[at + 5]
    }

    fn state(&mut self, state: &FloodState, stepper: &SinkStepper, words: &[&str], share: f64) {
        let what = format!("{} at step {}", self.run, words[2]);
        let scalars = numbers(words, 3, 10);
        let scale = self.structure.length();
        let volume = self.structure.total_mass() / self.sea.sea_density;
        self.hold(
            state.seconds,
            scalars[0],
            share,
            1.0,
            &format!("{what}: seconds"),
        );
        self.hold(state.sea, scalars[1], share, scale, &format!("{what}: sea"));
        self.hold(
            state.heave_rate,
            scalars[2],
            share,
            1.0,
            &format!("{what}: heave rate"),
        );
        self.hold(
            state.pitch_rate,
            scalars[3],
            share,
            1.0,
            &format!("{what}: pitch rate"),
        );
        self.hold(
            state.roll_rate,
            scalars[4],
            share,
            1.0,
            &format!("{what}: roll rate"),
        );
        self.hold(
            state.roll_stiffness,
            scalars[5],
            share,
            volume * scale,
            &format!("{what}: roll stiffness"),
        );
        let step_share = if share == 0.0 { 0.0 } else { 1.0 };
        self.hold(
            state.next_step,
            scalars[6],
            step_share,
            self.sea.step_max,
            &format!("{what}: next step"),
        );
        self.hold(
            state.above,
            scalars[7],
            share,
            scale,
            &format!("{what}: above"),
        );
        self.hold(
            state.sea_given,
            scalars[8],
            share,
            volume,
            &format!("{what}: sea given"),
        );
        self.hold(
            state.battery,
            scalars[9],
            share,
            60.0,
            &format!("{what}: battery"),
        );
        self.hold_all(
            &state.rotation,
            &numbers(words, 13, 9),
            share,
            1.0,
            &format!("{what}: rotation"),
        );
        let cells = self.cells;
        let mut at = 22;
        self.hold_all(
            &state.water,
            &numbers(words, at, cells),
            share,
            volume,
            &format!("{what}: water"),
        );
        self.hold_all(
            &state.heads,
            &numbers(words, at + cells, cells),
            share,
            scale,
            &format!("{what}: heads"),
        );
        if share == 0.0 {
            // A pocket's air hangs on which cells share it: held with the digest, to the bit.
            self.hold_all(
                &state.air,
                &numbers(words, at + (cells * 2), cells),
                share,
                volume,
                &format!("{what}: air"),
            );
        }

        at += cells * 3;
        assert_eq!(digits(&state.fallen), words[at], "{what}: fallen");
        assert_eq!(
            state.power,
            words[at + 1].parse::<i32>().expect("power"),
            "{what}: power"
        );
        if share == 0.0 {
            assert_eq!(
                if state.drowned { "1" } else { "0" },
                words[at + 2],
                "{what}: drowned"
            );
            assert_eq!(digits(&state.shorted), words[at + 3], "{what}: shorted");
            assert_eq!(digits(&state.lit), words[at + 4], "{what}: lit");
        }

        assert_eq!(opened(state), words[at + 5], "{what}: opened");
        self.hold(
            state.total(),
            number(words[at + 6]),
            share,
            volume,
            &format!("{what}: total"),
        );
        if share == 0.0 {
            same(
                stepper.highest_top(0),
                number(words[at + 7]),
                &format!("{what}: highest top"),
            );
            same(
                stepper.sill_of(0),
                number(words[at + 8]),
                &format!("{what}: sill"),
            );
        }
    }

    fn asked(&self, state: &FloodState, stepper: &mut SinkStepper, line: &str, share: f64) {
        let parts: Vec<&str> = line.split(" | ").collect();
        let words = words(parts[0]);
        let what = format!("{} asked at step {}", self.run, words[2]);
        let failures = stepper.failures().expect("her failures");
        let mut measured = state.clone();
        failures.borrow_mut().measure(&mut measured);
        let funnels = failures.borrow().funnels();
        let strained: Vec<u8> = (0..funnels.borrow().fittings().len())
            .map(|funnel| u8::from(funnels.borrow().strained(state, funnel as i32)))
            .collect();
        let toward = FunnelStays::toward(state);
        let power = failures.borrow().power();
        let power_gaps = power.borrow().gaps(state);
        let gaps = failures.borrow_mut().gaps(state, stepper);
        let lamp_gaps = power.borrow().lamp_gaps(state);
        let pressures = stepper.pressures(state);
        if share != 0.0 {
            // As loaded only the calls are made, in the script's order: they move her air's step.
            return;
        }

        let given = numbers(&words, 3, 4);
        same(measured.bending, given[0], &format!("{what}: bending"));
        same(measured.bending_x, given[1], &format!("{what}: bending at"));

        // Godot's Vector2 keeps the way a funnel falls as 32-bit floats.
        assert_eq!(f64::from(toward.x as f32), given[2], "{what}: toward x");
        assert_eq!(f64::from(toward.y as f32), given[3], "{what}: toward z");
        assert_eq!(
            if stepper.grounded(state) { "1" } else { "0" },
            words[7],
            "{what}: grounded"
        );
        assert_eq!(digits(&strained), words[8], "{what}: strained");
        same_all(
            &power_gaps,
            &numbers(&words, 9, 5),
            &format!("{what}: power gaps"),
        );
        same_all(&gaps, &listed(parts[1]), &format!("{what}: gaps"));

        // A cell's lamps hang at its middle, which Godot works out in 32-bit floats (a vector's
        // sum) and the sim in doubles: a float's last digit apart along her.
        near_all(
            &lamp_gaps,
            &listed(parts[2]),
            LAMP_SHARE,
            self.structure.length(),
            &format!("{what}: lamp gaps"),
        );
        same_all(&pressures, &listed(parts[3]), &format!("{what}: pressures"));
    }

    fn hold(&mut self, actual: f64, expected: f64, share: f64, scale: f64, what: &str) {
        if share == 0.0 {
            same(actual, expected, what);
            return;
        }

        near(actual, expected, share, scale, what);
        if !expected.is_infinite() && !expected.is_nan() {
            let off = (actual - expected).abs() / SimMath::max(expected.abs(), scale);
            if off > self.worst {
                self.worst = off;
            }
        }
    }

    fn hold_all(&mut self, actual: &[f64], expected: &[f64], share: f64, scale: f64, what: &str) {
        assert_eq!(actual.len(), expected.len(), "{what}");
        for (index, (&a, &e)) in actual.iter().zip(expected).enumerate() {
            self.hold(a, e, share, scale, &format!("{what} [{index}]"));
        }
    }
}

fn summary(state: &FloodState, words: &[&str], line: &str) {
    let mut gave_way = 0;
    let mut leaking = 0;
    for &opened in &state.opened {
        gave_way += i32::from(opened >= SinkFailures::GAVE_WAY);
        leaking += i32::from(opened > 0.0 && opened < SinkFailures::GAVE_WAY);
    }

    assert_eq!(
        gave_way,
        words[5].parse::<i32>().expect("given way"),
        "{line}: given way"
    );
    assert_eq!(
        leaking,
        words[7].parse::<i32>().expect("leaking"),
        "{line}: leaking"
    );
    same(
        state.seconds,
        number(words[18]),
        &format!("{line}: seconds"),
    );
    same(state.above, number(words[19]), &format!("{line}: above"));
}

fn names(word: &str) -> Vec<String> {
    if word == "-" {
        Vec::new()
    } else {
        word.split(',').map(str::to_string).collect()
    }
}

fn listed(part: &str) -> Vec<f64> {
    if part == "-" {
        return Vec::new();
    }

    let words = words(part);
    numbers(&words, 0, words.len())
}

/// The running digest with a state taken in, as the script chains it.
fn chained(digest: &[u8], state: &FloodState) -> Vec<u8> {
    let mut bytes = digest.to_vec();
    for number in numbers_of(state) {
        bytes.extend_from_slice(&number.to_bits().to_le_bytes());
    }

    sha256(&bytes).to_vec()
}

fn numbers_of(state: &FloodState) -> Vec<f64> {
    let mut numbers = vec![state.seconds, f64::from(state.steps)];
    numbers.extend_from_slice(&state.water);
    numbers.extend_from_slice(&state.heads);
    numbers.extend_from_slice(&state.air);
    numbers.push(state.sea);
    numbers.extend_from_slice(&state.rotation);
    numbers.push(state.heave_rate);
    numbers.push(state.pitch_rate);
    numbers.push(state.roll_rate);
    numbers.push(state.roll_stiffness);
    numbers.push(state.next_step);
    numbers.push(state.above);
    numbers.push(state.sea_given);
    numbers.extend_from_slice(&state.moved);
    numbers.extend_from_slice(&state.opened);
    numbers.extend(state.fallen.iter().map(|&fallen| f64::from(fallen)));
    numbers.push(f64::from(state.power));
    numbers.push(if state.drowned { 1.0 } else { 0.0 });
    numbers.push(state.battery);
    numbers.extend(state.shorted.iter().map(|&shorted| f64::from(shorted)));
    numbers.extend(state.lit.iter().map(|&lit| f64::from(lit)));
    numbers.push(state.bending);
    numbers.push(state.bending_x);
    numbers
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digits(values: &[u8]) -> String {
    if values.is_empty() {
        return "-".to_string();
    }

    values.iter().map(|value| value.to_string()).collect()
}

fn opened(state: &FloodState) -> String {
    let opened: Vec<String> = state
        .opened
        .iter()
        .enumerate()
        .filter(|(_, &opened)| opened != 0.0)
        .map(|(index, &opened)| format!("{}={:016x}", index, opened.to_bits()))
        .collect();
    if opened.is_empty() {
        "-".to_string()
    } else {
        opened.join(",")
    }
}
