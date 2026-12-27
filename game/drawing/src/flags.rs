//! Her ensign, house flag, signals, bunting and washing: where each hangs, and how it waves.

use crate::axes;
use crate::deck_life::{self, Pole, Poles, MAST_TALL, STAFF_TALL, YARD_HALF, YARD_UP};
use crate::flag_pictures::{Picture, GARMENTS, PENNANTS, SIGNALS};
use crate::maths::fnv1a;
use crate::mesh_builder::DrawVertex;
use crate::rig_fittings::{self, Line};
use crate::sail_rig;
use crate::ship_looks::{self, Trade};
use glam::{Quat, Vec2 as GVec2, Vec3 as GVec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// By its hoist: it streams on the wind.
    Staff,
    /// By its head: it hangs, and the wind lifts it so many degrees.
    Line(f32),
}

/// In her ship space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloth {
    /// The edge it is held by, its head first; along a line, its left first.
    pub edge: [GVec3; 2],
    /// Metres from that edge to its free one.
    pub reach: f32,
    pub picture: Picture,
    pub hold: Hold,
    /// Radians, so no two wave together.
    pub phase: f32,
    /// How far along her what holds it stands, a line's both ends.
    pub held: [f32; 2],
}

pub const BUNTING: &str = "bunting";
pub const WASHING: &str = "washing";

/// Hoists' heights, metres, on a ship whose staffs are the model's size.
pub(crate) const ENSIGN: f32 = 0.95;
/// A tug's or a trawler's: a larger one's shadow hid the end of the name on her low stern.
pub(crate) const SMALL_ENSIGN: f32 = 0.5;
pub(crate) const HOUSE: f32 = 0.8;
pub(crate) const SIGNAL: f32 = 0.5;
pub(crate) const SIGNALS_UP: usize = 3;
pub(crate) const BUNTING_WIDE: f64 = 0.46;
pub(crate) const BUNTING_PITCH: f64 = 0.68;
pub(crate) const GARMENT: f64 = 0.74;
pub(crate) const GARMENT_PITCH: f64 = 0.9;
pub(crate) const WASHED: usize = 8;

const LINE_THICK: f64 = 0.012;
const BUNTING_SAG: f64 = 0.03;
const WASHING_SAG: f64 = 0.035;
/// How near and how far a spar the washing is strung to stands.
const STRUNG: std::ops::Range<f64> = 4.5..18.0;

/// Her funnels and masts, from her bow aft.
fn spars(layout: &ShipLayout) -> Vec<&ShipBlocker> {
    let mut spars: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|b| {
            b.shape == BlockerShape::Cylinder
                && (sail_rig::is_mast(layout, b) || sail_rig::is_funnel(layout, b))
        })
        .collect();
    spars.sort_by(|a, b| b.centre.x.total_cmp(&a.centre.x));
    spars
}

/// None of her stands in the way of a line, nor of what hangs `drop` under it.
fn clear(layout: &ShipLayout, line: &Line, drop: f64) -> bool {
    let steps = ((line.from.distance_to(line.to) / 0.25).ceil() as i32).max(2);
    (1..steps)
        .map(|step| step as f64 / steps as f64)
        .filter(|share| (0.04..0.96).contains(share))
        .all(|share| {
            let at = line.at(share);
            let plan = Vec2::new(at.x, at.z);
            let blocked = layout.blockers.iter().any(|b| {
                b.bottom < at.y
                    && b.top > at.y - drop
                    && match b.shape {
                        BlockerShape::Cylinder => b.centre.distance_to(plan) < b.radius + 0.1,
                        _ => b.area.has_point(plan),
                    }
            });
            let decked = layout
                .platforms
                .iter()
                .any(|p| p.height > at.y - drop && p.height < at.y && p.area.has_point(plan));
            !blocked && !decked
        })
}

