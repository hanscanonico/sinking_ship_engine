//! Everything she is dressed with that never moves, but her lamps.

use crate::body_parts::{Blockers, BodyPart, Takes};
use crate::fittings::Fittings;
use crate::part_kit::Kit;
use crate::{
    boat_fittings, cabin_fittings, deck_fittings, door_fittings, furniture_fittings, gear_fittings,
    grand_stair, hold_fittings, lift_fittings, lower_fittings, machinery, machinery_fittings,
    public_fittings, rig_fittings, rig_line, service_fittings, stair_fittings, titanic_fittings,
    vent_fittings,
};
use std::collections::HashSet;
use std::sync::LazyLock;

/// What the kit, the body and the shadows read of a family is gathered from here (ADR 0141).
#[derive(Clone, Copy)]
pub struct Family {
    pub name: &'static str,
    pub dress: fn(&mut Fittings),
    /// Begun beside once her doors' leaves are laid out.
    pub keeps_clear_of_leaves: bool,
    pub takes: Option<Takes>,
    /// Parts big enough for their shadow to be seen; a rim, hinge, rail or lamp guard casts none.
    pub casting: &'static [&'static str],
    /// Drawn as wires (ADR 0025): modelled along +X from the pivot, kept a pixel thick.
    pub wires: &'static [&'static str],
}

const fn family(name: &'static str, dress: fn(&mut Fittings), keeps: bool) -> Family {
    Family {
        name,
        dress,
        keeps_clear_of_leaves: keeps,
        takes: None,
        casting: &[],
        wires: &[],
    }
}

impl Family {
    const fn with_casting(self, casting: &'static [&'static str]) -> Family {
        Family { casting, ..self }
    }

    const fn with_wires(self, wires: &'static [&'static str]) -> Family {
        Family { wires, ..self }
    }

    const fn taking(self, part: BodyPart, has: fn(&dyn Kit) -> bool) -> Family {
        let takes = Some(Takes {
            part,
            has: Some(has),
            drawn: None,
        });
        Family { takes, ..self }
    }

    /// Adds to what is left out where the part is taken, but never holds it back.
    const fn helping(self, part: BodyPart, drawn: fn(&Blockers) -> Vec<usize>) -> Family {
        let takes = Some(Takes {
            part,
            has: None,
            drawn: Some(drawn),
        });
        Family { takes, ..self }
    }

    const fn leaving_out(self, drawn: fn(&Blockers) -> Vec<usize>) -> Family {
        let Some(takes) = self.takes else {
            panic!("a family leaves out only what it takes");
        };
        let takes = Some(Takes {
            drawn: Some(drawn),
            ..takes
        });
        Family { takes, ..self }
    }
}

/// Dressed before `FAMILIES`, its leaves laid out first for those that keep clear of them.
const DOORS: Family =
    family("DoorFittings", door_fittings::dress, false).with_casting(door_fittings::CASTING);

