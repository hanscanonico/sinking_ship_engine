//! SinkingPhysicsGoldenTests: ShipMotion, Seabed, Attitude, LevelHull, HullGirder and OpeningFlow
//! held to what the Godot game answers (`tests/golden/sinking_physics.txt`, printed by
//! tools/godot_goldens/sinking_physics.gd), every answer to the last bit. The box barge is given
//! the very bits Godot worked from; the steamer, the Titanic and the trawler are asked as the
//! sim loads them, which is as Godot holds them.
//!
//! Not here yet: the `into` and `shipped` lines ask ShippedWater, which is not ported; they are
//! counted, so the lines read still match the C#'s, and left unasked.

use crate::box_barge::BoxBarge;
use crate::common::flooding::{sea, structure};
use crate::common::golden_text::{lines, number, numbers, same, same_all, words};
use sim::shared::Shared;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::{
    Attitude, FloodState, GirderStrength, HullGirder, LevelHull, OpeningFlow, SeaPhysics,
    ShipMotion, ShipStructure, ShippedWater, TiltedBox,
};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const GOLDEN: &str = "sinking_physics";

const HOUSE: [Vec2; 8] = [
    Vec2::new(-5.0, -3.0),
    Vec2::new(5.0, -3.0),
    Vec2::new(5.0, 3.0),
    Vec2::new(2.0, 3.0),
    Vec2::new(2.0, 5.5),
    Vec2::new(-2.0, 5.5),
    Vec2::new(-2.0, 3.0),
    Vec2::new(-5.0, 3.0),
];

#[test]
fn attitude_answers_as_godots_to_the_last_bit() {
    let mut turns = 0;
    for line in lines(GOLDEN) {
        let words = words(&line);
        if words[0] == "turn" {
            let given = numbers(&words, 2, 17);
            let pitched = Attitude::pitched(&Attitude::level(), given[0]);
            let rolled = Attitude::rolled(&pitched, given[1]);
            let rotation = Attitude::squared(&rolled);
            same_all(&rotation, &given[2..11], &format!("{line}: rotation"));
            same_all(
                &Attitude::up(&rotation),
                &given[11..14],
                &format!("{line}: up"),
            );
            same(
                Attitude::squareness(&rolled),
                given[14],
                &format!("{line}: squareness"),
            );
            same(
                Attitude::ahead(&rotation, 1.5, -2.0, 0.25),
                given[15],
                &format!("{line}: ahead"),
            );
            same(
                Attitude::abeam(&rotation, 1.5, -2.0, 0.25),
                given[16],
                &format!("{line}: abeam"),
            );
            assert!(Attitude::squareness(&rotation) < 1e-14, "{line}: square");
            turns += 1;
        } else if words[0] == "sine" {
            same(
                Attitude::sine_of_degrees(number(words[1])),
                number(words[2]),
                &line,
            );
            turns += 1;
        }
    }

    assert_eq!(turns, 15, "the lines were read");
}

#[test]
fn opening_flow_answers_as_godots_to_the_last_bit() {
    let law = OpeningFlow::new(&sea());
    let mut flows = 0;
    for line in lines(GOLDEN) {
        let words = words(&line);
        if words[0] != "flow" {
            continue;
        }

        let given = numbers(&words, 2, words.len() - 2);
        let expected = given[given.len() - 1];
        let worked = match words[1] {
            "root" => OpeningFlow::root(given[0]),
            "orifice" => law.orifice(given[0], given[1], given[2], given[3]),
            "weir" => law.weir(given[0], given[1], given[2], given[3]),
            "wall" => law.wall_flow(given[0], given[1], given[2], given[3], given[4]),
            _ => panic!("an unknown line: {line}"),
        };
        same(worked, expected, &line);
        flows += 1;
    }

    assert_eq!(flows, 38, "the lines were read");
}

#[test]
fn the_barge_answers_as_godots_to_the_last_bit() {
    let mut asked = Asked::new("barge", barge());
    assert_eq!(asked.run(), 118, "the lines were read");
}

#[test]
fn the_steamer_as_loaded_answers_to_the_last_bit() {
    let mut asked = Asked::new("steamer", structure("steamer"));
    assert_eq!(asked.run(), 43, "the lines were read");
}

#[test]
fn the_titanic_as_loaded_answers_to_the_last_bit() {
    let mut asked = Asked::new("titanic", structure("titanic"));
    assert_eq!(asked.run(), 43, "the lines were read");
}

#[test]
fn the_trawler_as_loaded_answers_to_the_last_bit() {
    let mut asked = Asked::new("trawler", structure("trawler"));
    assert_eq!(asked.run(), 85, "the lines were read");
}

