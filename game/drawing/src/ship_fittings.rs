//! Everything she is dressed with that never moves, but her lamps.

use crate::fittings::Fittings;

/// One that keeps clear of her doors' leaves is begun beside once they are laid out.
#[derive(Clone, Copy)]
pub struct Family {
    pub name: &'static str,
    pub dress: fn(&mut Fittings),
    pub keeps_clear_of_leaves: bool,
}

const fn family(name: &'static str, dress: fn(&mut Fittings), keeps: bool) -> Family {
    Family {
        name,
        dress,
        keeps_clear_of_leaves: keeps,
    }
}

/// After her doors, in the order set down; her rigging last, read off the match's rules.
pub const FAMILIES: [Family; 24] = [
    family("StairFittings", crate::stair_fittings::dress, false),
    family("PortFittings", crate::port_fittings::dress, true),
    family("HullGear", crate::hull_gear::dress, false),
    family("MastFittings", crate::mast_fittings::dress, false),
    family("BoatFittings", crate::boat_fittings::dress, false),
    family("VentFittings", crate::vent_fittings::dress, false),
    family("FurnitureFittings", crate::furniture_fittings::dress, false),
    family("CabinFittings", crate::cabin_fittings::dress, true),
    family("CorridorFittings", crate::corridor_fittings::dress, true),
    family("PublicFittings", crate::public_fittings::dress, true),
    family("ServiceFittings", crate::service_fittings::dress, true),
    family("RoomDressing", crate::room_dressing::dress, true),
    family("GearFittings", crate::gear_fittings::dress, false),
    family("DeckFittings", crate::deck_fittings::dress, false),
    family("HouseDressing", crate::house_dressing::dress, true),
    family("MooringFittings", crate::mooring_fittings::dress, false),
    family("MachineryFittings", crate::machinery_fittings::dress, false),
    family("SteamLines", crate::steam_lines::dress, false),
    family("EngineGratings", crate::engine_gratings::dress, false),
    family("HoldFittings", crate::hold_fittings::dress, false),
    family("LowerFittings", crate::lower_fittings::dress, false),
    family("VehicleFittings", crate::vehicle_fittings::dress, false),
    family("HoldDressing", crate::hold_dressing::dress, true),
    family("RigFittings", crate::rig_fittings::dress_by_rules, false),
];

/// Unity's families, in its order, that `FAMILIES` does not have yet.
pub const TO_COME: [&str; 0] = [];

pub fn dress(fittings: &mut Fittings) {
    fittings.family = "DoorFittings";
    crate::door_fittings::dress(fittings);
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
    let laid = crate::door_fittings::lay(fittings);
    if let Some(laid) = &laid {
        for (leaf, &at) in laid.leaves.iter().zip(&laid.leaves_at) {
            fittings.add_leaf(*leaf, at);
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
        doors.family = "DoorFittings";
        crate::door_fittings::dress_run(&mut doors, laid, 0, laid.doorways.len());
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