/// After her doors, in the order set down; her rigging last, read off the match's rules.
pub const FAMILIES: [Family; 29] = [
    family("StairFittings", stair_fittings::dress, false)
        .with_casting(stair_fittings::CASTING)
        .taking(BodyPart::Stairs, stair_fittings::has),
    family("GrandStair", grand_stair::dress, false)
        .with_casting(grand_stair::CASTING)
        .taking(BodyPart::Stairs, grand_stair::has)
        .leaving_out(|at| grand_stair::drawn(at.layout)),
    family("PortFittings", crate::port_fittings::dress, true),
    family("HullGear", crate::hull_gear::dress, false),
    family("MastFittings", crate::mast_fittings::dress, false),
    family("BoatFittings", boat_fittings::dress, false)
        .with_casting(boat_fittings::CASTING)
        .taking(BodyPart::Boats, boat_fittings::has),
    family("VentFittings", vent_fittings::dress, false)
        .with_casting(vent_fittings::CASTING)
        .taking(BodyPart::Vents, vent_fittings::has),
    family("FurnitureFittings", furniture_fittings::dress, false)
        .with_casting(furniture_fittings::CASTING)
        .taking(BodyPart::Furniture, furniture_fittings::has)
        .leaving_out(|at| furniture_fittings::drawn(at.layout)),
    family("CabinFittings", cabin_fittings::dress, true)
        .with_casting(cabin_fittings::CASTING)
        .helping(BodyPart::Furniture, |at| cabin_fittings::drawn(at.survey)),
    family("CorridorFittings", crate::corridor_fittings::dress, true),
    family("SillFittings", crate::sill_fittings::dress, false),
    family("PublicFittings", public_fittings::dress, true).with_casting(public_fittings::CASTING),
    family("ServiceFittings", service_fittings::dress, true)
        .with_casting(service_fittings::CASTING)
        .helping(BodyPart::Furniture, |at| service_fittings::drawn(at.survey)),
    family("RoomDressing", crate::room_dressing::dress, true),
    family("GearFittings", gear_fittings::dress, false)
        .with_casting(gear_fittings::CASTING)
        .taking(BodyPart::Gear, gear_fittings::has)
        .leaving_out(|at| gear_fittings::drawn(at.layout)),
    family("TitanicFittings", titanic_fittings::dress, false)
        .with_casting(titanic_fittings::CASTING)
        .taking(BodyPart::Gear, titanic_fittings::has)
        .leaving_out(|at| titanic_fittings::drawn(at.layout)),
    family("LiftFittings", lift_fittings::dress, false)
        .with_casting(lift_fittings::CASTING)
        .taking(BodyPart::Gear, lift_fittings::has)
        .leaving_out(|at| lift_fittings::drawn(at.layout)),
    family("DeckFittings", deck_fittings::dress, false)
        .with_casting(deck_fittings::CASTING)
        .taking(BodyPart::Decks, deck_fittings::has)
        .leaving_out(|at| deck_fittings::drawn(at.layout, at.indoors())),
    family("HouseDressing", crate::house_dressing::dress, true),
    family("MooringFittings", crate::mooring_fittings::dress, false),
    family("DeckLife", crate::deck_life::dress, true).with_casting(crate::deck_life::CASTING),
    family("MachineryFittings", machinery_fittings::dress, true)
        .with_casting(machinery_fittings::CASTING)
        .taking(BodyPart::Machinery, machinery_fittings::has)
        .leaving_out(|at| machinery::drawn(at.layout, at.indoors())),
    family("SteamLines", crate::steam_lines::dress, false),
    family("EngineGratings", crate::engine_gratings::dress, false),
    family("HoldFittings", hold_fittings::dress, false).with_casting(hold_fittings::CASTING),
    family("LowerFittings", lower_fittings::dress, false)
        .with_casting(lower_fittings::CASTING)
        .taking(BodyPart::Machinery, lower_fittings::has)
        .leaving_out(|at| lower_fittings::drawn(at.layout, at.survey.kinds())),
    family("VehicleFittings", crate::vehicle_fittings::dress, false),
    family("HoldDressing", crate::hold_dressing::dress, true),
    family("RigFittings", rig_fittings::dress_by_rules, false).with_wires(rig_line::WIRES),
];

/// Unity's families, in its order, that `FAMILIES` does not have yet.
pub const TO_COME: [&str; 0] = [];

/// Her doors, then `FAMILIES`.
pub fn every() -> impl Iterator<Item = &'static Family> {
    const ALL: &[Family] = &FAMILIES;
    std::iter::once(&DOORS).chain(ALL)
}

/// Gathered once from the families' own lists (`Family::casting`).
static CASTING: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let families = every();
    families
        .flat_map(|family| family.casting.iter().copied())
        .collect()
});

static WIRES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let families = every();
    families
        .flat_map(|family| family.wires.iter().copied())
        .collect()
});

/// Its glass never casts, whatever this says.
pub fn casts(part: &str) -> bool {
    CASTING.contains(part)
}

pub fn is_wire(part: &str) -> bool {
    WIRES.contains(part)
}

pub fn dress(fittings: &mut Fittings) {
    fittings.family = DOORS.name;
    (DOORS.dress)(fittings);
    for family in &FAMILIES {
        fittings.family = family.name;
        (family.dress)(fittings);
    }
    fittings.family = "";
}

