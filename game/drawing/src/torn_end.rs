//! What hangs out of her where she parted: bent plate, beams' stubs, broken boards (ADR 0468).

use crate::maths::Draws;
use crate::mesh_builder::{DrawVertex, MeshBuilder};
use crate::ShipPaint;
use glam::{Vec2, Vec3};

/// Metres: how near a face's edge lies to the cut to be torn there.
const NEAR: f32 = 0.02;
/// Metres short of the cut that a screen or a deck's last slab may end.
const SHY: f32 = 1.1;
/// Metres a leaf begins behind its lip, under the face it is torn off.
const BEHIND: f32 = 0.12;
const THICK: f32 = 0.025;
const BOARD: f32 = 0.05;
/// Metres under a deck its torn deckhead hangs from.
const UNDER: f32 = BOARD + THICK + 0.02;
/// Metres of a leaf that bends in two steps, not four.
const SHORT: f32 = 0.6;

/// Where a piece of her ends in a cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// Along her, metres.
    pub at: f32,
    /// 1 where the piece lies aft of its cut, -1 where it lies forward of it.
    pub toward: f32,
    /// Metres her decks stop short of it (`SeaPhysics::tear`).
    pub tear: f32,
}

/// The straight edge a face is cut at.
#[derive(Clone, Copy, Debug)]
struct Lip {
    paint: usize,
    from: Vec3,
    to: Vec3,
    normal: Vec3,
    /// Of a room's face.
    inside: bool,
}

impl Lip {
    fn length(&self) -> f32 {
        self.from.distance(self.to)
    }

    fn is_floor(&self) -> bool {
        self.normal.y > 0.7
    }

    /// Whether its middle lies on the other, in one plane with it: the face goes on there.
    fn runs_into(&self, other: &Lip) -> bool {
        let middle = (self.from + self.to) * 0.5;
        let along = other.to - other.from;
        let share = (middle - other.from).dot(along) / along.length_squared();
        self.normal.dot(other.normal) > 0.99
            && (0.0..=1.0).contains(&share)
            && middle.distance(other.from + along * share) < NEAR
    }

    /// The two as one, where the other carries this one on.
    fn joined(&self, other: &Lip) -> Option<Lip> {
        let along = (self.to - self.from).normalize_or_zero();
        let alike = self.paint == other.paint
            && self.inside == other.inside
            && self.normal.dot(other.normal) > 0.999;
        let straight = along.dot((other.to - other.from).normalize_or_zero()).abs() > 0.999;
        if !alike || !straight {
            return None;
        }
        let (near, far) = match along.dot(other.to - other.from) > 0.0 {
            true => (other.from, other.to),
            false => (other.to, other.from),
        };
        if self.to.distance(near) < NEAR {
            Some(Lip { to: far, ..*self })
        } else if self.from.distance(far) < NEAR {
            Some(Lip {
                from: near,
                ..*self
            })
        } else {
            None
        }
    }
}

/// The side of a face that runs straight across her, the rest of it lying away from `toward`.
fn edge(paint: usize, face: &[DrawVertex; 3], toward: f32) -> Option<Lip> {
    let at = face.map(|corner| Vec3::from(corner.pos));
    (0..3).find_map(|k| {
        let (from, to, third) = (at[k], at[(k + 1) % 3], at[(k + 2) % 3]);
        let across = (from.x - to.x).abs() < NEAR && from.distance(to) > 2.0 * NEAR;
        let away = (from.x - third.x) * toward > 2.0 * NEAR;
        (across && away).then_some(Lip {
            paint,
            from,
            to,
            normal: face[k].normal.into(),
            inside: false,
        })
    })
}

impl Cut {
    /// Hangs out of `built` here what tore, in its paints: seen from both sides, held by nothing.
    pub fn tear(&self, built: &mut MeshBuilder) {
        let mut draws = Draws::new(self.at.to_bits() as u64 ^ (self.toward > 0.0) as u64);
        let [mut out, mut inside] = [0, 1].map(|_| MeshBuilder::new(built.paints()));
        for lip in self.lips(built) {
            // By day a room's boards would glare at who stands in it, where bare plate does not.
            let made = match lip.inside && lip.is_floor() {
                true => &mut inside,
                false => &mut out,
            };
            self.hang(made, &mut draws, &lip);
        }
        built.append(&out);
        if let Some(indoor) = built.indoor.as_deref_mut() {
            indoor.append(&inside);
        }
    }