/// Her strings of bunting, or her washing line.
pub fn lines<'a>(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Line<'a>> {
    match ship_looks::of(&layout.resource_name).trade {
        Trade::Excursion => dressed_overall(layout, &deck_life::poles(layout, indoors)),
        Trade::Sail | Trade::Fishing => washing(layout).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn line<'a>(from: Vec3, to: Vec3, kind: &'static str, slack: f64) -> Line<'a> {
    Line {
        kind,
        sag: rig_fittings::hang(from, to, slack),
        ..Line::new(from, to, LINE_THICK, rig_fittings::ROPE)
    }
}

/// From her jack over every truck and funnel to her ensign staff.
fn dressed_overall<'a>(layout: &ShipLayout, poles: &Poles) -> Vec<Line<'a>> {
    // Where the string comes to each from ahead, and where it goes on from.
    let mut stops: Vec<(Vec3, Vec3)> = Vec::new();
    let mut pole = |pole: &Option<Pole>, up: f64| {
        if let Some(pole) = pole {
            let at = axes::to_sim(pole.at(up));
            stops.push((at, at));
        }
    };
    pole(&poles.jack, STAFF_TALL - 0.1);
    pole(&poles.signal, MAST_TALL - 0.1);
    // Under the ensign's foot, so the two never foul.
    pole(&poles.ensign, STAFF_TALL - 0.35 - ENSIGN as f64);
    for spar in spars(layout) {
        let masted = sail_rig::is_mast(layout, spar);
        let up = spar.top - if masted { 0.2 } else { 0.45 };
        let at = |side: f64| Vec3::new(spar.centre.x + side * spar.radius, up, spar.centre.y);
        stops.push((at(1.0), at(-1.0)));
    }
    stops.sort_by(|a, b| b.0.x.total_cmp(&a.0.x));
    stops
        .windows(2)
        .map(|pair| line(pair[0].1, pair[1].0, BUNTING, BUNTING_SAG))
        .filter(|line| clear(layout, line, 0.1))
        .collect()
}

/// From a house's roof to the nearest spar with nothing between.
fn washing<'a>(layout: &ShipLayout) -> Option<Line<'a>> {
    let mut found: Option<(f64, Line)> = None;
    for room in layout.rooms.iter().filter(|r| r.floor_height > -0.1) {
        let Some(top) = deck_life::walls_top(layout, room) else {
            continue;
        };
        let middle = room.area.get_center();
        for spar in spars(layout).into_iter().filter(|s| s.top > top + 1.0) {
            let toward = (spar.centre.x - middle.x).signum();
            let end = if toward > 0.0 {
                room.area.end().x
            } else {
                room.area.position.x
            };
            let from = Vec3::new(end + toward * 0.05, top + 0.12, middle.y);
            let at_spar = spar.centre.x - toward * spar.radius;
            let to = Vec3::new(at_spar, top + 0.55, spar.centre.y);
            let long = (to.x - from.x) * toward;
            if !STRUNG.contains(&long) || found.as_ref().is_some_and(|(best, _)| *best <= long) {
                continue;
            }
            let line = line(from, to, WASHING, WASHING_SAG);
            if clear(layout, &line, GARMENT + 0.1) {
                found = Some((long, line));
            }
        }
    }
    found.map(|(_, line)| line)
}

fn house(layout: &ShipLayout, trade: Trade) -> Picture {
    match trade {
        Trade::Liner => Picture::WhiteStar,
        Trade::Harbour => Picture::House(4),
        Trade::Fishing => Picture::House(3),
        Trade::Sail => Picture::House(2),
        Trade::Cargo => Picture::House(1),
        _ if layout.resource_name == "steamer" => Picture::House(0),
        _ => Picture::House(2),
    }
}

