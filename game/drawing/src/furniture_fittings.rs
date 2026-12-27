//! Room furniture's models dress its boxes; the box, not the model, is what holds a body off.

use crate::deck_fittings::{BENCH as DECK_BENCH, BENCH_BOX as DECK_BENCH_BOX};
use crate::fittings::{stand_scaled, Coats, Fittings, Kit};
use crate::furniture_kind::FurnitureKind;
use crate::hall_suites;
use crate::lower_fittings;
use crate::machinery_fittings;
use crate::paint::Finish;
use crate::room_furniture::{self, Piece};
use crate::room_kinds::{self, Says};
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

pub(crate) const CLOTH: &str = "table_cloth";
pub const BARE: &str = "table_board";
pub(crate) const LEG: &str = "table_leg";
pub(crate) const CARD_TABLE: &str = "card_table";
pub(crate) const DESK: &str = "writing_desk";
pub(crate) const MESS: &str = "mess_table";
pub(crate) const SEAT: &str = "bench_seat";
pub(crate) const BENCH_END: &str = "bench_end";
pub(crate) const SETTEE: &str = "settee";
pub(crate) const ARMCHAIR: &str = "armchair";
pub(crate) const COUNTER: &str = "counter_bay";
pub const RANGE: &str = "range_bay";
pub const CRATE: &str = "stores_crate";
pub(crate) const APPARATUS: &str = "apparatus";
pub const BERTH: &str = "berth";
const WATER_CLOSET: &str = "water_closet";
pub const BATHTUB: &str = "bathtub";
const WASH_BASIN: &str = "wash_basin";
const LINEN_SHELVES: &str = "linen_shelves";
const BAKE_OVEN: &str = "bake_oven";
const GYM_ROWER: &str = "gym_rower";
const GYM_CYCLE: &str = "gym_cycle";
const GYM_HORSE: &str = "gym_horse";
/// The saloons' loose chair (props.glb), stood fast at a desk.
pub const CHAIR: &str = "dining_chair";
const BARBER_CHAIR: &str = "barber_chair";
/// A café's armchair (furnishings.py): where the kit lacks it, the armchair is drawn.
pub const WICKER_CHAIR: &str = "wicker_chair";

/// Her workrooms' pieces (workrooms.py): drawn only where the kit holds them.
pub const BUNK: &str = "crew_bunk";
const STORE_RACK: &str = "store_rack";
const TINS: &str = "rack_tins";
const LOAVES: &str = "rack_loaves";
const BOTTLES: &str = "rack_bottles";
pub const LAMPS: &str = "rack_lamps";
const PAINT: &str = "rack_paint";
pub const BAR_COUNTER: &str = "bar_counter";
const BAR_PUMPS: &str = "bar_pumps";
pub const COAT_RACK: &str = "coat_rack";
pub const WARDROBE: &str = "wardrobe";
pub const WORK_BENCH: &str = "work_bench";
pub const SINK: &str = "scullery_sink";
const PRINTING_PRESS: &str = "printing_press";
pub const TYPE_CABINET: &str = "type_cabinet";
pub const DRYING_HORSE: &str = "drying_horse";
pub const HAMPER: &str = "laundry_hamper";
pub const ASH_HOIST: &str = "ash_hoist";
pub const KNIFE_CLEANER: &str = "knife_cleaner";
pub const SAFE: &str = "iron_safe";
pub const BUTCHER_BLOCK: &str = "butcher_block";
pub const PHOTO_BENCH: &str = "photo_bench";
pub const DYNAMO: &str = "dynamo_set";

