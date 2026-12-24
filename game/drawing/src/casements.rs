//! Her halls' windows seen from inside, each drawn once before the lights of her side it covers.

use crate::axes;
use crate::fittings::{cross, stand_scaled, Coats, Fittings, Pane as Daylit};
use crate::furnishing;
use crate::paint::Finish;
use crate::port_fittings::{self, PROUD, WINDOW_BROKEN};
use crate::public_fittings::{self, Style};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_lining::DADO_HEIGHT;
use crate::room_walls::{RoomWalls, Wall, OUTWARD};
use crate::wall_dresser::Pane;
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::ShipOpening;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What a hall's windows are hung with (tools/models/salons.py).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Square,
    /// Square, between curtains.
    Curtained,
    Arched,
    /// Arched, of leaded glass, over ports set one above the other.
    Leaded,
    /// Arched, of stained glass, nothing seen through it.
    Stained,
}

pub const CASEMENT: &str = "casement";
pub const CURTAINS: &str = "casement_curtains";
pub const ARCHED: &str = "arched_casement";
pub const LEADED: &str = "leaded_casement";
/// Each picture in stained glass, the next window's not its neighbour's.
pub const STAINED: [&str; 2] = ["stained_casement", "stained_landfall"];
const PARTS: [&str; 6] = [CASEMENT, CURTAINS, ARCHED, LEADED, STAINED[0], STAINED[1]];

/// Metres as made: all of it either side of its pivot, under it and over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub half: f64,
    pub under: f64,
    pub over: f64,
}

pub const SQUARE_REACH: Reach = Reach {
    half: 0.515,
    under: 0.805,
    over: 0.865,
};
pub const CURTAINED_REACH: Reach = Reach {
    half: 0.56,
    ..SQUARE_REACH
};
pub const ARCHED_REACH: Reach = Reach {
    half: 0.515,
    under: 0.78,
    over: 0.95,
};

/// Its glass: how wide, how far under the pivot, and how high all of it is.
const GLASS_WIDE: f64 = 0.80;
const GLASS_UNDER: f64 = 0.68;
const SQUARE_GLASS: f64 = 1.36;
const ARCHED_GLASS: f64 = 1.50;

impl Look {
    /// The `nth` along its wall's.
    pub fn part(self, nth: usize) -> &'static str {
        match self {
            Look::Square | Look::Curtained => CASEMENT,
            Look::Arched => ARCHED,
            Look::Leaded => LEADED,
            Look::Stained => STAINED[nth % STAINED.len()],
        }
    }

    pub fn reach(self) -> Reach {
        match self {
            Look::Square => SQUARE_REACH,
            Look::Curtained => CURTAINED_REACH,
            Look::Arched | Look::Leaded | Look::Stained => ARCHED_REACH,
        }
    }

    fn glass_high(self) -> f64 {
        match self {
            Look::Square | Look::Curtained => SQUARE_GLASS,
            Look::Arched | Look::Leaded | Look::Stained => ARCHED_GLASS,
        }
    }
}

/// Of the day on it, stained glass lets this share through.
const STAINED_THROUGH: f32 = 0.45;

/// How high over the floor one stands over ports.
const LEADED_HEIGHT: f64 = 1.44;
/// In a room with a dado one is as high as goes between its rail and the deckhead.
const OVER_DADO: f64 = 0.78;
/// Bare wall kept either side of one.
const BARE: f64 = 0.02;
/// One is narrowed by eighths of its width, so that few shapes serve them all.
const EIGHTHS: i32 = 8;
/// With room for fewer, a light keeps its brass frame.
const LEAST: i32 = 4;
/// Lights no further apart along a wall are one column, behind one window.
const COLUMN: f64 = 0.25;
/// What stands lower than this before one leaves it seen.
const LOW: f64 = 1.15;
/// Off the wall's face: what stands or lies open nearer is over it.
const DEEP: f64 = 0.1;

/// One on a hall's wall, its pivot `centre` on the wall's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Casement {
    pub room: usize,
    pub side: usize,
    /// Of those hung on its wall.
    pub nth: usize,
    pub along: f64,
    pub centre: Vec3,
    pub look: Look,
    /// Shares of the width and the height it is made.
    pub wide: f64,
    pub high: f64,
}