    fn lips(&self, built: &MeshBuilder) -> Vec<Lip> {
        let far = self.at - self.toward * SHY;
        let wide = Vec3::new(0.0, 1e3, 1e3);
        let (low, high) = (self.at.min(far) - NEAR, self.at.max(far) + NEAR);
        let (low, high) = (Vec3::X * low - wide, Vec3::X * high + wide);
        let mut lips: Vec<Lip> = Vec::new();
        let indoor = built.indoor.as_deref().map(|indoor| (indoor, true));
        for (faces, inside) in std::iter::once((built, false)).chain(indoor) {
            let near = faces.near(low, high);
            let edges = |toward: f32| {
                let near = near.iter();
                near.filter_map(move |(paint, face)| edge(*paint, face, toward))
            };
            let carried_on: Vec<Lip> = edges(-self.toward).collect();
            for lip in edges(self.toward) {
                if carried_on.iter().any(|on| lip.runs_into(on)) {
                    continue;
                }
                let mut lip = Lip { inside, ..lip };
                while let Some((k, joined)) = lips
                    .iter()
                    .enumerate()
                    .find_map(|(k, other)| Some((k, lip.joined(other)?)))
                {
                    lips.swap_remove(k);
                    lip = joined;
                }
                lips.push(lip);
            }
        }
        lips.retain(|lip| self.ends(lip));
        lips
    }

    /// Whether an edge is where she was cut: at the cut or her torn deck, or a long one just short.
    fn ends(&self, lip: &Lip) -> bool {
        let short = (self.at - lip.from.x) * self.toward;
        let outer = [ShipPaint::Deck, ShipPaint::Ceiling, ShipPaint::House];
        let long = !lip.inside && painted(lip.paint, &outer) && lip.length() > 0.8;
        short.abs() < NEAR
            || (short - self.tear).abs() < NEAR
            || (long && (0.0..SHY).contains(&short))
    }

    fn hang(&self, made: &mut MeshBuilder, draws: &mut Draws, lip: &Lip) {
        let paint = match lip.inside {
            true => ShipPaint::Steel.index(),
            false => plain(lip.paint),
        };
        if lip.is_floor() {
            // Under linoleum, tile or carpet lie boards too.
            let boards = match lip.paint == ShipPaint::Deck.index() {
                true => ShipPaint::Deck,
                false => ShipPaint::Tread,
            };
            self.boards(made, draws, lip, boards.index());
        } else if lip.normal.y < -0.7 {
            self.leaves(made, draws, lip, paint, 0.9);
            self.beams(made, draws, lip);
        } else {
            let outer = [ShipPaint::Hull, ShipPaint::HullBottom, ShipPaint::House];
            let far = match painted(paint, &outer) {
                true => 2.0,
                false => 0.6,
            };
            self.leaves(made, draws, lip, paint, far);
        }
    }

    /// Plate torn off along the lip a strip at a time, each curling its own way.
    fn leaves(&self, made: &mut MeshBuilder, draws: &mut Draws, lip: &Lip, paint: usize, far: f32) {
        let (along, whole) = ((lip.to - lip.from).normalize(), lip.length());
        let mut at = 0.0;
        while at < whole - 0.05 {
            let least = if far < 0.8 { 0.7 } else { 0.35 };
            let wide = between(draws, least, least + 1.0).min(whole - at);
            let long = 0.12 + far * draws.share().powf(2.2);
            // A deckhead's hangs from under the boards over it, and never up through them.
            let (least, under) = if lip.normal.y < -0.7 {
                (0.1, UNDER)
            } else {
                (-0.35, 0.0)
            };
            let curls = between(draws, least, 1.3) * long.min(1.0);
            let foot = lip.from + along * at - Vec3::Y * under;
            self.leaf(
                made,
                draws,
                [foot, along, lip.normal],
                paint,
                [wide, long, curls],
            );
            at += wide;
        }
    }

    /// `frame`: its foot, along its lip, and the side it curls to; `size`: wide, long, how it curls.
    fn leaf(
        &self,
        made: &mut MeshBuilder,
        draws: &mut Draws,
        [foot, along, away]: [Vec3; 3],
        paint: usize,
        [wide, long, curls]: [f32; 3],
    ) {
        let out = Vec3::X * self.toward;
        let (tip, leans) = (between(draws, 0.25, 0.7), between(draws, 0.1, 0.9));
        let torn = [0; 3].map(|_| between(draws, 0.4, 1.15));
        let steps = if long < SHORT { 2 } else { 4 };
        let jags = [0; 15].map(|_| between(draws, -0.09, 0.09) * wide);
        let row = |step: usize| {
            let share = step as f32 / steps as f32;
            let half = 0.5 * wide * (1.0 - (1.0 - tip) * share.powf(1.3));
            let middle = wide * (0.5 + (leans - 0.5) * share * (1.0 - tip));
            let normal = away * (curls * share).cos() - out * (curls * share).sin();
            let corners = [0, 1, 2].map(|k| {
                let long = long * (1.0 + (torn[k] - 1.0) * share);
                let (run, aside) = bent(long, curls, share);
                let run = if step == 0 { -BEHIND } else { run };
                let across = middle + half * (k as f32 - 1.0) + jags[3 * step + k] * share;
                let place = foot + out * run + along * across + away * (0.01 + aside);
                (place, Vec2::new(run, across))
            });
            (corners, normal)
        };
        let rows: Vec<_> = (0..=steps).map(row).collect();
        for pair in rows.windows(2) {
            let ((near, near_way), (next, next_way)) = (pair[0], pair[1]);
            for k in 0..2 {
                let four = [near[k], near[k + 1], next[k + 1], next[k]];
                let ways = [near_way, near_way, next_way, next_way];
                for three in [[0, 1, 2], [0, 2, 3]] {
                    let (at, uv) = (three.map(|i| four[i].0), three.map(|i| four[i].1));
                    let way = three.map(|i| ways[i]);
                    made.curved(paint, at, way, uv);
                    let behind = [0, 1, 2].map(|i| at[i] - way[i] * THICK);
                    let steel = ShipPaint::Steel.index();
                    made.curved(steel, behind, way.map(|way| -way), uv);
                }
            }
        }
    }