/// Needed at all; the washroom, linen, bakery and gymnasium parts (furnishings.py) optional.
const PARTS: [&str; 15] = [
    CLOTH, BARE, LEG, CARD_TABLE, DESK, MESS, SEAT, BENCH_END, SETTEE, ARMCHAIR, COUNTER, RANGE,
    CRATE, APPARATUS, BERTH,
];
pub(crate) const CASTING: &[&str] = &[
    CLOTH,
    CARD_TABLE,
    DESK,
    MESS,
    SEAT,
    SETTEE,
    ARMCHAIR,
    WICKER_CHAIR,
    COUNTER,
    RANGE,
    CRATE,
    APPARATUS,
    BERTH,
    BUNK,
    STORE_RACK,
    BAR_COUNTER,
    COAT_RACK,
    WARDROBE,
    WORK_BENCH,
    SINK,
    PRINTING_PRESS,
    TYPE_CABINET,
    DRYING_HORSE,
    HAMPER,
    ASH_HOIST,
    KNIFE_CLEANER,
    SAFE,
    BUTCHER_BLOCK,
    PHOTO_BENCH,
    DYNAMO,
    hall_suites::TUB_CHAIR,
    hall_suites::LOUNGE_SETTEE,
    hall_suites::LOUNGE_TABLE,
    hall_suites::WING_CHAIR,
    hall_suites::CLUB_CHAIR,
    hall_suites::PEDESTAL_TABLE,
    hall_suites::SALON_CHAIR,
    hall_suites::CANE_CHAIR,
    hall_suites::CANE_SETTEE,
    hall_suites::ROUND_TABLE,
    hall_suites::FIREPLACE,
    hall_suites::SMOKING_FIREPLACE,
    hall_suites::UPRIGHT_PIANO,
    hall_suites::GRAND_PIANO,
    hall_suites::PALM,
];

/// Long (its X), deep (its Y) and high, as tools/models/furniture.py makes each part.
pub const CLOTH_BOX: GVec3 = GVec3::new(0.8, 0.8, 0.72);
pub const CARD_TABLE_BOX: GVec3 = GVec3::new(0.9, 0.9, 0.75);
pub const DESK_BOX: GVec3 = GVec3::new(1.2, 0.65, 0.76);
pub const MESS_BOX: GVec3 = GVec3::new(4.0, 1.0, 0.75);
pub const SEAT_BOX: GVec3 = GVec3::new(1.0, 0.5, 0.45);
pub const SETTEE_BOX: GVec3 = GVec3::new(2.0, 0.8, 0.45);
pub const ARMCHAIR_BOX: GVec3 = GVec3::new(0.8, 0.8, 0.45);
pub const COUNTER_BOX: GVec3 = GVec3::new(1.0, 0.7, 1.0);
pub const RANGE_BOX: GVec3 = GVec3::new(1.2, 1.2, 0.9);
pub const CRATE_BOX: GVec3 = GVec3::new(0.7, 0.7, 0.6);
pub const APPARATUS_BOX: GVec3 = GVec3::new(1.5, 0.7, 1.0);
pub const WATER_CLOSET_BOX: GVec3 = GVec3::new(0.5, 0.7, 1.0);
pub const BATHTUB_BOX: GVec3 = GVec3::new(1.7, 0.75, 0.6);
pub const WASH_BASIN_BOX: GVec3 = GVec3::new(0.6, 0.5, 1.0);
pub const LINEN_SHELVES_BOX: GVec3 = GVec3::new(1.0, 0.5, 1.15);
pub const BAKE_OVEN_BOX: GVec3 = GVec3::new(1.6, 1.2, 1.2);
pub const GYM_ROWER_BOX: GVec3 = GVec3::new(2.0, 0.7, 0.6);
pub const GYM_CYCLE_BOX: GVec3 = GVec3::new(1.5, 0.5, 1.2);
pub const GYM_HORSE_BOX: GVec3 = GVec3::new(1.2, 0.6, 1.15);
const CHAIR_BOX: GVec3 = GVec3::new(0.41, 0.43, 0.91);
pub const BARBER_CHAIR_BOX: GVec3 = GVec3::new(0.66, 0.86, 1.16);
/// As tools/models/workrooms.py makes them.
pub const BUNK_BOX: GVec3 = GVec3::new(1.9, 0.7, 1.6);
pub const STORE_RACK_BOX: GVec3 = GVec3::new(1.0, 0.45, 1.9);
pub const BAR_COUNTER_BOX: GVec3 = GVec3::new(1.0, 0.6, 1.1);
pub const COAT_RACK_BOX: GVec3 = GVec3::new(1.2, 0.5, 1.85);
pub const WARDROBE_BOX: GVec3 = GVec3::new(1.0, 0.55, 2.0);
pub const WORK_BENCH_BOX: GVec3 = GVec3::new(1.8, 0.7, 0.95);
pub const SINK_BOX: GVec3 = GVec3::new(1.4, 0.6, 1.15);
pub const PRINTING_PRESS_BOX: GVec3 = GVec3::new(0.95, 1.0, 1.45);
pub const TYPE_CABINET_BOX: GVec3 = GVec3::new(0.9, 0.55, 1.15);
pub const DRYING_HORSE_BOX: GVec3 = GVec3::new(1.5, 0.5, 1.7);
pub const HAMPER_BOX: GVec3 = GVec3::new(0.8, 0.55, 0.65);
pub const ASH_HOIST_BOX: GVec3 = GVec3::new(1.0, 0.9, 1.6);
pub const KNIFE_CLEANER_BOX: GVec3 = GVec3::new(0.7, 0.55, 1.3);
pub const SAFE_BOX: GVec3 = GVec3::new(0.75, 0.7, 1.25);
pub const BUTCHER_BLOCK_BOX: GVec3 = GVec3::new(0.9, 0.65, 0.95);
pub const PHOTO_BENCH_BOX: GVec3 = GVec3::new(1.4, 0.6, 1.2);
pub const DYNAMO_BOX: GVec3 = GVec3::new(2.4, 1.0, 1.5);
pub const BERTH_BOX: GVec3 = GVec3::new(
    room_furniture::BERTH_LENGTH as f32,
    room_furniture::BERTH_WIDTH as f32,
    room_furniture::BERTH_RISE as f32,
);

