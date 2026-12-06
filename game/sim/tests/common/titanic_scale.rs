//! The C# `TitanicScale` (the Godot tests' fixture tests/fixtures/titanic_scale.gd). A layout
//! at the Titanic's scale for the spatial index's bench and tests (SH18): 270 m by 28 m, nine
//! decks 2.8 m apart, each cut into nine bays. Below the top deck every bay of a deck has a
//! corridor down her middle between walls with a door into each room, rooms 5 m long either
//! side, her hull's sides as walls, and a stair up out of the corridor's port half into a hole
//! in the deck above; the top deck is open, railed along both sides and her ends, with four
//! funnels. Built the same every time, here — never in the menu or the Fleet — and floated
//! high and level: nothing of her is ever wet.

use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::{Rect2, ShipLayout, SinkKeyframe, SinkScenario, Vec2, Vec3};

pub const LENGTH: f64 = 270.0;
pub const BEAM: f64 = 28.0;
pub const DECKS: i32 = 9;

/// The deck at height 0, her main deck: those under it stand at negative heights.
pub const MAIN: i32 = 5;
pub const DECK_SPACING: f64 = 2.8;
pub const BAYS: i32 = 9;
pub const ROOM: f64 = 5.0;
pub const CORRIDOR: f64 = 1.0;
pub const WALL: f64 = 0.2;
pub const DOOR: f64 = 1.1;

/// A stair's run along her from a bay's aft end, and its stretch across the corridor.
pub const STAIR_FROM: f64 = 2.0;
pub const STAIR_TO: f64 = 6.0;
pub const FUNNEL_RADIUS: f64 = 3.0;
pub const FUNNEL_HEIGHT: f64 = 15.0;

const FUNNELS: [f64; 4] = [-55.0, -25.0, 5.0, 35.0];

/// The layout: platforms, ramps, walls, railings and a spawn in every bay of every deck.
pub fn layout() -> ShipLayout {
    let mut made = ShipLayout {
        freeboard: (DECK_SPACING * MAIN as f64) + 2.0,
        deck_thickness: 0.3,
        dressed: false,
        ..ShipLayout::default()
    };
    for deck in 0..DECKS {
        for bay in 0..BAYS {
            add_bay(&mut made, deck, bay);
        }
    }

    let half = BEAM * 0.5;
    for deck in 0..DECKS - 1 {
        let floor_height = height(deck);
        for end in [-LENGTH * 0.5, (LENGTH * 0.5) - WALL] {
            add_wall(
                &mut made,
                Rect2::from_xywh(end, -half, WALL, BEAM),
                floor_height,
            );
        }
    }

    let top = height(DECKS - 1);
    for x in FUNNELS {
        made.blockers.push(ShipBlocker {
            shape: BlockerShape::Cylinder,
            centre: Vec2::new(x, 0.0),
            radius: FUNNEL_RADIUS,
            bottom: top,
            top: top + FUNNEL_HEIGHT,
            ..ShipBlocker::default()
        });
    }

    made.min_seats = 1;
    made.max_seats = made.spawns.len() as i32;
    made
}

/// A sinking that never comes: she floats level for as long as a match runs.
pub fn scenario() -> SinkScenario {
    let mut made = SinkScenario::default();
    made.keyframes.push(SinkKeyframe::default());
    made
}

fn height(deck: i32) -> f64 {
    (deck - MAIN) as f64 * DECK_SPACING
}