/// The golden script's box barge: 40 m by 10 m by 6 m at 3 m of draught, cut in 2 m sections,
/// the four amidships with a deckhouse; three cells below and an open well on her deck; every
/// corner a number a 32-bit float holds exactly.
fn barge() -> ShipStructure {
    let mut barge = BoxBarge::new(40.0, 10.0, 6.0, 3.0, 3.75);
    barge.section_length = 2.0;
    barge.centre_x = 0.5;
    barge.cell(
        "aft",
        Vec3::new(-20.0, -3.0, -5.0),
        Vec3::new(-8.0, 0.0, 5.0),
        1.0,
    );
    let mid = barge.cell(
        "mid",
        Vec3::new(-8.0, -3.0, -5.0),
        Vec3::new(8.0, -0.5, 5.0),
        0.75,
    );
    mid.sideways = 0.25;
    let fore = barge.cell(
        "fore",
        Vec3::new(8.0, -3.0, -5.0),
        Vec3::new(20.0, 1.5, 5.0),
        0.5,
    );
    fore.shape = 0.5;
    let well = barge.cell(
        "well",
        Vec3::new(-8.0, 2.0, -5.0),
        Vec3::new(4.0, 3.0, 5.0),
        1.0,
    );
    well.kind = CellKind::OpenWell;
    well.shipping_edges = vec![
        Vec3::new(-8.0, 2.75, -5.0),
        Vec3::new(4.0, 2.75, -5.0),
        Vec3::new(-8.0, 2.75, 5.0),
        Vec3::new(4.0, 2.5, 5.0),
    ];
    let mut structure = barge.structure();
    for section in &mut structure.sections[8..12] {
        section.outline = HOUSE.to_vec();
    }

    structure.strength = Some(Arc::new(GirderStrength {
        hog: 50e6,
        sag: 40e6,
        ..Default::default()
    }));
    structure
}

/// One hull asked everything the script asked of it, line by line.
struct Asked {
    ship: String,
    structure: ShipStructure,
    sea: SeaPhysics,
    rotations: Vec<Vec<f64>>,
    hull: Option<LevelHull>,
    motion: Option<Shared<ShipMotion>>,
    aground: Option<ShipMotion>,
    girder: Option<HullGirder>,
    shipped: Option<ShippedWater>,
}

impl Asked {
    fn new(ship: &str, structure: ShipStructure) -> Self {
        Asked {
            ship: ship.to_string(),
            structure,
            sea: sea(),
            rotations: Vec::new(),
            hull: None,
            motion: None,
            aground: None,
            girder: None,
            shipped: None,
        }
    }

    /// Holds her to every line of hers; how many there were.
    fn run(&mut self) -> i32 {
        let mut read = 0;
        for line in lines(GOLDEN) {
            let words = words(&line);
            if words[0] == "turn" {
                self.rotations.push(numbers(&words, 4, 9));
                continue;
            }

            if words[0] == "sine" || words[0] == "flow" || words[1] != self.ship {
                continue;
            }

            read += 1;
            match words[0] {
                "ship" => self.ship_line(&line, &numbers(&words, 2, 6)),
                "level" => self.level(&line, &numbers(&words, 2, 4)),
                "settled" => self.settled(&line, &numbers(&words, 2, 5)),
                "centre" => same_all(
                    self.motion().borrow().centre(),
                    &numbers(&words, 2, 3),
                    &line,
                ),
                "lift" => {
                    let rotation = self.rotation(words[2]);
                    self.lift(&line, &rotation, &numbers(&words, 3, 16));
                }
                "rest" => {
                    let rotation = self.rotation(words[2]);
                    self.rest(&line, &rotation, &numbers(&words, 3, 4));
                }
                "girder" => {
                    let rotation = self.rotation(words[2]);
                    self.girder(&line, &rotation, &numbers(&words, 3, 11));
                }
                "move" => {
                    let rotation = self.rotation(words[2]);
                    self.move_line(
                        &line,
                        &rotation,
                        words[3] == "1",
                        &numbers(&words, 4, 22),
                        words[26] == "1",
                        number(words[27]),
                    );
                }
                "into" => {
                    let rotation = self.rotation(words[3]);
                    self.shipping_line(
                        &line,
                        words[2].parse().expect("a cell"),
                        &rotation,
                        &numbers(&words, 4, 3),
                        words[7] == "1",
                        &numbers(&words, 8, 2),
                    );
                }
                "shipped" => {
                    let rotation = self.rotation(words[3]);
                    self.shipped_line(
                        &line,
                        words[2].parse().expect("a cell"),
                        &rotation,
                        words[4] == "1",
                        &numbers(&words, 5, 6),
                    );
                }
                _ => panic!("an unknown line: {line}"),
            }
        }

        read
    }