/// As made: the cloth's hem over the floor, and a leg's height.
pub const CLOTH_HEM: f32 = 0.15;
pub const LEG_MADE: f32 = 0.16;

pub(crate) const DROP: f32 = 0.16;
pub(crate) const BOARD: f32 = 0.045;

/// Where passengers dine or sit (`Says::Laid`); else bare boards, as in her third class's rooms.
pub fn laid(room: &ShipRoom) -> bool {
    use crate::room_kinds::{says, Says};
    says(&room.name, Says::Laid)
        && (!says(&room.name, Says::ThirdClass) || says(&room.name, Says::Dining))
}

pub(crate) const LEG_INSET: f64 = 0.05;
pub(crate) const LEG_SIDE: f64 = 0.06;
pub(crate) const LEG_SPAN: f64 = 2.0;

pub(crate) const END_IN: f64 = 0.05;
pub(crate) const END_SPAN: f64 = 1.8;

/// The model has plain linen.
pub(crate) const DAMASKED: [(Finish, Finish); 1] = [(Finish::Linen, Finish::Damask)];

#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub part: &'static str,
    pub place: Mat4,
    pub covered: Option<Finish>,
    pub recoated: Option<&'static [(Finish, Finish)]>,
    pub piece: Piece<'a>,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

/// One bay's box for a piece drawn in bays.
pub fn made(kind: FurnitureKind) -> GVec3 {
    match kind {
        FurnitureKind::Table => CLOTH_BOX,
        FurnitureKind::CardTable => CARD_TABLE_BOX,
        FurnitureKind::WritingDesk => DESK_BOX,
        FurnitureKind::MessTable => MESS_BOX,
        FurnitureKind::Bench => SEAT_BOX,
        FurnitureKind::Settee => SETTEE_BOX,
        FurnitureKind::Armchair => ARMCHAIR_BOX,
        FurnitureKind::Counter => COUNTER_BOX,
        FurnitureKind::Range => RANGE_BOX,
        FurnitureKind::Apparatus => APPARATUS_BOX,
        FurnitureKind::Stores => CRATE_BOX,
        FurnitureKind::Berth => BERTH_BOX,
        FurnitureKind::WaterCloset => WATER_CLOSET_BOX,
        FurnitureKind::Bathtub => BATHTUB_BOX,
        FurnitureKind::WashBasin => WASH_BASIN_BOX,
        FurnitureKind::LinenShelves => LINEN_SHELVES_BOX,
        FurnitureKind::BakeOven => BAKE_OVEN_BOX,
        FurnitureKind::GymRower => GYM_ROWER_BOX,
        FurnitureKind::GymCycle => GYM_CYCLE_BOX,
        FurnitureKind::GymHorse => GYM_HORSE_BOX,
        FurnitureKind::Chair => CHAIR_BOX,
        FurnitureKind::BarberChair => BARBER_CHAIR_BOX,
        FurnitureKind::Bunk => BUNK_BOX,
        FurnitureKind::StoreRack => STORE_RACK_BOX,
        FurnitureKind::BarCounter => BAR_COUNTER_BOX,
        FurnitureKind::CoatRack => COAT_RACK_BOX,
        FurnitureKind::Wardrobe => WARDROBE_BOX,
        FurnitureKind::WorkBench => WORK_BENCH_BOX,
        FurnitureKind::Sink => SINK_BOX,
        FurnitureKind::PrintingPress => PRINTING_PRESS_BOX,
        FurnitureKind::TypeCabinet => TYPE_CABINET_BOX,
        FurnitureKind::DryingHorse => DRYING_HORSE_BOX,
        FurnitureKind::Hamper => HAMPER_BOX,
        FurnitureKind::AshHoist => ASH_HOIST_BOX,
        FurnitureKind::KnifeCleaner => KNIFE_CLEANER_BOX,
        FurnitureKind::Safe => SAFE_BOX,
        FurnitureKind::ButcherBlock => BUTCHER_BLOCK_BOX,
        FurnitureKind::PhotoBench => PHOTO_BENCH_BOX,
        FurnitureKind::Dynamo => DYNAMO_BOX,
        FurnitureKind::Pump => machinery_fittings::AUXILIARY_BOX,
        FurnitureKind::Tank => lower_fittings::TANK_BOX,
        FurnitureKind::Fireplace => hall_suites::FIREPLACE_BOX,
        FurnitureKind::UprightPiano => hall_suites::UPRIGHT_PIANO_BOX,
        FurnitureKind::GrandPiano => hall_suites::GRAND_PIANO_BOX,
        FurnitureKind::Palm => hall_suites::PALM_BOX,
    }
}

