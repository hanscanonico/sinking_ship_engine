//! Wet plating and decks, read off the schedule's pose by tick so a replay soaks alike.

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

/// Unity's `SinkingFx.Whole`.
pub fn whole(pose: &ShipPose) -> bool {
    pose.pieces.is_empty() || (pose.standing.len() == 1 && pose.standing[0] == 0)
}

/// Unity's `FxPieces.At`: the last standing piece that begins at or aft of the point.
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

/// `levels` soaked, 0 dry.
fn level(wet_at: i32, tick: i32, dry_seconds: f64, levels: i32) -> u8 {
    if wet_at < 0 {
        return 0;
    }

    let dried = (tick - wet_at) as f64 / (dry_seconds * Ticks::RATE as f64);
    (((1.0 - dried) * levels as f64).ceil() as i32).clamp(0, levels) as u8
}

/// Middle, length, and the picture's scale and bias along v (Unity's `WetDecks.Stretch`).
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

pub mod hull {
    /// A patch's length along her and height up her side, in metres.
    pub(crate) const COLUMN: f64 = 0.5;
    pub const ROW: f64 = 0.1;

    /// Metres over the sea's face its lap wets her plating.
    pub const REACH: f64 = 0.6;

    pub const DRY_SECONDS: f64 = 150.0;

    pub const LEVELS: i32 = 15;

    /// At least; each column is looked at again within ROUND ticks.
    pub(crate) const COLUMNS_PER_TICK: usize = 48;
    pub const ROUND: i32 = 10;

    /// WetHull's colour, how far toward it, and how smooth it shines.
    pub const WET: [f32; 3] = [0.004, 0.004, 0.005];
    pub(crate) const WET_SHARE: f32 = 0.6;
    pub const WET_SMOOTHNESS: f32 = 0.85;

    pub fn level(wet_at: i32, tick: i32) -> u8 {
        super::level(wet_at, tick, DRY_SECONDS, LEVELS)
    }
}

#[derive(Clone, Debug)]
pub struct Side {
    /// 1 starboard, -1 port.
    pub way: i32,
    /// Per column, her shell's breadth at her waterline as built.
    pub out: Vec<f64>,
    /// Per column, the highest row the sea is within reach of now, -1 for none.
    pub sea: Vec<i32>,
    /// Per column.
    pub highest: Vec<i32>,
    /// Per patch (column * rows + row), -1 for never.
    pub wet_at: Vec<i32>,
    /// In LEVELS.
    pub shown: Vec<u8>,
    pub changed: bool,
}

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
    /// No sides for a ship with no shell to wet.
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

    /// Starboard, then port.
    pub fn sides(&self) -> &[Side] {
        &self.sides
    }

    pub fn sides_mut(&mut self) -> &mut [Side] {
        &mut self.sides
    }

    /// The middle of a column, ship space.
    pub fn x(&self, column: usize) -> f64 {
        self.aft + ((column as f64 + 0.5) * hull::COLUMN)
    }

    /// As far as -1 under her keel and `rows` over her sheer.
    pub(crate) fn row_of(&self, y: f64) -> i32 {
        ((y - self.bottom) / hull::ROW)
            .floor()
            .clamp(-1.0, self.rows as f64) as i32
    }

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
        // In the space of the piece of her the column is on.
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

    /// A replay sought.
    pub fn clear(&mut self) {
        for side in &mut self.sides {
            side.sea.fill(-1);
            side.highest.fill(-1);
            side.wet_at.fill(-1);
            side.shown.fill(0);
            side.changed = true;
        }
    }

    /// WetHull's alpha, rows from her keel, u from her stern to starboard and her bow to port.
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

pub mod deck {
    /// Metres.
    pub const CELL: f64 = 0.5;

    /// Metres over the sea.
    pub const REACH: f64 = 0.3;

    pub const DRY_SECONDS: f64 = 30.0;

    pub const LEVELS: i32 = 15;

    /// At least.
    pub(crate) const DECKS_PER_TICK: usize = 8;

    /// WetDecks' colour, how far toward it, how smooth it shines; how deep the decal reaches.
    pub const SOAKED: [f32; 3] = [0.07, 0.055, 0.04];
    pub(crate) const SOAKED_SHARE: f32 = 0.55;
    pub const SOAKED_SMOOTHNESS: f32 = 0.82;
    pub const DEPTH: f32 = 0.3;

    pub fn level(wet_at: i32, tick: i32) -> u8 {
        super::level(wet_at, tick, DRY_SECONDS, LEVELS)
    }
}

#[derive(Clone, Debug)]
pub struct Deck {
    pub platform: usize,
    pub along: usize,
    pub across: usize,
    /// Per patch, -1 for never.
    pub wet_at: Vec<i32>,
    pub shown: Vec<u8>,
    pub changed: bool,
}

/// Ship space: along her by i, across her by j.
pub fn patch(platform: &ShipPlatform, along: usize, across: usize, i: usize, j: usize) -> Vec3 {
    let area = platform.area;
    Vec3::new(
        area.position.x + (area.size.x * (i as f64 + 0.5) / along as f64),
        platform.height,
        area.position.y + (area.size.y * (j as f64 + 0.5) / across as f64),
    )
}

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

    /// A replay sought.
    pub fn clear(&mut self) {
        for deck in &mut self.decks {
            deck.wet_at.fill(-1);
            deck.shown.fill(0);
            deck.changed = true;
        }
    }

    /// WetDecks' alpha, `across` wide and `along` high; and whether any of it is wet.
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