impl Casement {
    pub fn normal(&self) -> Vec2 {
        -OUTWARD[self.side]
    }

    /// All of it, for the wall's other fittings to keep clear of.
    fn pane(&self) -> Pane {
        let reach = self.look.reach();
        let middle = (reach.over - reach.under) * 0.5 * self.high;
        Pane {
            room: self.room,
            side: self.side,
            along: self.along,
            centre: self.centre + Vec3::new(0.0, middle, 0.0),
            porthole: false,
            wide: reach.half * 2.0 * self.wide,
            high: (reach.over + reach.under) * self.high,
        }
    }

    /// Whether it stands before a light at a point of a wall's face that looks along `looks`.
    fn covers(&self, face: Vec3, looks: Vec3) -> bool {
        let normal = self.normal();
        let off = face - self.centre;
        let out = off.x * normal.x + off.z * normal.y;
        let along = off.x * normal.y - off.z * normal.x;
        normal.x * looks.x + normal.y * looks.z > 0.5
            && out.abs() < 0.3
            && along.abs() < COLUMN * 0.5
            && off.y.abs() < 1.0
    }
}

/// What a hall's windows, or its ports, stand behind; None where they keep the fleet's frames.
fn look_of(room: &ShipRoom, kind: RoomKind, porthole: bool) -> Option<Look> {
    let says = |what: Says| room_kinds::says(&room.name, what);
    let style = public_fittings::style_of(room);
    if says(Says::ThirdClass) {
        return None;
    }
    if porthole {
        let first = says(Says::FirstClass) || style == Style::Reception;
        let hall = matches!(kind, RoomKind::Dining | RoomKind::Public);
        return (first && hall).then_some(Look::Leaded);
    }
    if says(Says::Gymnasium) || says(Says::PalmCourt) {
        return Some(Look::Arched);
    }
    if says(Says::Sitting) {
        return Some(Look::Curtained);
    }
    match (kind, style) {
        (RoomKind::Staircase, _) => Some(Look::Arched),
        (RoomKind::Public, Style::Lounge | Style::Reading | Style::Restaurant) => {
            Some(Look::Curtained)
        }
        (RoomKind::Public, Style::Smoking) if says(Says::FirstClass) => Some(Look::Stained),
        (RoomKind::Public, Style::Saloon | Style::Third) => None,
        (RoomKind::Public, _) => Some(Look::Square),
        _ => None,
    }
}

/// What the open air sees of a hall's window, as her builders' profile draws each room's.
fn outer_of(room: &ShipRoom, look: Look) -> Option<&'static str> {
    match (look, public_fittings::style_of(room)) {
        (Look::Arched, _) | (_, Style::Reading) => Some(port_fittings::ARCH),
        (Look::Stained, _) | (Look::Curtained, Style::Lounge) => Some(port_fittings::TALL),
        _ => None,
    }
}

/// Her halls' lights by column along a wall, the look they stand behind with each.
fn columns(
    layout: &ShipLayout,
    kinds: &[RoomKind],
    lights: Vec<Pane>,
) -> (Vec<Pane>, Vec<(Look, Vec<Pane>)>) {
    let (mut plain, mut halls) = (Vec::new(), Vec::new());
    for light in lights {
        let room = &layout.rooms[light.room];
        match look_of(room, kinds[light.room], light.porthole) {
            Some(look) => halls.push((look, light)),
            None => plain.push(light),
        }
    }
    halls.sort_by(|(_, a), (_, b)| {
        let wall = (a.room, a.side).cmp(&(b.room, b.side));
        wall.then(a.along.total_cmp(&b.along))
    });
    let mut columns: Vec<(Look, Vec<Pane>)> = Vec::new();
    for (look, light) in halls {
        match columns.last_mut() {
            Some((of, column))
                if *of == look
                    && (column[0].room, column[0].side) == (light.room, light.side)
                    && light.along - column[0].along < COLUMN =>
            {
                column.push(light);
            }
            _ => columns.push((look, vec![light])),
        }
    }
    (plain, columns)
}