/// The one part a piece is drawn with, scaled to its box; None where it takes more to draw.
fn part_of(kind: FurnitureKind) -> Option<&'static str> {
    Some(match kind {
        FurnitureKind::CardTable => CARD_TABLE,
        FurnitureKind::WritingDesk => DESK,
        FurnitureKind::MessTable => MESS,
        FurnitureKind::Apparatus => APPARATUS,
        FurnitureKind::Berth => BERTH,
        FurnitureKind::WaterCloset => WATER_CLOSET,
        FurnitureKind::Bathtub => BATHTUB,
        FurnitureKind::WashBasin => WASH_BASIN,
        FurnitureKind::BakeOven => BAKE_OVEN,
        FurnitureKind::GymRower => GYM_ROWER,
        FurnitureKind::GymCycle => GYM_CYCLE,
        FurnitureKind::GymHorse => GYM_HORSE,
        FurnitureKind::Chair => CHAIR,
        FurnitureKind::BarberChair => BARBER_CHAIR,
        FurnitureKind::Bunk => BUNK,
        FurnitureKind::CoatRack => COAT_RACK,
        FurnitureKind::Wardrobe => WARDROBE,
        FurnitureKind::WorkBench => WORK_BENCH,
        FurnitureKind::Sink => SINK,
        FurnitureKind::PrintingPress => PRINTING_PRESS,
        FurnitureKind::TypeCabinet => TYPE_CABINET,
        FurnitureKind::DryingHorse => DRYING_HORSE,
        FurnitureKind::Hamper => HAMPER,
        FurnitureKind::AshHoist => ASH_HOIST,
        FurnitureKind::KnifeCleaner => KNIFE_CLEANER,
        FurnitureKind::Safe => SAFE,
        FurnitureKind::ButcherBlock => BUTCHER_BLOCK,
        FurnitureKind::PhotoBench => PHOTO_BENCH,
        FurnitureKind::Dynamo => DYNAMO,
        FurnitureKind::Pump => machinery_fittings::AUXILIARY,
        FurnitureKind::Tank => lower_fittings::TANK,
        FurnitureKind::Fireplace => hall_suites::FIREPLACE,
        FurnitureKind::UprightPiano => hall_suites::UPRIGHT_PIANO,
        FurnitureKind::GrandPiano => hall_suites::GRAND_PIANO,
        FurnitureKind::Palm => hall_suites::PALM,
        FurnitureKind::Table
        | FurnitureKind::Bench
        | FurnitureKind::Settee
        | FurnitureKind::Armchair
        | FurnitureKind::Counter
        | FurnitureKind::Range
        | FurnitureKind::Stores
        | FurnitureKind::LinenShelves
        | FurnitureKind::StoreRack
        | FurnitureKind::BarCounter => return None,
    })
}