/// What `dress` sets down, in its order; `spread` must have dressed every family on return.
pub fn dress_beside<'a>(
    fittings: &mut Fittings<'a>,
    spread: impl Fn(&mut [Fittings<'a>], &[Family]),
) {
    let laid = door_fittings::lay(fittings);
    if let Some(laid) = &laid {
        for &leaf in &laid.leaves {
            fittings.add_leaf(leaf);
        }
    }
    let mut into: Vec<Fittings<'a>> = FAMILIES
        .iter()
        .map(|family| {
            let mut beside = if family.keeps_clear_of_leaves {
                fittings.beside(fittings.indoors())
            } else {
                fittings.beside_unlaid(fittings.indoors())
            };
            beside.family = family.name;
            beside
        })
        .collect();
    if let Some(laid) = &laid {
        let mut doors = fittings.beside(fittings.indoors());
        doors.family = DOORS.name;
        door_fittings::dress_run(&mut doors, laid, 0, laid.doorways.len());
        fittings.append(doors);
    }
    spread(&mut into, &FAMILIES);
    for beside in into {
        fittings.append(beside);
    }
}

/// A `spread` for `dress_beside` on one thread.
pub fn in_turn(into: &mut [Fittings], families: &[Family]) {
    for (fittings, family) in into.iter_mut().zip(families) {
        (family.dress)(fittings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn each_casting_part_and_wire_is_stated_once() {
        let mut owners: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for family in every() {
            for &part in family.casting.iter().chain(family.wires) {
                owners.entry(part).or_default().push(family.name);
            }
        }
        for (part, families) in &owners {
            assert_eq!(families.len(), 1, "{part} is stated by {families:?}");
        }
    }

    /// The parts `fittings::CASTING` and `WIRES` listed before the families stated them.
    #[test]
    fn the_gathered_parts_are_those_once_listed() {
        let listed = [
            "stair_tread",
            "stair_plate_tread",
            "stair_riser",
            "stair_stringer",
            "steel_leaf",
            "wood_leaf",
            "stowed_boat",
            "boat_davit",
            "welin_davit",
            "cowl_vent",
            "mushroom_vent",
            "table_cloth",
            "card_table",
            "writing_desk",
            "mess_table",
            "bench_seat",
            "settee",
            "armchair",
            "counter_bay",
            "range_bay",
            "stores_crate",
            "apparatus",
            "berth",
            "crew_bunk",
            "store_rack",
            "bar_counter",
            "coat_rack",
            "wardrobe",
            "work_bench",
            "scullery_sink",
            "printing_press",
            "type_cabinet",
            "drying_horse",
            "laundry_hamper",
            "ash_hoist",
            "knife_cleaner",
            "iron_safe",
            "butcher_block",
            "photo_bench",
            "dynamo_set",
            "capstan_barrel",
            "windlass_case",
            "winch_frame",
            "steam_cylinder",
            "electric_winch",
            "crane_pedestal",
            "crane_house",
            "crane_jib",
            "crutch_post",
            "wildcat",
            "docking_wheel",
            "skylight_bay",
            "locker_bay",
            "deck_bench",
            "hatch_cover",
            "towing_post",
            "engine_bay",
            "aux_machine",
            "condenser",
            "boiler_shell",
            "boiler_uptake",
            "cargo_rack",
            "plummer_block",
            "shaft_end",
            "steering_engine",
            "chain_bin",
            "tank_body",
            "locker",
            "washstand",
            "folded_berth",
            "bookcase",
            "sideboard",
            "wheel_stand",
            "dresser",
            "barrel",
            "fish_boxes",
            "luggage",
            "folded_chairs",
            "steamer_chair",
            "mop_bucket",
            "trawl_net",
            "coal_sacks",
            "creels",
            "rope_hank",
            "rope_fender",
            "ensign_staff",
            "signal_mast",
            "search_light",
            "wicker_chair",
            "tub_chair",
            "wing_chair",
            "club_chair",
            "salon_chair",
            "cane_chair",
            "lounge_settee",
            "cane_settee",
            "lounge_table",
            "pedestal_table",
            "round_table",
            "fireplace",
            "smoking_fireplace",
            "upright_piano",
            "grand_piano",
            "palm_stand",
            "wing_cab",
            "engine_telegraph",
            "crows_nest",
            "binnacle",
            "anchor_crane",
            "compass_platform",
            "fan_hood",
            "collapsible_boat",
            "lift_bay",
            "lift_bay_middle",
            "second_lift_front",
            "lift_gear",
            "grand_cherub",
            "grand_column",
            "grand_dome_roof",
            "grand_dome_aft_roof",
            "grand_skirt_narrow",
            "grand_skirt_aft",
            "grand_stair_main",
            "grand_stair_top",
            "grand_stair_dining",
            "grand_stair_narrow",
            "grand_stair_aft",
            "grand_well_main",
            "grand_well_boat",
            "grand_well_narrow",
            "grand_well_aft",
            "grand_well_aft_top",
        ];
        let mut gathered: Vec<&str> = every().flat_map(|f| f.casting.iter().copied()).collect();
        gathered.sort_unstable();
        let mut listed = listed.to_vec();
        listed.sort_unstable();
        assert_eq!(gathered, listed);
        assert!(listed.iter().all(|part| casts(part) && !is_wire(part)));
        assert!(!casts("hatch_cleat") && !casts("rig_rope"));

        let mut wires: Vec<&str> = every().flat_map(|f| f.wires.iter().copied()).collect();
        wires.sort_unstable();
        assert_eq!(wires, ["rig_rope", "rig_wire"]);
        assert!(is_wire("rig_rope") && is_wire("rig_wire") && !is_wire("derrick_boom"));
    }

    #[test]
    fn every_part_of_her_body_some_family_holds_back() {
        use BodyPart::*;
        for part in [Stairs, Boats, Vents, Furniture, Gear, Decks, Machinery] {
            let held = every()
                .filter_map(|family| family.takes)
                .any(|takes| takes.part == part && takes.has.is_some());
            assert!(held, "{part:?} is taken by a family that holds it back");
        }
    }
}