    /// Stubs of the beams that bore the deck over a deckhead, bent down out of it.
    fn beams(&self, made: &mut MeshBuilder, draws: &mut Draws, lip: &Lip) {
        let (along, whole) = ((lip.to - lip.from).normalize(), lip.length());
        let out = Vec3::X * self.toward;
        let paint = ShipPaint::Steel.index();
        let mut at = between(draws, 0.2, 0.8);
        while at < whole - 0.2 {
            let long = 0.1 + 1.6 * draws.share().powf(1.9);
            let curls = between(draws, 0.0, 1.2);
            let aside = along * between(draws, -0.25, 0.25) * long;
            let foot = lip.from + along * at - Vec3::Y * UNDER;
            let place = |share: f32| {
                let (run, falls) = bent(long, curls, share);
                foot + out * run + lip.normal * falls + aside * share * share
            };
            for step in 0..3 {
                let (from, to) = (step as f32 / 3.0, (step + 1) as f32 / 3.0);
                let from = if step == 0 {
                    foot - out * BEHIND
                } else {
                    place(from)
                };
                web(made, paint, [from, place(to)], along, lip.normal);
            }
            at += between(draws, 0.85, 1.9);
        }
    }

    /// Her deck broken off a board at a time, by bites; none so long that it looks a way across.
    fn boards(&self, made: &mut MeshBuilder, draws: &mut Draws, lip: &Lip, paint: usize) {
        let (along, whole) = ((lip.to - lip.from).normalize(), lip.length());
        let out = Vec3::X * self.toward;
        let (mut at, mut bite, mut until) = (0.0, 0.0, 0.0);
        while at < whole - 0.05 {
            let wide = 0.16_f32.min(whole - at);
            if at >= until {
                bite = draws.share().powf(1.7);
                until = at + between(draws, 0.35, 2.3);
            }
            if draws.share() < 0.86 {
                let long = 0.08 + 0.8 * bite * between(draws, 0.4, 1.15);
                let droops = between(draws, 0.0, 0.22);
                let place = |run: f32, across: f32, under: f32| {
                    let down = 0.008 + under + run.max(0.0) * droops;
                    lip.from + out * run + along * (at + across) - Vec3::Y * down
                };
                let near = [draws.share(), draws.share()].map(|share| long * (0.3 + 0.7 * share));
                let point = wide * between(draws, 0.15, 0.85);
                let wide = wide - 0.008;
                let outline = [
                    (-BEHIND, 0.0),
                    (near[0], 0.0),
                    (long, point),
                    (near[1], wide),
                    (-BEHIND, wide),
                ];
                let ring = |under: f32| outline.map(|(run, across)| place(run, across, under));
                let (top, foot) = (ring(0.0), ring(BOARD));
                for k in 1..4 {
                    made.triangle(paint, top[0], top[k], top[k + 1], Vec3::Y);
                    made.triangle(paint, foot[0], foot[k], foot[k + 1], Vec3::NEG_Y);
                }
                let middle = (top[0] + top[2] + top[4]) / 3.0;
                for k in 0..4 {
                    let faces = (top[k] + top[k + 1]) * 0.5 - middle;
                    made.quad(paint, top[k], top[k + 1], foot[k + 1], foot[k], faces);
                }
            }
            at += 0.16;
        }
    }
}

/// How far along and aside one is that has gone a share of a line curling evenly.
fn bent(long: f32, curls: f32, share: f32) -> (f32, f32) {
    if curls.abs() < 1e-3 {
        return (long * share, 0.0);
    }
    let turn = curls * share;
    (long * turn.sin() / curls, long * (1.0 - turn.cos()) / curls)
}