/// Every cloth she flies, none on a ship of no trade.
pub fn cloths(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Cloth> {
    let trade = ship_looks::of(&layout.resource_name).trade;
    let mut cloths = Vec::new();
    if trade == Trade::None {
        return cloths;
    }
    let mut fly = |head: GVec3, up: GVec3, high: f32, long: f32, picture: Picture| {
        let phase = cloths.len() as f32 * 2.4;
        cloths.push(Cloth {
            edge: [head, head - up * high],
            reach: high * long,
            picture,
            hold: Hold::Staff,
            phase,
            held: [head.x; 2],
        });
    };
    let poles = deck_life::poles(layout, indoors);
    let size = poles.ensign.map_or(1.0, |pole| pole.size);
    if let Some(pole) = poles.ensign {
        let picture = match trade {
            // Her master was of the Naval Reserve.
            Trade::Liner => Picture::BlueEnsign,
            _ => Picture::RedEnsign,
        };
        let high = match trade {
            Trade::Harbour | Trade::Fishing => SMALL_ENSIGN,
            _ => ENSIGN * size,
        };
        let head = pole.at(STAFF_TALL - 0.15);
        fly(head, pole.up, high, 2.0, picture);
    }
    let masts = sail_rig::masts(layout);
    // Aft to fore: her house's on her main, on a liner's fore the land she is bound for's.
    let main = usize::from(masts.len() > 2);
    for (index, mast) in masts.iter().enumerate() {
        let head = crate::spars::mast(layout, mast).map_or(
            axes::point_of(mast.centre.x - mast.radius, mast.top - 0.12, mast.centre.y),
            |drawn| {
                let at = drawn.axis.at(drawn.truck - 0.12);
                axes::point_of(at.x - drawn.thick(at.y) * 0.5, at.y, at.z)
            },
        );
        if index == main {
            let long = if trade == Trade::Liner { 1.8 } else { 1.4 };
            fly(head, GVec3::Y, HOUSE * size, long, house(layout, trade));
        } else if trade == Trade::Liner {
            fly(head, GVec3::Y, HOUSE * size, 1.9, Picture::Stars);
        }
    }
    if let Some(pole) = poles.signal {
        let head = pole.at(MAST_TALL - 0.1);
        fly(head, GVec3::Y, HOUSE * 0.8, 1.4, house(layout, trade));
        let yard = pole.at(YARD_UP - 0.08) + axes::STARBOARD * (0.8 * YARD_HALF as f32);
        let name = fnv1a(&[layout.rooms.len() as u64, layout.blockers.len() as u64]);
        for hoisted in 0..SIGNALS_UP {
            let head = yard - GVec3::Y * (hoisted as f32 * (SIGNAL + 0.06));
            let letter = (name >> (4 * hoisted)) as u8 % SIGNALS;
            fly(head, GVec3::Y, SIGNAL, 1.2, Picture::Signal(letter));
        }
    }
    for line in lines(layout, indoors) {
        strung(&line, &mut cloths);
    }
    cloths
}

/// Its cloths along a line, as it hangs.
fn strung(line: &Line, cloths: &mut Vec<Cloth>) {
    let washing = line.kind == WASHING;
    let length = line.from.distance_to(line.to);
    let (wide, pitch, ends) = if washing {
        (GARMENT, GARMENT_PITCH, 0.5)
    } else {
        (BUNTING_WIDE, BUNTING_PITCH, 0.7)
    };
    let mut count = ((length - 2.0 * ends) / pitch).floor().max(0.0) as usize;
    if washing {
        count = count.min(WASHED);
    }
    let first = 0.5 * (length - (count.max(1) - 1) as f64 * pitch);
    for index in 0..count {
        let middle = first + index as f64 * pitch;
        let along = |at: f64| axes::point(line.at(at / length));
        let roll = fnv1a(&[index as u64, (length * 100.0) as u64]);
        let of = |count: u8| (roll % count as u32) as u8;
        let (picture, reach, lift) = if washing {
            (Picture::Garment(of(GARMENTS)), GARMENT as f32 * 1.08, 24.0)
        } else if index % 3 == 2 {
            (Picture::Pennant(of(PENNANTS)), 0.5, 42.0)
        } else {
            (Picture::Signal(of(SIGNALS)), 0.42, 38.0)
        };
        cloths.push(Cloth {
            edge: [along(middle - wide * 0.5), along(middle + wide * 0.5)],
            reach,
            picture,
            hold: Hold::Line(lift),
            phase: (roll % 628) as f32 * 0.01,
            held: [line.from.x as f32, line.to.x as f32],
        });
    }
}

/// Metres a second a wave runs down a cloth, and its length as a share of the cloth's.
const WAVE_SPEED: f32 = 3.4;
const WAVE_LONG: f32 = 0.62;
/// Radians a wave turns a streaming cloth at its free end, and a hanging one.
const STREAMS: f32 = 0.62;
const HANGS: f32 = 0.2;
/// Degrees a streaming cloth droops, and how much more as the wind drops.
const DROOP: f32 = 13.0;
const LULL: f32 = 16.0;

/// The cloth of a frame, in the world, each seen from both its sides.
#[derive(Clone, Debug, Default)]
pub struct Weave {
    pub vertices: Vec<DrawVertex>,
    pub triangles: Vec<u32>,
    line: Vec<GVec3>,
}

/// In [-1, 1], a slow gust the same for all of her.
fn gust(seconds: f32) -> f32 {
    0.6 * (seconds * 0.43).sin() + 0.4 * (seconds * 1.07 + 1.3).sin()
}

impl Weave {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.triangles.clear();
    }

    /// `edge` in the world, its ends where her pieces hold them; `wind` level and unit.
    pub fn add(&mut self, cloth: &Cloth, edge: [GVec3; 2], wind: GVec3, seconds: f32) {
        let held = edge[1] - edge[0];
        let axis = held.normalize_or(GVec3::NEG_Y);
        let (columns, rows) = match cloth.hold {
            Hold::Staff => (12usize, 5usize),
            Hold::Line(_) => (5, 3),
        };
        let gust = gust(seconds);
        let (way, bends) = match cloth.hold {
            Hold::Staff => {
                let droop = (DROOP + LULL * (0.5 - 0.5 * gust)).to_radians();
                (wind * droop.cos() - GVec3::Y * droop.sin(), STREAMS)
            }
            Hold::Line(lift) => {
                let off = wind - axis * wind.dot(axis);
                let lift = (lift * (1.0 + 0.35 * gust)).to_radians();
                (off * lift.sin() - GVec3::Y * lift.cos(), HANGS)
            }
        };
        let way = way.normalize_or(GVec3::NEG_Y);
        let wave = std::f32::consts::TAU / (WAVE_LONG * cloth.reach.max(0.5));
        let beat = wave * WAVE_SPEED;
        let step = cloth.reach / columns as f32;

        // Walked out from its held edge, so a cloth keeps its length however it bends.
        self.line.clear();
        for row in 0..=rows {
            let down = row as f32 / rows as f32;
            let mut at = edge[0] + held * down;
            self.line.push(at);
            for column in 1..=columns {
                let out = (column as f32 - 0.5) / columns as f32;
                let along = wave * out * cloth.reach - beat * seconds + cloth.phase;
                let turn = bends
                    * out.sqrt()
                    * ((along + 0.8 * down).sin()
                        + 0.35 * (1.9 * along - 1.1 * down + cloth.phase).sin());
                at += Quat::from_axis_angle(axis, turn) * way * step;
                self.line.push(at);
            }
        }
        self.sides(cloth, columns, rows);
    }

    fn sides(&mut self, cloth: &Cloth, columns: usize, rows: usize) {
        let wide = columns + 1;
        let at = |row: usize, column: usize| self.line[row * wide + column];
        for side in [1.0f32, -1.0] {
            let first = self.vertices.len() as u32;
            for row in 0..=rows {
                for column in 0..=columns {
                    let out = at(row, (column + 1).min(columns)) - at(row, column.max(1) - 1);
                    let down = at((row + 1).min(rows), column) - at(row.max(1) - 1, column);
                    let normal = (out.cross(down) * side).normalize_or(GVec3::Y);
                    let (u, v) = (column as f32 / columns as f32, row as f32 / rows as f32);
                    // A streaming cloth's picture runs out along its fly, a hanging one's down it.
                    let on = match cloth.hold {
                        Hold::Staff => GVec2::new(u, v),
                        Hold::Line(_) => GVec2::new(v, u),
                    };
                    self.vertices.push(DrawVertex {
                        pos: at(row, column).to_array(),
                        normal: normal.to_array(),
                        tangent: out.normalize_or(GVec3::X).extend(side).to_array(),
                        uv: cloth.picture.uv(on).to_array(),
                        uv1: [0, 0],
                    });
                }
            }
            for row in 0..rows as u32 {
                for column in 0..columns as u32 {
                    let a = first + row * wide as u32 + column;
                    let (b, c, d) = (a + 1, a + wide as u32, a + wide as u32 + 1);
                    self.triangles.extend(if side > 0.0 {
                        [a, b, d, a, d, c]
                    } else {
                        [a, d, b, a, c, d]
                    });
                }
            }
        }
    }
}