/// The windows her halls' lights stand behind, and all the wall's fittings keep clear of.
pub(crate) fn hang(
    layout: &ShipLayout,
    walls: &mut RoomWalls,
    lights: Vec<Pane>,
) -> (Vec<Pane>, Vec<Casement>) {
    let kinds = walls.kinds().to_vec();
    let (mut panes, columns) = columns(layout, &kinds, lights);
    let middle = |column: &[Pane]| {
        let sum: f64 = column.iter().map(|light| light.along).sum();
        sum / column.len() as f64
    };
    let mut hung: Vec<Casement> = Vec::new();
    for (at, (look, column)) in columns.iter().enumerate() {
        let (first, along) = (&column[0], middle(column));
        let beside = [at.checked_sub(1), Some(at + 1)].into_iter().flatten();
        let to_next = beside
            .filter_map(|next| columns.get(next))
            .filter(|(_, next)| (next[0].room, next[0].side) == (first.room, first.side))
            .map(|(_, next)| (middle(next) - along).abs() * 0.5)
            .fold(f64::INFINITY, f64::min);
        let runs = walls.of(first.room);
        let on = |run: &&Wall| run.side == first.side && along >= run.from && along <= run.to;
        let fitted = runs
            .iter()
            .find(on)
            .and_then(|run| fit(layout, walls, run, *look, along, to_next, column));
        match fitted {
            Some(mut casement) => {
                // A hall is several of her data's rooms of one name.
                let hall = |room: usize| &layout.rooms[room].name;
                let off = |other: &&Casement| (other.along - along).abs();
                let before = hung
                    .iter()
                    .filter(|o| o.side == first.side && hall(o.room) == hall(first.room))
                    .min_by(|a, b| off(a).total_cmp(&off(b)));
                casement.nth = before.map_or(0, |beside| beside.nth + 1);
                panes.push(casement.pane());
                hung.push(casement);
            }
            None => panes.extend(column),
        }
    }
    (panes, hung)
}

/// The window there is room for before a column of lights.
fn fit(
    layout: &ShipLayout,
    walls: &mut RoomWalls,
    run: &Wall,
    look: Look,
    along: f64,
    to_next: f64,
    column: &[Pane],
) -> Option<Casement> {
    let reach = look.reach();
    let free = to_next.min(along - run.from).min(run.to - along) - BARE;
    let most = ((free / reach.half * EIGHTHS as f64) as i32).min(EIGHTHS);
    let dado = room_kinds::says(&layout.rooms[run.room].name, Says::Gymnasium);
    let high = if dado { OVER_DADO } else { 1.0 };
    let height = if dado {
        DADO_HEIGHT + 0.04 + reach.under * high
    } else if look == Look::Leaded {
        LEADED_HEIGHT
    } else {
        let sum: f64 = column.iter().map(|light| light.centre.y).sum();
        sum / column.len() as f64 - run.floor
    };
    let top = run.floor + height + reach.over * high;
    let wide = (LEAST..=most)
        .rev()
        .map(|eighths| f64::from(eighths) / f64::from(EIGHTHS))
        .find(|wide| {
            let half = reach.half * wide;
            let before = run.rect(along - half, along + half, 0.0, DEEP);
            walls.clear_but(before, run.floor + LOW, top, &furnishing::stands_before)
        })?;
    Some(Casement {
        room: run.room,
        side: run.side,
        nth: 0,
        along,
        centre: run.at(along, height, 0.0),
        look,
        wide,
        high,
    })
}

/// What a window hung in a hall stands before.
#[derive(Default)]
struct Behind {
    glazed: Option<Finish>,
    /// Of its lights' glass, where the day shines through it.
    area: f64,
    lights: Vec<ShipOpening>,
}

/// Her halls' windows as `port_fittings` comes to the lights behind each.
pub(crate) struct Hung {
    casements: Vec<Casement>,
    behind: BTreeMap<usize, Behind>,
}

