//! Room furniture's models dress its boxes; the box, not the model, is what holds a body off.

use crate::fittings::{stand_scaled, Coats, Fittings, Kit};
use crate::furniture_kind::FurnitureKind;
use crate::paint::Finish;
use crate::room_furniture::{self, Piece};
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
pub const WATER_CLOSET: &str = "water_closet";
pub const BATHTUB: &str = "bathtub";
pub const WASH_BASIN: &str = "wash_basin";
pub const LINEN_SHELVES: &str = "linen_shelves";
pub const BAKE_OVEN: &str = "bake_oven";
pub const GYM_ROWER: &str = "gym_rower";
pub const GYM_CYCLE: &str = "gym_cycle";
pub const GYM_HORSE: &str = "gym_horse";
/// The saloons' loose chair (props.glb), stood fast at a desk.
pub const CHAIR: &str = "dining_chair";
pub const BARBER_CHAIR: &str = "barber_chair";
/// A café's armchair (furnishings.py): where the kit lacks it, the armchair is drawn.
pub const WICKER_CHAIR: &str = "wicker_chair";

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
pub const CHAIR_BOX: GVec3 = GVec3::new(0.41, 0.43, 0.91);
pub const BARBER_CHAIR_BOX: GVec3 = GVec3::new(0.66, 0.86, 1.16);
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
    }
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

fn place<'a>(piece: &Piece<'a>, placed: &mut Vec<Placed<'a>>) {
    let blocker = piece.blocker;
    let area = blocker.area;
    let middle = area.get_center();
    let outward = piece.facing;
    let along = Vec2::new(outward.y.abs(), outward.x.abs());
    let length = along.dot(area.size).abs() as f32;
    let depth = outward.dot(area.size).abs() as f32;
    let height = (blocker.top - blocker.bottom) as f32;
    let foot = blocker.bottom;
    let covered = if room_furniture::leathered(piece.room) {
        Some(Finish::Leather)
    } else {
        None
    };
    let put = |placed: &mut Vec<Placed<'a>>,
               part: &'static str,
               at: Vec2,
               bottom: f64,
               size: GVec3,
               made: GVec3| {
        placed.push(Placed {
            part,
            place: at_place(at, bottom, along, outward, size / made),
            covered,
            recoated: None,
            piece: piece.clone(),
        });
    };
    let whole = GVec3::new(length, depth, height);
    match piece.kind {
        FurnitureKind::Table => {
            // The cloth as made from its hem up, or a bare board made BOARD thick under its top.
            let bare = !laid(piece.room);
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
                covered,
                recoated: if bare { None } else { Some(&DAMASKED) },
                piece: piece.clone(),
            });
            for spot in posts(area.grow(-LEG_INSET), LEG_SIDE, LEG_SPAN) {
                put(
                    placed,
                    LEG,
                    spot,
                    foot,
                    GVec3::new(1.0, 1.0, height - top + 0.01),
                    GVec3::new(1.0, 1.0, LEG_MADE),
                );
            }
        }
        FurnitureKind::CardTable => put(placed, CARD_TABLE, middle, foot, whole, CARD_TABLE_BOX),
        FurnitureKind::WritingDesk => put(placed, DESK, middle, foot, whole, DESK_BOX),
        FurnitureKind::MessTable => put(placed, MESS, middle, foot, whole, MESS_BOX),
        FurnitureKind::Bench => {
            put(placed, SEAT, middle, foot, whole, SEAT_BOX);
            let length = length as f64;
            let spans = (((length - 2.0 * END_IN) / END_SPAN).ceil() as i32).max(1);
            for index in 0..=spans {
                let at = -(length * 0.5)
                    + END_IN
                    + (length - 2.0 * END_IN) * index as f64 / spans as f64;
                put(
                    placed,
                    BENCH_END,
                    middle + along * at,
                    foot,
                    GVec3::new(1.0, depth, height),
                    GVec3::new(1.0, SEAT_BOX.y, SEAT_BOX.z),
                );
            }
        }
        FurnitureKind::Settee => put(placed, SETTEE, middle, foot, whole, SETTEE_BOX),
        FurnitureKind::Armchair => {
            let part = if room_furniture::wickered(piece.room) {
                WICKER_CHAIR
            } else {
                ARMCHAIR
            };
            put(placed, part, middle, foot, whole, ARMCHAIR_BOX);
        }
        FurnitureKind::WaterCloset => {
            put(placed, WATER_CLOSET, middle, foot, whole, WATER_CLOSET_BOX);
        }
        FurnitureKind::Bathtub => put(placed, BATHTUB, middle, foot, whole, BATHTUB_BOX),
        FurnitureKind::WashBasin => put(placed, WASH_BASIN, middle, foot, whole, WASH_BASIN_BOX),
        FurnitureKind::BakeOven => put(placed, BAKE_OVEN, middle, foot, whole, BAKE_OVEN_BOX),
        FurnitureKind::GymRower => put(placed, GYM_ROWER, middle, foot, whole, GYM_ROWER_BOX),
        FurnitureKind::GymCycle => put(placed, GYM_CYCLE, middle, foot, whole, GYM_CYCLE_BOX),
        FurnitureKind::GymHorse => put(placed, GYM_HORSE, middle, foot, whole, GYM_HORSE_BOX),
        FurnitureKind::Chair => put(placed, CHAIR, middle, foot, whole, CHAIR_BOX),
        FurnitureKind::BarberChair => {
            put(placed, BARBER_CHAIR, middle, foot, whole, BARBER_CHAIR_BOX);
        }
        FurnitureKind::Counter | FurnitureKind::Range | FurnitureKind::LinenShelves => {
            let (part, made, count) = if piece.kind == FurnitureKind::Counter {
                (
                    COUNTER,
                    COUNTER_BOX,
                    ((length / COUNTER_BOX.x).round() as i32).max(1),
                )
            } else if piece.kind == FurnitureKind::LinenShelves {
                (
                    LINEN_SHELVES,
                    LINEN_SHELVES_BOX,
                    ((length / LINEN_SHELVES_BOX.x).round() as i32).max(1),
                )
            } else {
                (
                    RANGE,
                    RANGE_BOX,
                    ((length / RANGE_BOX.x).floor() as i32).max(1),
                )
            };
            for index in 0..count {
                let at =
                    -(length as f64 * 0.5) + (index as f64 + 0.5) * length as f64 / count as f64;
                put(
                    placed,
                    part,
                    middle + along * at,
                    foot,
                    GVec3::new(length / count as f32, depth, height),
                    made,
                );
            }
        }
        FurnitureKind::Apparatus => put(placed, APPARATUS, middle, foot, whole, APPARATUS_BOX),
        FurnitureKind::Berth => put(placed, BERTH, middle, foot, whole, BERTH_BOX),
        FurnitureKind::Stores => {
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
                        put(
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