/// Level and unit: the smoke's, so all that blows about her blows one way.
pub fn wind() -> GVec3 {
    let wind = crate::sprites::wind();
    GVec3::new(wind.x, 0.0, wind.z).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensign() -> Cloth {
        Cloth {
            edge: [GVec3::new(0.0, 5.0, 0.0), GVec3::new(0.0, 4.0, 0.0)],
            reach: 2.0,
            picture: Picture::RedEnsign,
            hold: Hold::Staff,
            phase: 0.3,
            held: [0.0; 2],
        }
    }

    #[test]
    fn a_flag_keeps_its_length_and_streams_down_the_wind() {
        let cloth = ensign();
        for tenth in 0..80 {
            let mut weave = Weave::default();
            weave.add(&cloth, cloth.edge, GVec3::NEG_X, tenth as f32 * 0.1);
            let off = weave.line[12] - cloth.edge[0];
            assert!(off.length() <= 2.0 + 1e-3);
            assert!(off.x < -1.2, "it streams: {off:?}");
            assert!(off.y < 0.0, "it droops: {off:?}");
            let run: f32 = (0..12)
                .map(|k| weave.line[k].distance(weave.line[k + 1]))
                .sum();
            assert!((run - 2.0).abs() < 1e-3, "{run}");
        }
    }

    #[test]
    fn every_triangle_faces_as_its_corners_do() {
        let mut weave = Weave::default();
        let cloth = ensign();
        weave.add(&cloth, cloth.edge, wind(), 1.7);
        let hung = Cloth {
            edge: [GVec3::ZERO, GVec3::X],
            hold: Hold::Line(30.0),
            ..cloth
        };
        weave.add(&hung, hung.edge, wind(), 1.7);
        for t in weave.triangles.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| weave.vertices[t[k] as usize]);
            let at = |v: DrawVertex| GVec3::from(v.pos);
            let face = (at(b) - at(a)).cross(at(c) - at(a));
            assert!(face.dot(GVec3::from(a.normal)) > 0.0);
        }
    }

    #[test]
    fn a_hung_cloth_is_held_by_its_head() {
        let cloth = Cloth {
            edge: [GVec3::ZERO, GVec3::X * 0.5],
            reach: 0.5,
            hold: Hold::Line(30.0),
            ..ensign()
        };
        let mut weave = Weave::default();
        weave.add(&cloth, cloth.edge, GVec3::Z, 0.4);
        assert_eq!(weave.line[0], GVec3::ZERO);
        let free = weave.line[5];
        assert!(free.y < -0.3 && free.z > 0.0, "{free:?}");
    }
}