impl Hung {
    /// None hung where a door's leaf lies open over one, or the kit lacks them.
    pub(crate) fn of(fittings: &Fittings) -> Hung {
        let mut casements = Vec::new();
        if PARTS.iter().all(|part| fittings.kit().has(part)) {
            let survey = Arc::clone(fittings.survey());
            let indoors = fittings.indoors();
            let indoors = indoors.as_ref().map(|i| &**i as &dyn Fn(GVec3) -> bool);
            casements.extend_from_slice(survey.casements(indoors));
        }
        casements.retain(|each| {
            let half = each.look.reach().half * each.wide;
            let (normal, face) = (each.normal(), Vec2::new(each.centre.x, each.centre.z));
            let across = Vec2::new(normal.y, -normal.x);
            let corner = face - across * half;
            let area = sim::rect2::Rect2::new(corner, Vec2::ZERO)
                .expand(face + across * half + normal * DEEP);
            !fittings
                .leaves()
                .iter()
                .zip(fittings.leaves_at())
                .any(|(leaf, &sill)| {
                    each.centre.y > sill
                        && each.centre.y < sill + crate::door_fittings::TALLEST
                        && leaf.intersects(area, false)
                })
        });
        Hung {
            casements,
            behind: BTreeMap::new(),
        }
    }

    /// Whether a light at a point of a wall's face is behind one, which then shows its day.
    pub(crate) fn takes(
        &mut self,
        light: &ShipOpening,
        face: Vec3,
        looks: Vec3,
        glazed: Option<Finish>,
    ) -> bool {
        let covering = |each: &Casement| each.covers(face, looks);
        let Some(at) = self.casements.iter().position(covering) else {
            return false;
        };
        let behind = self.behind.entry(at).or_default();
        behind.glazed = behind.glazed.or(glazed);
        if glazed.is_some() {
            behind.area += light.size.x.max(light.size.z) * light.size.y;
        }
        if !behind.lights.iter().any(|other| other.name == light.name) {
            behind.lights.push(light.clone());
        }
        true
    }

    /// What stands outside before a light one hangs behind, by a point of the wall's inner face.
    pub(crate) fn outer(
        &self,
        layout: &ShipLayout,
        face: Vec3,
        looks: Vec3,
    ) -> Option<&'static str> {
        let each = self
            .casements
            .iter()
            .find(|each| each.covers(face, looks))?;
        outer_of(&layout.rooms[each.room], each.look)
    }

    pub(crate) fn draw(self, fittings: &mut Fittings) {
        for (at, behind) in self.behind {
            draw(fittings, &self.casements[at], &behind);
        }
    }
}

fn draw(fittings: &mut Fittings, casement: &Casement, behind: &Behind) {
    let normal = casement.normal();
    let outward = axes::point_of(normal.x, 0.0, normal.y);
    let at = axes::point(casement.centre) + outward * PROUD;
    let across = cross(outward, GVec3::Y);
    let look = casement.look;
    let (wide, high) = (casement.wide as f32, casement.high as f32);
    let place = stand_scaled(at, across, outward, GVec3::Y, GVec3::new(wide, 1.0, high));
    let wood = public_fittings::wood_of(&fittings.layout().rooms[casement.room]);
    // Obscured glass, the lamps between it and the ports lit through dinner.
    let leaded = (look == Look::Leaded).then_some(Finish::Milk);
    fittings.add_coated(
        look.part(casement.nth),
        place,
        true,
        Coats {
            painted: Some(wood.unwrap_or(Finish::White)),
            glazed: behind.glazed.map(|day| leaded.unwrap_or(day)),
            ..Coats::default()
        },
    );
    if look == Look::Curtained {
        fittings.add(CURTAINS, place, true);
    }
    let wide = GLASS_WIDE as f32 * wide;
    let tall = look.glass_high() as f32 * high;
    let up = GVec3::Y * (tall * 0.5 - GLASS_UNDER as f32 * high);
    let shards = GVec3::new(wide / port_fittings::WIDE, 1.0, tall / port_fittings::HIGH);
    let shards = stand_scaled(at + up, across, outward, GVec3::Y, shards);
    for light in &behind.lights {
        port_fittings::broken(fittings, light, WINDOW_BROKEN, shards, true);
    }
    if behind.glazed.is_some() {
        // Leaded glass lets in what the ports behind it do.
        let through = match look {
            Look::Leaded => behind.area as f32 / wide,
            Look::Stained => tall * STAINED_THROUGH,
            _ => tall,
        };
        fittings.daylit.push(Daylit {
            at: at + up,
            inward: outward,
            wide,
            high: through.min(tall),
        });
    }
}
