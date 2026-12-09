//! How wet her plating and her open decks are (Unity's `HullWetness`, `DeckWetness`, `WetHull`
//! and `WetDecks`; the Godot game's DeckWetness).
//!
//! - **Her plating** (`HullWetness`): the dark band a hull afloat shows just over where the sea
//!   meets her. Each side of her drawn shell is a grid of patches, COLUMN along her by ROW up her
//!   side, keel to sheer; a patch the sea stands within REACH of is wet, and dries over
//!   DRY_SECONDS once the sea has drawn down off it, so the band follows her draft, her heel and
//!   her trim.
//! - **Her open decks** (`DeckWetness`): a patch the sea comes within reach of — its lap, its
//!   wash, a lurch dipping a deck's edge under — is soaked, and dries over its DRY_SECONDS once
//!   the sea has drawn back off it. A deck in her rooms is not tracked.
//!
//! Both are read off the schedule's pose by the match's ticks, a share of her a tick, so a replay
//! and a live match soak alike; once her hull has parted, each patch as the piece of her it is on
//! stands (Unity's `FxPieces.At`, C4's: `piece_pose` here). Presentation only.
//!
//! **Client glue** (Unity's WetHull and WetDecks were HDRP decals): each tick `step(tick)`; every
//! `hull::ROUND` ticks, for each side or deck whose `changed` is set, clear it and write its
//! picture (`hull_pixels`/`deck_pixels`, alpha bytes of WET's or SOAKED's colour) into a texture;
//! draw it as a decal over her weathered faces (or, lacking decals in Shoal, as a wetness mask
//! her paint reads: darken toward the colour by alpha and raise smoothness to the decal's), on
//! each piece over the stretch `stretch` gives, hidden while the picture is all dry. `clear` on a
//! seek.