/// A bay of a deck: its four platforms around the hole over the stair from the deck under it
/// — on the bottom deck a fifth over the hole — and the rest as the module says.
fn add_bay(made: &mut ShipLayout, deck: i32, bay: i32) {
    let x0 = (-LENGTH * 0.5) + (bay as f64 * LENGTH / BAYS as f64);
    let bay_length = LENGTH / BAYS as f64;
    let half = BEAM * 0.5;
    let height = height(deck);
    let first = made.platforms.len();
    for area in [
        Rect2::from_xywh(x0, -half, STAIR_FROM, BEAM),
        Rect2::from_xywh(x0 + STAIR_TO, -half, bay_length - STAIR_TO, BEAM),
        Rect2::from_xywh(
            x0 + STAIR_FROM,
            -half,
            STAIR_TO - STAIR_FROM,
            half - CORRIDOR,
        ),
        Rect2::from_xywh(x0 + STAIR_FROM, 0.0, STAIR_TO - STAIR_FROM, half),
    ] {
        let name = format!("d{deck}_b{bay}_{}", made.platforms.len() - first);
        made.platforms.push(ShipPlatform {
            name,
            area,
            height,
            ..ShipPlatform::default()
        });
    }

    if deck == 0 {
        made.platforms.push(ShipPlatform {
            name: format!("d0_b{bay}_4"),
            area: Rect2::from_xywh(x0 + STAIR_FROM, -CORRIDOR, STAIR_TO - STAIR_FROM, CORRIDOR),
            height,
            ..ShipPlatform::default()
        });
    }

    if deck == DECKS - 1 {
        for index in [0, 2, 1] {
            let area = made.platforms[first + index].area;
            add_railing(
                made,
                first + index,
                area.position,
                Vec2::new(area.end().x, area.position.y),
            );
        }

        for index in [0, 3, 1] {
            let area = made.platforms[first + index].area;
            add_railing(
                made,
                first + index,
                Vec2::new(area.position.x, area.end().y),
                area.end(),
            );
        }

        if bay == 0 {
            add_railing(made, first, Vec2::new(x0, -half), Vec2::new(x0, half));
        }

        if bay == BAYS - 1 {
            add_railing(
                made,
                first + 1,
                Vec2::new(x0 + bay_length, -half),
                Vec2::new(x0 + bay_length, half),
            );
        }

        made.spawns
            .push(Vec3::new(x0 + (bay_length * 0.5), height, half * 0.5).held());
        return;
    }

    made.ramps.push(ShipRamp {
        area: Rect2::from_xywh(x0 + STAIR_FROM, -CORRIDOR, STAIR_TO - STAIR_FROM, CORRIDOR),
        axis: RampAxis::X,
        start_height: height,
        end_height: self::height(deck + 1),
        ..ShipRamp::default()
    });
    // C#'s Math.Round away from zero.
    let rooms = sim::SimMath::round_half_away(bay_length / ROOM) as i32;
    for side in [-1.0, 1.0] {
        let wall_z = if side > 0.0 {
            CORRIDOR
        } else {
            -CORRIDOR - WALL
        };
        let mut from = x0;
        for room in 0..rooms {
            let door = x0 + ((room as f64 + 0.5) * ROOM);
            add_wall(
                made,
                Rect2::from_xywh(from, wall_z, door - (DOOR * 0.5) - from, WALL),
                height,
            );
            from = door + (DOOR * 0.5);
        }

        add_wall(
            made,
            Rect2::from_xywh(from, wall_z, x0 + bay_length - from, WALL),
            height,
        );
        let room_z = if side > 0.0 {
            CORRIDOR + WALL
        } else {
            -half + WALL
        };
        let room_width = half - CORRIDOR - (WALL * 2.0);
        for room in 0..rooms {
            let x = x0 + (room as f64 * ROOM);
            add_wall(
                made,
                Rect2::from_xywh(x - (WALL * 0.5), room_z, WALL, room_width),
                height,
            );
        }

        let hull_z = if side > 0.0 { half - WALL } else { -half };
        add_wall(made, Rect2::from_xywh(x0, hull_z, bay_length, WALL), height);
    }

    made.spawns
        .push(Vec3::new(x0 + (bay_length * 0.5), height, CORRIDOR * 0.5).held());
}

/// A wall over an area from the deck at a height to the deck above.
fn add_wall(made: &mut ShipLayout, area: Rect2, floor_height: f64) {
    made.blockers.push(ShipBlocker {
        shape: BlockerShape::Box,
        area,
        bottom: floor_height,
        top: floor_height + DECK_SPACING,
        ..ShipBlocker::default()
    });
}

fn add_railing(made: &mut ShipLayout, platform: usize, from: Vec2, to: Vec2) {
    made.railings.push(ShipRailing {
        platform: platform as i32,
        from: from.held(),
        to: to.held(),
    });
}