    fn rotation(&self, word: &str) -> Vec<f64> {
        self.rotations[word.parse::<usize>().expect(word)].clone()
    }

    fn motion(&self) -> &Shared<ShipMotion> {
        self.motion.as_ref().expect("her ship line first")
    }

    fn hull(&self) -> &LevelHull {
        self.hull.as_ref().expect("her ship line first")
    }

    fn ship_line(&mut self, line: &str, given: &[f64]) {
        let hull = LevelHull::new(&self.structure.sections);
        let own = self.structure.total_mass() / self.sea.sea_density;
        let rest = hull.height_of(own);
        let depth = self.structure.waterline_y - self.structure.keel_y + 1.0;

        // C# keeps her scales (a length, a volume, an area) for the reader only: every answer
        // here is held to the bit. Her masses, her waterline and her keel are 64-bit floats in Godot too.
        same(own, given[0], &format!("{line}: own"));
        same(depth, given[2], &format!("{line}: depth"));
        same(rest, given[1], &format!("{line}: rest"));
        same(hull.bottom(), given[3], &format!("{line}: bottom"));
        same(hull.top(), given[4], &format!("{line}: top"));
        same(hull.whole(), given[5], &format!("{line}: whole"));
        let motion = Shared::new(ShipMotion::new(
            &self.structure,
            &self.sea,
            rest,
            f64::INFINITY,
        ));
        self.aground = Some(ShipMotion::new(&self.structure, &self.sea, rest, depth));
        self.girder = Some(HullGirder::new(&self.structure, &self.sea, motion.clone()));
        self.motion = Some(motion);
        self.hull = Some(hull);
        self.shipped = Some(ShippedWater::new(&self.structure, 1.0, &self.sea));
    }

    fn level(&self, line: &str, given: &[f64]) {
        let hull = self.hull();
        same(hull.volume(given[0]), given[1], &format!("{line}: volume"));
        same(
            hull.waterplane(given[0]),
            given[2],
            &format!("{line}: waterplane"),
        );

        // The height of her own volume there, as the script asked it.
        same(
            hull.height_of(hull.volume(given[0])),
            given[3],
            &format!("{line}: height"),
        );
    }

    fn settled(&self, line: &str, given: &[f64]) {
        same(
            self.hull()
                .settled(given[0], given[1], given[2], given[3], &self.sea),
            given[4],
            line,
        );
    }

    fn lift(&self, line: &str, rotation: &[f64], given: &[f64]) {
        let sea = given[0];
        let mut shares = vec![0.0; self.structure.sections.len()];
        let mut motion = self.motion().borrow_mut();
        let lift = motion.lift_under(rotation, sea, Some(&mut shares));
        assert_eq!(lift.len(), ShipMotion::LIFT_COUNT as usize, "{line}");
        for place in 0..ShipMotion::LIFT_COUNT as usize {
            same(
                lift[place],
                given[1 + place],
                &format!("{line}: lift {place}"),
            );
        }

        let mut sum = 0.0;
        for share in &shares {
            sum += share;
        }

        same(
            motion.highest(rotation, sea),
            given[12],
            &format!("{line}: highest"),
        );
        same(sum, given[13], &format!("{line}: shares"));
        same(
            shares[self.structure.sections.len() / 2],
            given[14],
            &format!("{line}: a share"),
        );
        same(
            motion.sea_at(rotation, 0.25),
            given[15],
            &format!("{line}: sea at"),
        );

        // Asked again, the memo's answer; bare, the same.
        same_all(
            &motion.lift_under(rotation, sea, None),
            &lift,
            &format!("{line}: asked again"),
        );
    }

    fn rest(&self, line: &str, rotation: &[f64], given: &[f64]) {
        let mut motion = self.motion().borrow_mut();
        let lift = motion.lift_under(rotation, given[0], None);
        let turn = motion.rest_turn(rotation, &lift);
        same(turn[0], given[1], &format!("{line}: rise"));
        same(turn[1], given[2], &format!("{line}: pitch"));
        same(turn[2], given[3], &format!("{line}: roll"));
    }

    fn girder(&mut self, line: &str, rotation: &[f64], given: &[f64]) {
        let mut state = FloodState {
            rotation: rotation.to_vec(),
            sea: given[0],
            water: water(&self.boxes(), given, 1),
            ..Default::default()
        };
        let girder = self.girder.as_mut().expect("her ship line first");
        girder.measure(&mut state);
        same(state.bending, given[4], &format!("{line}: bending"));
        same(state.bending_x, given[5], &format!("{line}: bending x"));
        same(
            girder.share_at(given[6], given[7]),
            given[8],
            &format!("{line}: share at"),
        );
        same(
            girder.share_at(given[9], 1.0),
            given[10],
            &format!("{line}: share aft of her"),
        );
    }