/// What stands on a store's rack, by what its room is named for.
fn goods(room: &ShipRoom) -> &'static str {
    let says = |what: Says| room_kinds::says(&room.name, what);
    if says(Says::Bread) {
        LOAVES
    } else if says(Says::Lamps) {
        LAMPS
    } else if says(Says::Paint) {
        PAINT
    } else if says(Says::Drink) {
        BOTTLES
    } else {
        TINS
    }
}

/// Third class sits on teak, not on her saloons' red leather.
fn plain(room: &ShipRoom) -> bool {
    room_kinds::says(&room.name, Says::ThirdClass)
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    for mut placed in placements(fittings.layout()) {
        if placed.part == WICKER_CHAIR && !fittings.kit().has(WICKER_CHAIR) {
            placed.part = ARMCHAIR;
        }
        if !fittings.kit().has(placed.part) {
            continue;
        }
        let middle = placed.piece.blocker.area.get_center();
        let probe = crate::axes::point_of(middle.x, placed.piece.blocker.bottom + 0.3, middle.y);
        let inside = fittings.inside(probe);
        let coats = Coats {
            covered: placed.covered,
            recoated: placed.recoated.map_or(Vec::new(), |r| r.to_vec()),
            ..Coats::default()
        };
        match placed.piece.loose {
            Some(loose) => fittings.add_loose(placed.part, placed.place, inside, coats, loose),
            None => fittings.add_coated(placed.part, placed.place, inside, coats),
        }
    }
}

/// What ShipDrawing leaves to these models, by index among her blockers.
pub fn furnished(layout: &ShipLayout) -> Vec<bool> {
    let mut found = vec![false; layout.blockers.len()];
    for piece in room_furniture::of(layout) {
        found[piece.index] = true;
    }
    found
}

pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    let furnished = furnished(layout).into_iter().enumerate();
    furnished
        .filter_map(|(index, furnished)| furnished.then_some(index))
        .collect()
}

pub fn placements(layout: &ShipLayout) -> Vec<Placed<'_>> {
    let mut placed = Vec::new();
    for piece in room_furniture::of(layout) {
        place(&piece, &mut placed);
    }
    placed
}

/// Where a piece's models go: its box, turned to its front.
struct Set<'p, 'a> {
    piece: &'p Piece<'a>,
    middle: Vec2,
    along: Vec2,
    outward: Vec2,
    foot: f64,
    /// Its length, depth and height.
    whole: GVec3,
    covered: Option<Finish>,
}

impl<'p, 'a> Set<'p, 'a> {
    fn of(piece: &'p Piece<'a>) -> Self {
        let blocker = piece.blocker;
        let outward = piece.facing;
        let along = Vec2::new(outward.y.abs(), outward.x.abs());
        Set {
            piece,
            middle: blocker.area.get_center(),
            along,
            outward,
            foot: blocker.bottom,
            whole: GVec3::new(
                along.dot(blocker.area.size).abs() as f32,
                outward.dot(blocker.area.size).abs() as f32,
                (blocker.top - blocker.bottom) as f32,
            ),
            covered: room_furniture::leathered(piece.room).then_some(Finish::Leather),
        }
    }