use crate::hull_shape::HullShape;
use glam::Vec2 as GVec2;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_pose::ShipPose;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Whether a pose has her whole: no pieces, or only her first standing (Unity's `SinkingFx.Whole`).
pub fn whole(pose: &ShipPose) -> bool {
    pose.pieces.is_empty() || (pose.standing.len() == 1 && pose.standing[0] == 0)
}

/// The pose of the piece a ship point lies on, as a pose of the schedule's has her: the pose
/// itself while she is whole (Unity's `FxPieces.At`: of the pieces standing, aft to fore, the
/// last that begins at or aft of the point).
pub fn piece_pose(schedule: &SinkSchedule, pose: &Arc<ShipPose>, point: Vec3) -> Arc<ShipPose> {
    if whole(pose) {
        return pose.clone();
    }

    let standing = &pose.standing;
    let mut piece = standing[0];
    for at in (1..standing.len()).rev() {
        if point.x >= schedule.span_of(standing[at]).x {
            piece = standing[at];
            break;
        }
    }

    pose.of_piece(piece)
}

/// How wet a patch last wet at one tick is at another, in `levels` steps, drying over so many
/// seconds: `levels` soaked, 0 dry.
fn level(wet_at: i32, tick: i32, dry_seconds: f64, levels: i32) -> u8 {
    if wet_at < 0 {
        return 0;
    }

    let dried = (tick - wet_at) as f64 / (dry_seconds * Ticks::RATE as f64);
    (((1.0 - dried) * levels as f64).ceil() as i32).clamp(0, levels) as u8
}

/// The stretch of an area a piece holds, along her (x), as its decal draws it: its middle along
/// her and its length, and the share of the area's picture it shows (scale, bias along v, from
/// the area's aft edge). None where the piece holds none of it (Unity's `WetDecks.Stretch`).
pub fn stretch(area: Rect2, span: Vec2) -> Option<(f64, f64, GVec2, GVec2)> {
    let from = f64::max(area.position.x, span.x);
    let to = f64::min(area.position.x + area.size.x, span.y);
    let middle = (from + to) * 0.5;
    let length = f64::max(to - from, 0.0);
    let scale = GVec2::new(
        1.0,
        if area.size.x > 0.0 {
            (length / area.size.x) as f32
        } else {
            1.0
        },
    );
    let bias = GVec2::new(
        0.0,
        if area.size.x > 0.0 {
            ((from - area.position.x) / area.size.x) as f32
        } else {
            0.0
        },
    );
    (to > from).then_some((middle, length, scale, bias))
}

/// Her plating's wetness.
pub mod hull {
    /// A patch: how long along her, how high up her side, in metres.
    pub(crate) const COLUMN: f64 = 0.5;
    pub const ROW: f64 = 0.1;

    /// How far over the sea's face its lap wets her plating, in metres.
    pub const REACH: f64 = 0.6;

    /// How long plating the sea has left takes to dry, in seconds.
    pub const DRY_SECONDS: f64 = 150.0;

    /// The steps wetness is told in.
    pub const LEVELS: i32 = 15;

    /// How many of her columns are looked at a tick, at least: each is looked at again within
    /// ROUND ticks.
    pub(crate) const COLUMNS_PER_TICK: usize = 48;
    pub const ROUND: i32 = 10;

    /// Wet paint (WetHull): the colour it goes toward, how far, and how smooth it shines.
    pub const WET: [f32; 3] = [0.004, 0.004, 0.005];
    pub(crate) const WET_SHARE: f32 = 0.6;
    pub const WET_SMOOTHNESS: f32 = 0.85;

    /// How wet a patch last wet at one tick is at another.
    pub fn level(wet_at: i32, tick: i32) -> u8 {
        super::level(wet_at, tick, DRY_SECONDS, LEVELS)
    }
}

/// One side of her: 1 starboard, -1 port; per patch, column by column up her side, how wet it shows.
#[derive(Clone, Debug)]
pub struct Side {
    pub way: i32,
    /// Per column, how far out her shell stands at her waterline as built.
    pub out: Vec<f64>,
    /// Per column, the highest row the sea is within reach of now, -1 for none.
    pub sea: Vec<i32>,
    /// Per column, the highest row ever wet.
    pub highest: Vec<i32>,
    /// Per patch (column * rows + row), the tick it was last wet, -1 for never.
    pub wet_at: Vec<i32>,
    /// Per patch, how wet it shows, in LEVELS.
    pub shown: Vec<u8>,
    pub changed: bool,
}

/// Her plating's wetness, over her drawn shell.
pub struct HullWetness {
    schedule: Arc<SinkSchedule>,
    sides: Vec<Side>,
    next: usize,
    pub aft: f64,
    pub fore: f64,
    pub bottom: f64,
    pub top: f64,
    pub columns: usize,
    pub rows: usize,
}

impl HullWetness {
    /// Over the drawn shell of a ship (no sides for a ship with no shell to wet).
    pub fn new(layout: &ShipLayout, schedule: Arc<SinkSchedule>) -> HullWetness {
        let mut made = HullWetness {
            schedule,
            sides: Vec::new(),
            next: 0,
            aft: 0.0,
            fore: 0.0,
            bottom: 0.0,
            top: 0.0,
            columns: 0,
            rows: 0,
        };
        let Some(structure) = layout.structure.clone() else {
            return made;
        };
        if structure.sections.len() < 2 {
            return made;
        }

        let shell = HullShape::of(layout);
        made.aft = shell.stations[0];
        made.fore = shell.stations[shell.stations.len() - 1];
        made.bottom = f64::INFINITY;
        made.top = f64::NEG_INFINITY;
        for lines in &shell.lines {
            for line in lines {
                for point in line {
                    made.bottom = f64::min(made.bottom, point.y);
                    made.top = f64::max(made.top, point.y);
                }
            }
        }

        made.columns = usize::max(1, ((made.fore - made.aft) / hull::COLUMN).ceil() as usize);
        made.rows = usize::max(1, ((made.top - made.bottom) / hull::ROW).ceil() as usize);
        for way in [1, -1] {
            let out = (0..made.columns)
                .map(|column| {
                    let breadth = shell.breadth(made.x(column), structure.waterline_y, way);
                    way as f64 * if breadth.is_nan() { 0.0 } else { breadth }
                })
                .collect();
            made.sides.push(Side {
                way,
                out,
                sea: vec![-1; made.columns],
                highest: vec![-1; made.columns],
                wet_at: vec![-1; made.columns * made.rows],
                shown: vec![0; made.columns * made.rows],
                changed: true,
            });
        }

        made
    }

    /// Starboard, then port; none for a ship with no shell.
    pub fn sides(&self) -> &[Side] {
        &self.sides
    }

    pub fn sides_mut(&mut self) -> &mut [Side] {
        &mut self.sides
    }

    /// The middle of a column along her, ship space.
    pub fn x(&self, column: usize) -> f64 {
        self.aft + ((column as f64 + 0.5) * hull::COLUMN)
    }

    /// The row a height up her side is in, as far as -1 under her keel and `rows` over her sheer.
    pub(crate) fn row_of(&self, y: f64) -> i32 {
        ((y - self.bottom) / hull::ROW)
            .floor()
            .clamp(-1.0, self.rows as f64) as i32
    }

    /// The match at a tick: a share of her columns looked at again, each patch the sea is within
    /// REACH of wet, the rest drying.
    pub fn step(&mut self, tick: i32) {
        if self.sides.is_empty() {
            return;
        }

        let pose = self.schedule.pose_at(tick);
        let looked = usize::max(
            hull::COLUMNS_PER_TICK,
            self.columns.div_ceil(hull::ROUND as usize),
        );
        for _ in 0..looked.min(self.columns) {
            let column = self.next;
            self.next = (self.next + 1) % self.columns;
            for side in 0..self.sides.len() {
                self.look(side, column, &pose, tick);
            }
        }
    }

    fn look(&mut self, side: usize, column: usize, pose: &Arc<ShipPose>, tick: i32) {
        // The sea's face where it meets her side at this column, in the space of the piece of
        // her the column is on, and its lap over it.
        let at = Vec3::new(self.x(column), 0.0, self.sides[side].out[column]);
        let on = piece_pose(&self.schedule, pose, at);
        let sea = i32::min(
            self.rows as i32 - 1,
            self.row_of(on.height_of(0.0, at) + hull::REACH),
        );
        let rows = self.rows;
        let side = &mut self.sides[side];
        let was = side.sea[column];
        let first = column * rows;

        // What the sea has drawn down off was last wet now.
        for row in (sea + 1)..=was {
            side.wet_at[first + row as usize] = tick;
        }

        side.sea[column] = sea;
        side.highest[column] = i32::max(side.highest[column], sea);
        for row in 0..=side.highest[column] {
            let index = first + row as usize;
            let level = if row <= sea {
                hull::LEVELS as u8
            } else {
                hull::level(side.wet_at[index], tick)
            };
            if level != side.shown[index] {
                side.shown[index] = level;
                side.changed = true;
            }
        }
    }

    /// Her plating dry again: a replay sought.
    pub fn clear(&mut self) {
        for side in &mut self.sides {
            side.sea.fill(-1);
            side.highest.fill(-1);
            side.wet_at.fill(-1);
            side.shown.fill(0);
            side.changed = true;
        }
    }

    /// A side's picture (WetHull): `columns` wide and `rows` high, row by row from her keel, its
    /// u running along the decal's width — from her stern on her starboard side, from her bow on
    /// her port side —, each pixel the alpha of WET's colour; and whether any of it is wet.
    pub fn hull_pixels(&self, side: &Side) -> (Vec<u8>, bool) {
        let mut pixels = vec![0u8; self.columns * self.rows];
        let mut any = false;
        for column in 0..self.columns {
            let across = if side.way > 0 {
                column
            } else {
                self.columns - 1 - column
            };
            for row in 0..self.rows {
                let level = side.shown[(column * self.rows) + row];
                any |= level != 0;
                pixels[(row * self.columns) + across] = (255.0 * hull::WET_SHARE * level as f32
                    / hull::LEVELS as f32)
                    .round_ties_even()
                    as u8;
            }
        }

        (pixels, any)
    }
}

/// Her open decks' wetness.
pub mod deck {
    /// The side of a patch, in metres.
    pub const CELL: f64 = 0.5;

    /// How far over the sea the sea still wets a patch, in metres.
    pub const REACH: f64 = 0.3;

    pub const DRY_SECONDS: f64 = 30.0;

    /// The steps wetness is told in.
    pub const LEVELS: i32 = 15;

    /// How many of her decks are looked at a tick, at least.
    pub(crate) const DECKS_PER_TICK: usize = 8;

    /// A soaked deck (WetDecks): the colour it goes toward, how far, and how smooth it shines;
    /// how deep the decal reaches.
    pub const SOAKED: [f32; 3] = [0.07, 0.055, 0.04];
    pub(crate) const SOAKED_SHARE: f32 = 0.55;
    pub const SOAKED_SMOOTHNESS: f32 = 0.82;
    pub const DEPTH: f32 = 0.3;

    /// How wet a patch last wet at one tick is at another.
    pub fn level(wet_at: i32, tick: i32) -> u8 {
        super::level(wet_at, tick, DRY_SECONDS, LEVELS)
    }
}

/// One deck tracked: its platform (by index), its grid along and across, and per patch the tick
/// it was last wet (-1 never) and how wet it shows.
#[derive(Clone, Debug)]
pub struct Deck {
    pub platform: usize,
    pub along: usize,
    pub across: usize,
    pub wet_at: Vec<i32>,
    pub shown: Vec<u8>,
    pub changed: bool,
}

/// The middle of a patch of a deck, ship space: along her by i, across her by j.
pub fn patch(platform: &ShipPlatform, along: usize, across: usize, i: usize, j: usize) -> Vec3 {
    let area = platform.area;
    Vec3::new(
        area.position.x + (area.size.x * (i as f64 + 0.5) / along as f64),
        platform.height,
        area.position.y + (area.size.y * (j as f64 + 0.5) / across as f64),
    )
}

/// Her open decks' wetness.
pub struct DeckWetness {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    decks: Vec<Deck>,
    next: usize,
}

impl DeckWetness {
    pub fn new(layout: Arc<ShipLayout>, schedule: Arc<SinkSchedule>) -> DeckWetness {
        let cells = layout.structure.clone().map(CellMap::new);
        let mut decks = Vec::new();
        for (index, platform) in layout.platforms.iter().enumerate() {
            let area = platform.area;
            let along = usize::max(1, (area.size.x / deck::CELL).ceil() as usize);
            let across = usize::max(1, (area.size.y / deck::CELL).ceil() as usize);
            let open = (0..along).any(|i| {
                (0..across).any(|j| {
                    let over = patch(platform, along, across, i, j) + Vec3::new(0.0, 0.5, 0.0);
                    !crate::cover::covered(cells.as_ref(), over)
                })
            });
            if !open {
                continue;
            }

            decks.push(Deck {
                platform: index,
                along,
                across,
                wet_at: vec![-1; along * across],
                shown: vec![0; along * across],
                changed: false,
            });
        }

        DeckWetness {
            layout,
            schedule,
            decks,
            next: 0,
        }
    }

    pub fn decks(&self) -> &[Deck] {
        &self.decks
    }

    pub fn decks_mut(&mut self) -> &mut [Deck] {
        &mut self.decks
    }

    /// The match at a tick: some of her decks looked at again, a patch the sea is within REACH of
    /// soaked; every deck's picture brought to the tick.
    pub fn step(&mut self, tick: i32) {
        let pose = self.schedule.pose_at(tick);
        if self.decks.is_empty() {
            return;
        }

        let count = self.decks.len();
        let looked = usize::max(deck::DECKS_PER_TICK, count.div_ceil(10));
        for _ in 0..looked.min(count) {
            let index = self.next;
            self.next = (self.next + 1) % count;
            let deck = &mut self.decks[index];
            let platform = &self.layout.platforms[deck.platform];
            if pose.collapsed.contains(&platform.name) {
                continue;
            }

            for i in 0..deck.along {
                // A row of patches lies across her, all on the piece its x is along.
                let on = piece_pose(
                    &self.schedule,
                    &pose,
                    patch(platform, deck.along, deck.across, i, 0),
                );
                for j in 0..deck.across {
                    let at = patch(platform, deck.along, deck.across, i, j);
                    if on.world_height(at) <= deck::REACH {
                        deck.wet_at[(i * deck.across) + j] = tick;
                    }
                }
            }
        }

        for deck in &mut self.decks {
            for index in 0..deck.wet_at.len() {
                // A patch wet this very tick is soaked.
                let wet_at = deck.wet_at[index];
                let level = if wet_at == tick {
                    deck::LEVELS as u8
                } else {
                    deck::level(wet_at, tick)
                };
                if level != deck.shown[index] {
                    deck.shown[index] = level;
                    deck.changed = true;
                }
            }
        }
    }

    /// Every deck dry again: a replay sought.
    pub fn clear(&mut self) {
        for deck in &mut self.decks {
            deck.wet_at.fill(-1);
            deck.shown.fill(0);
            deck.changed = true;
        }
    }

    /// A deck's picture (WetDecks): `across` wide, `along` high, each pixel the alpha of SOAKED's
    /// colour; and whether any of it is wet.
    pub fn deck_pixels(deck: &Deck) -> (Vec<u8>, bool) {
        let mut any = false;
        let pixels = deck
            .shown
            .iter()
            .map(|&level| {
                any |= level != 0;
                (255.0 * deck::SOAKED_SHARE * level as f32 / deck::LEVELS as f32).round_ties_even()
                    as u8
            })
            .collect();
        (pixels, any)
    }
}