    fn move_line(
        &mut self,
        line: &str,
        rotation: &[f64],
        grounding: bool,
        given: &[f64],
        grounded: bool,
        steady: f64,
    ) {
        let mut boxes = self.boxes();
        let state = FloodState {
            rotation: rotation.to_vec(),
            sea: given[0],
            water: water(&boxes, given, 5),
            heave_rate: given[2],
            pitch_rate: given[3],
            roll_rate: given[4],
            ..Default::default()
        };
        let mut next = state.copy();
        let shared = self.motion.clone().expect("her ship line first");
        let mut guard = shared.borrow_mut();
        let moved: &mut ShipMotion = if grounding {
            self.aground.as_mut().expect("her ship line first")
        } else {
            &mut guard
        };
        moved.move_(&state, &mut next, &mut boxes, given[1]);
        for place in 0..9 {
            same(
                next.rotation[place],
                given[8 + place],
                &format!("{line}: rotation {place}"),
            );
        }

        same(next.sea, given[17], &format!("{line}: sea"));
        same(next.heave_rate, given[18], &format!("{line}: heave rate"));
        same(next.pitch_rate, given[19], &format!("{line}: pitch rate"));
        same(next.roll_rate, given[20], &format!("{line}: roll rate"));
        same(
            next.roll_stiffness,
            given[21],
            &format!("{line}: roll stiffness"),
        );
        assert_eq!(
            moved.grounded(rotation, given[0]),
            grounded,
            "{line}: grounded"
        );
        same(
            moved.steady_step(&next),
            steady,
            &format!("{line}: steady step"),
        );

        // Her boxes are left turned to where she is now.
        let up = Attitude::up(&next.rotation);
        let mut turned = TiltedBox::of(&self.structure.cells[0], &self.sea);
        turned.turn(up[0], up[1], up[2]);
        same(
            boxes[0].bottom(),
            turned.bottom(),
            &format!("{line}: boxes turned"),
        );
    }

    /// Her cells' boxes, turned level.
    fn shipping_line(
        &mut self,
        line: &str,
        cell: i32,
        rotation: &[f64],
        given: &[f64],
        ships: bool,
        highest: &[f64],
    ) {
        let shipped = self.shipped.as_mut().expect("her ship line first");
        shipped.begin(rotation, given[0]);
        same(
            ShippedWater::into(shipped, cell, given[1]),
            given[2],
            &format!("{line}: into"),
        );
        assert_eq!(shipped.ships(cell, given[1]), ships, "{line}: ships");
        same(
            shipped.highest(cell),
            highest[0],
            &format!("{line}: highest"),
        );
        same(shipped.highest(0), highest[1], &format!("{line}: no well"));
        same(
            ShippedWater::into(shipped, 0, given[1]),
            0.0,
            &format!("{line}: no well"),
        );
    }

    fn shipped_line(
        &mut self,
        line: &str,
        cell: usize,
        rotation: &[f64],
        held: bool,
        given: &[f64],
    ) {
        let up = Attitude::up(rotation);
        let mut boxes = self.boxes();
        for held_box in &mut boxes {
            held_box.turn(up[0], up[1], up[2]);
        }

        let mut state = FloodState {
            rotation: rotation.to_vec(),
            sea: given[0],
            water: vec![0.0; boxes.len()],
            ..FloodState::default()
        };
        state.water[cell] = boxes[cell].capacity() * 0.25;
        let mut heads = vec![0.0; boxes.len()];
        heads[cell] = given[2];
        let mut holds = vec![0u8; boxes.len()];
        holds[cell] = u8::from(held);
        let shipped = self.shipped.as_mut().expect("her ship line first");
        shipped.begin(rotation, given[0]);
        shipped.ship(&mut state, &mut heads, &holds, &mut boxes, given[1]);
        same(state.water[cell], given[3], &format!("{line}: water"));
        same(state.sea_given, given[4], &format!("{line}: sea given"));
        same(heads[cell], given[5], &format!("{line}: head"));
    }

    fn boxes(&self) -> Vec<TiltedBox> {
        self.structure
            .cells
            .iter()
            .map(|cell| TiltedBox::of(cell, &self.sea))
            .collect()
    }
}

/// Each cell's water: its capacity times the fill of its place, three by three.
fn water(boxes: &[TiltedBox], given: &[f64], fills: usize) -> Vec<f64> {
    boxes
        .iter()
        .enumerate()
        .map(|(cell, one)| one.capacity() * given[fills + (cell % 3)])
        .collect()
}