    /// A part made `made` large, stretched to `size`.
    fn put(
        &self,
        placed: &mut Vec<Placed<'a>>,
        part: &'static str,
        at: Vec2,
        bottom: f64,
        size: GVec3,
        made: GVec3,
    ) {
        placed.push(Placed {
            part,
            place: at_place(at, bottom, self.along, self.outward, size / made),
            covered: self.covered,
            recoated: None,
            piece: self.piece.clone(),
        });
    }

    fn table(&self, placed: &mut Vec<Placed<'a>>) {
        let [length, depth, height] = self.whole.to_array();
        let Set {
            middle,
            foot,
            along,
            outward,
            ..
        } = *self;

        // The cloth as made from its hem up, or a bare board made BOARD thick under its top.
        let bare = !laid(self.piece.room);
        let top = (if bare { BOARD } else { DROP }).min(height * 0.5);
        let made = if bare { BOARD } else { CLOTH_BOX.z - CLOTH_HEM };
        let bottom = foot + height as f64 - (CLOTH_BOX.z * top / made) as f64;
        placed.push(Placed {
            part: if bare { BARE } else { CLOTH },
            place: at_place(
                middle,
                bottom,
                along,
                outward,
                GVec3::new(length / CLOTH_BOX.x, depth / CLOTH_BOX.y, top / made),
            ),
            covered: self.covered,
            recoated: if bare { None } else { Some(&DAMASKED) },
            piece: self.piece.clone(),
        });
        for spot in posts(self.piece.blocker.area.grow(-LEG_INSET), LEG_SIDE, LEG_SPAN) {
            self.put(
                placed,
                LEG,
                spot,
                foot,
                GVec3::new(1.0, 1.0, height - top + 0.01),
                GVec3::new(1.0, 1.0, LEG_MADE),
            );
        }
    }

    fn bench(&self, placed: &mut Vec<Placed<'a>>) {
        let [length, depth, height] = self.whole.to_array();
        let Set {
            middle,
            foot,
            along,
            whole,
            ..
        } = *self;

        self.put(placed, SEAT, middle, foot, whole, SEAT_BOX);
        let length = length as f64;
        let spans = (((length - 2.0 * END_IN) / END_SPAN).ceil() as i32).max(1);
        for index in 0..=spans {
            let at =
                -(length * 0.5) + END_IN + (length - 2.0 * END_IN) * index as f64 / spans as f64;
            self.put(
                placed,
                BENCH_END,
                middle + along * at,
                foot,
                GVec3::new(1.0, depth, height),
                GVec3::new(1.0, SEAT_BOX.y, SEAT_BOX.z),
            );
        }
    }

    fn bays(&self, placed: &mut Vec<Placed<'a>>) {
        let [length, depth, height] = self.whole.to_array();
        let Set {
            middle,
            foot,
            along,
            ..
        } = *self;

        let made = made(self.piece.kind);
        let bays = length / made.x;
        let (part, count) = match self.piece.kind {
            FurnitureKind::Counter => (COUNTER, bays.round()),
            FurnitureKind::LinenShelves => (LINEN_SHELVES, bays.round()),
            FurnitureKind::StoreRack => (STORE_RACK, bays.round()),
            FurnitureKind::BarCounter => (BAR_COUNTER, bays.round()),
            _ => (RANGE, bays.floor()),
        };
        let count = (count as i32).max(1);
        let bay = GVec3::new(length / count as f32, depth, height);
        for index in 0..count {
            let at = -(length as f64 * 0.5) + (index as f64 + 0.5) * length as f64 / count as f64;
            let spot = middle + along * at;
            self.put(placed, part, spot, foot, bay, made);
            if self.piece.kind == FurnitureKind::StoreRack {
                self.put(placed, goods(self.piece.room), spot, foot, bay, made);
            }
        }
        if self.piece.kind == FurnitureKind::BarCounter {
            self.put(placed, BAR_PUMPS, middle, foot, made, made);
        }
    }

