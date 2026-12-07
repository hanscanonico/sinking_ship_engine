//! Everything a layout of hers is dressed with that never moves, but her lamps (ShipLamps hangs
//! those as it makes them): each family set down from the layout the Fittings were made for —
//! the whole ship's, or a piece's —, in turn (`dress`), or side by side and appended in the same
//! turn (`dress_beside`) (Unity's `ShipFittings`).
//!
//! **Client glue.** Unity's `OnAWorker` dressed each family on a worker of its own into fittings
//! of its own (`Fittings::beside`, `beside_unlaid` for those that keep clear of no leaf), her
//! doors in runs of doorways once their leaves were laid out (`door_fittings::lay`,
//! `door_fittings::dress_run`), and appended each in turn (`Fittings::append`): to the bit what
//! `dress` sets down in turn. The client runs that fan-out on `shoal_jobs` through
//! `dress_beside`'s `spread`.
//!
//! Her rigging (`rig_fittings`) is the last family: Unity dressed it apart, after the rest, by
//! the match's rules; here it reads them off the fittings (`Fittings::with_rules`), and she is
//! not rigged where they were given none. Every family of Unity's is ported (`TO_COME` is
//! empty).

use crate::fittings::Fittings;

/// A family of her fittings: its name, how it is set down, and whether it keeps clear of her
/// doors' leaves (Fittings::leaves) — dressed side by side, it is then begun once they are laid
/// out (door_fittings::lay), and the rest at once.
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

/// Her families after her doors, in the order they are set down, her rigging last.
pub const FAMILIES: [Family; 23] = [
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

/// Every family of hers set down in turn, her doors first, each told to its placements.
pub fn dress(fittings: &mut Fittings) {
    fittings.family = "DoorFittings";
    crate::door_fittings::dress(fittings);
    for family in &FAMILIES {
        fittings.family = family.name;
        (family.dress)(fittings);
    }
    fittings.family = "";
}

/// What `dress` sets down, each family into fittings of its own beside these (as Unity's
/// `OnAWorker` dresses them on workers) and appended in turn: the same placements, in the same
/// order. `spread` dresses each fittings given with the family beside it, on whatever workers
/// it likes ([`in_turn`] on this one); it must have dressed them all when it returns.
pub fn dress_beside<'a>(
    fittings: &mut Fittings<'a>,
    spread: impl Fn(&mut [Fittings<'a>], &[Family]),
) {
    // Her doors' leaves laid out, kept here; then each family given fittings of its own: those
    // that keep clear of the leaves given them, the rest none to read.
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

/// Dresses each fittings with its family in turn: a `spread` for `dress_beside` on one thread.
pub fn in_turn(into: &mut [Fittings], families: &[Family]) {
    for (fittings, family) in into.iter_mut().zip(families) {
        (family.dress)(fittings);
    }
}