fn between(draws: &mut Draws, low: f32, high: f32) -> f32 {
    low + (high - low) * draws.share()
}

/// A length of a beam: its web, and the flange along its foot.
fn web(made: &mut MeshBuilder, paint: usize, [from, to]: [Vec3; 2], along: Vec3, down: Vec3) {
    const DEEP: f32 = 0.22;
    const WIDE: f32 = 0.06;
    let deep = down * DEEP;
    made.sheet(paint, paint, [from, to, to + deep, from + deep], along);
    let half = along * WIDE;
    let (from, to) = (from + deep, to + deep);
    made.sheet(
        paint,
        paint,
        [from - half, to - half, to + half, from + half],
        down,
    );
}

fn painted(paint: usize, among: &[ShipPaint]) -> bool {
    among.iter().any(|each| each.index() == paint)
}

/// The few paints torn stuff is drawn in, each a draw more: a wall's inside is bare plate.
fn plain(paint: usize) -> usize {
    let kept = [
        ShipPaint::Deck,
        ShipPaint::Hull,
        ShipPaint::HullBottom,
        ShipPaint::House,
        ShipPaint::Ceiling,
    ];
    let wood = [
        ShipPaint::CabinFloor,
        ShipPaint::Pine,
        ShipPaint::Carpet,
        ShipPaint::Joinery,
        ShipPaint::OakPanels,
        ShipPaint::WalnutPanels,
        ShipPaint::InlaidPanels,
    ];
    if painted(paint, &kept) {
        paint
    } else if painted(paint, &wood) {
        ShipPaint::Tread.index()
    } else {
        ShipPaint::Ceiling.index()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: f32 = 5.5;
    const CUT: Cut = Cut {
        at: -7.5,
        toward: 1.0,
        tear: 0.5,
    };

    /// A deck and its deckhead, ending where she is torn, and a deck of hers that goes on.
    fn decked() -> MeshBuilder {
        let mut built = MeshBuilder::new(crate::ship_drawing::PAINTS);
        let mut slab = |high: f32, ends: [f32; 2]| {
            let corners = [(0, -9.0), (1, -9.0), (1, 9.0), (0, 9.0)];
            let [a, b, c, d] = corners.map(|(end, z)| Vec3::new(ends[end], high, z));
            built.quad(ShipPaint::Deck.index(), a, b, c, d, Vec3::Y);
            built.quad(ShipPaint::Ceiling.index(), a, b, c, d, Vec3::NEG_Y);
        };
        slab(HIGH, [-20.0, -8.0]);
        slab(-HIGH, [-20.0, -8.0]);
        slab(-HIGH, [-8.0, 4.0]);
        built
    }

    #[test]
    fn a_torn_deck_hangs_out_under_its_own_height() {
        let mut built = decked();
        let whole = built.counts().1;
        CUT.tear(&mut built);
        let (corners, _) = built.to_mesh();
        assert!(built.counts().1 > whole + 500, "boards, plate and beams");
        assert!(corners.iter().any(|corner| corner.pos[0] > -7.8));
        for corner in corners {
            assert!(corner.pos[1] <= HIGH, "{:?} over the deck", corner.pos);
        }
    }

    #[test]
    fn a_deck_that_goes_on_is_not_torn() {
        let lips = CUT.lips(&decked());
        assert_eq!(lips.len(), 2, "the deck and its deckhead: {lips:?}");
        assert!(lips.iter().all(|lip| lip.from.y == HIGH));
    }

    #[test]
    fn the_same_cut_tears_the_same() {
        let torn = || {
            let mut built = decked();
            CUT.tear(&mut built);
            built.digest()
        };
        assert_eq!(torn(), torn());
    }

    #[test]
    fn what_is_cut_off_ends_at_the_cut_and_both_halves_make_the_whole() {
        let area = |mesh: &MeshBuilder| -> f32 {
            let (corners, paints) = mesh.to_mesh();
            let at = |corner: u32| Vec3::from(corners[corner as usize].pos);
            let faces = paints.iter().flat_map(|paint| paint.as_chunks::<3>().0);
            faces
                .map(|&[a, b, c]| (at(b) - at(a)).cross(at(c) - at(a)).length() * 0.5)
                .sum()
        };
        let whole = decked();
        let halves = [1.0, -1.0].map(|toward| whole.cut_off(-11.3, toward));
        for (half, toward) in halves.iter().zip([1.0, -1.0]) {
            let past = |x: f32| (x + 11.3) * toward > 1e-3;
            assert!(half.to_mesh().0.iter().all(|corner| !past(corner.pos[0])));
        }
        let both = area(&halves[0]) + area(&halves[1]);
        assert!((both - area(&whole)).abs() < 0.1, "{both} m2");
    }
}