    fn crates(&self, placed: &mut Vec<Placed<'a>>) {
        let [length, depth, height] = self.whole.to_array();
        let Set {
            middle,
            foot,
            along,
            outward,
            ..
        } = *self;

        let across_along = ((length / CRATE_BOX.x).round() as i32).max(1);
        let across_deep = ((depth / CRATE_BOX.y).round() as i32).max(1);
        let levels = ((height / CRATE_BOX.z).round() as i32).max(1);
        let cell = GVec3::new(
            length / across_along as f32,
            depth / across_deep as f32,
            height / levels as f32,
        );
        for i in 0..across_along {
            for j in 0..across_deep {
                let spot = middle
                    + along * ((i as f64 + 0.5) * cell.x as f64 - length as f64 * 0.5)
                    + outward * ((j as f64 + 0.5) * cell.y as f64 - depth as f64 * 0.5);
                for level in 0..levels {
                    self.put(
                        placed,
                        CRATE,
                        spot,
                        foot + (level as f32 * cell.z) as f64,
                        cell,
                        CRATE_BOX,
                    );
                }
            }
        }
    }
}

fn place<'a>(piece: &Piece<'a>, placed: &mut Vec<Placed<'a>>) {
    let set = Set::of(piece);
    let (middle, foot, whole) = (set.middle, set.foot, set.whole);
    if let Some((part, made)) = hall_suites::part(piece) {
        set.put(placed, part, middle, foot, whole, made);
        return;
    }
    match piece.kind {
        FurnitureKind::Table => set.table(placed),
        FurnitureKind::Bench => set.bench(placed),
        FurnitureKind::Settee if plain(piece.room) => {
            set.put(placed, DECK_BENCH, middle, foot, whole, DECK_BENCH_BOX);
        }
        FurnitureKind::Settee => set.put(placed, SETTEE, middle, foot, whole, SETTEE_BOX),
        FurnitureKind::Armchair if plain(piece.room) => {
            set.put(placed, CHAIR, middle, foot, CHAIR_BOX, CHAIR_BOX);
        }
        FurnitureKind::Armchair => {
            let part = if room_furniture::wickered(piece.room) {
                WICKER_CHAIR
            } else {
                ARMCHAIR
            };
            set.put(placed, part, middle, foot, whole, ARMCHAIR_BOX);
        }
        FurnitureKind::Counter
        | FurnitureKind::Range
        | FurnitureKind::LinenShelves
        | FurnitureKind::StoreRack
        | FurnitureKind::BarCounter => set.bays(placed),
        FurnitureKind::Stores => set.crates(placed),
        kind => {
            if let Some(part) = part_of(kind) {
                set.put(placed, part, middle, foot, whole, made(kind));
            }
        }
    }
}

/// Turned, never mirrored, so a piece's ends are its model's.
fn at_place(middle: Vec2, bottom: f64, along: Vec2, outward: Vec2, scale: GVec3) -> Mat4 {
    let at = crate::axes::point_of(middle.x, bottom, middle.y);
    let across = crate::axes::point_of(along.x, 0.0, along.y);
    let front = crate::axes::point_of(outward.x, 0.0, outward.y);
    let place = stand_scaled(at, across, front, GVec3::Y, scale);
    if place.determinant() < 0.0 {
        stand_scaled(at, -across, front, GVec3::Y, scale)
    } else {
        place
    }
}

/// One at each corner and a pair more every span along a long one (FurnitureDressing._posts).
pub fn posts(area: Rect2, side: f64, span: f64) -> Vec<Vec2> {
    let inner = area.grow(-side * 0.5);
    let along_x = inner.size.x >= inner.size.y;
    let length = if along_x { inner.size.x } else { inner.size.y };
    let spans = ((length / span).ceil() as i32).max(1);
    let mut spots = Vec::new();
    for index in 0..=spans {
        let at = length * index as f64 / spans as f64;
        if along_x {
            spots.push(Vec2::new(inner.position.x + at, inner.position.y));
            spots.push(Vec2::new(inner.position.x + at, inner.end().y));
        } else {
            spots.push(Vec2::new(inner.position.x, inner.position.y + at));
            spots.push(Vec2::new(inner.end().x, inner.position.y + at));
        }
    }
    spots
}
