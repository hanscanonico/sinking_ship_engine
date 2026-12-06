//! What swings aboard her drawn swinging (`drawing::hinge_swing`): her doors' leaves on their
//! pins and her boats on their falls (`hung_boats`), each turned about its hinge as her motion pulls it (`drawing::her_motion`), on the piece
//! of her it stands on once she parts.
//!
//! The items are her fittings' own (`Fitted::hinged`), a shared mesh's each, so a leaf swinging
//! costs no draw of its own: only its transform changes. Only what stands within NEAR of the
//! eye (NEAR_OPEN out in the open air, where it is seen from further off and is seldom) is swung, in fixed steps of the match's clock; the rest hangs still where its pull would
//! bring it to rest, HUNG_A_FRAME of them hung again each frame in turn, and what stands in her
//! rooms is not drawn at all further than FarCull's reach (`far_cull::METRES`), as her other
//! fittings there are not.
//!
//! Her motion is read off her poses at each tick (`tick`): each piece's turn and place in the
//! world. A seek, a skip or a stall hangs everything still again (`Clock::advance`).

use drawing::far_cull;
use drawing::her_motion::HerMotion;
use drawing::hinge_swing::{Advance, Clock, Hinge, Swing};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{DrawItem, LAYER_INSIDE, LAYER_OPEN_AIR};
use std::collections::BTreeMap;

/// How far from the eye, in metres of her ship space, a hinged thing is swung.
pub const NEAR: f32 = 25.0;
pub const NEAR_OPEN: f32 = 80.0;

/// How many hinged things further off are hung still again where their pull brings them each
/// frame, in turn.
pub const HUNG_A_FRAME: usize = 48;

/// One hinged thing: its hinge, how it swings, whether it was swung last frame, its turn as
/// drawn, and whether it stands in her rooms.
struct Hung {
    hinge: Hinge,
    swing: Swing,
    near: bool,
    turned: Mat4,
    indoors: bool,
}

pub struct Swinging {
    hung: Vec<Hung>,
    /// Each item drawn swinging, the hinged thing it is part of, in her ship space as set down.
    items: Vec<(usize, DrawItem)>,
    clock: Clock,
    /// Her motion, piece by piece; the tick it was last told; still, for a piece never told.
    motions: Vec<HerMotion>,
    told: Option<i32>,
    still: HerMotion,
    /// The next of those further off to be hung again.
    cursor: usize,
    /// This frame: the piece each hinged thing stands on, and its matrix as drawn, turned.
    on: Vec<usize>,
    placed: Vec<Option<Mat4>>,
}

/// Her frame as drawn this frame, for what swings aboard her.
pub struct Her<'a> {
    /// The time of the match drawn, in seconds; None outside a match.
    pub seconds: Option<f64>,
    /// Her whole ship's matrix (ship space to the world), which the eye is taken into her by.
    pub ship: Mat4,
    /// Each piece's matrix as drawn, by its number (her whole ship's alone until she parts).
    pub pieces: &'a [Mat4],
    /// The piece standing at an x along her.
    pub piece_of: &'a dyn Fn(f32) -> usize,
    /// The eye, in the world.
    pub eye: Vec3,
}

impl Her<'_> {
    fn matrix(&self, piece: usize) -> Mat4 {
        self.pieces.get(piece).copied().unwrap_or(self.ship)
    }
}

impl Swinging {
    /// Her hinged fittings, each item with its hinge (`Fitted::hinged`): items of one hinge are
    /// one thing.
    pub fn new(hinged: Vec<(Hinge, DrawItem)>) -> Swinging {
        let mut by_pin: BTreeMap<[u32; 3], usize> = BTreeMap::new();
        let mut hung = Vec::new();
        let mut items = Vec::with_capacity(hinged.len());
        for (hinge, item) in hinged {
            let key = hinge.pin.to_array().map(f32::to_bits);
            let index = *by_pin.entry(key).or_insert_with(|| {
                hung.push(Hung {
                    hinge,
                    swing: Swing::default(),
                    near: false,
                    turned: Mat4::IDENTITY,
                    indoors: true,
                });
                hung.len() - 1
            });
            if item.layers & LAYER_OPEN_AIR != 0 || item.layers & LAYER_INSIDE == 0 {
                hung[index].indoors = false;
            }
            items.push((index, item));
        }
        Swinging {
            hung,
            items,
            clock: Clock::new(),
            motions: Vec::new(),
            told: None,
            still: HerMotion::new(),
            cursor: 0,
            on: Vec::new(),
            placed: Vec::new(),
        }
    }

    /// How many things swing on their hinges, and how many are swung now.
    pub fn counts(&self) -> (usize, usize) {
        (self.hung.len(), self.hung.iter().filter(|h| h.near).count())
    }

    /// Her pieces at a tick of the match: each one's matrix, by its number. The same tick again
    /// tells nothing new.
    pub fn tick(&mut self, tick: i32, seconds: f64, pieces: &[Mat4]) {
        if self.told == Some(tick) {
            return;
        }
        self.told = Some(tick);
        if self.motions.len() < pieces.len() {
            self.motions.resize_with(pieces.len(), HerMotion::new);
        }
        for (motion, matrix) in self.motions.iter_mut().zip(pieces) {
            let (_, turn, at) = matrix.to_scale_rotation_translation();
            motion.tick(seconds, turn, at);
        }
    }

    /// Swings what is near the eye on to the time drawn, hangs a few further off still again,
    /// and draws what is in reach into `out`.
    pub fn drawn(&mut self, her: &Her, out: &mut Vec<DrawItem>) {
        let count = self.hung.len();
        if count == 0 {
            return;
        }
        let eye = her.ship.inverse().transform_point3(her.eye);
        let advance = her.seconds.map(|seconds| self.clock.advance(seconds));
        let turns: Vec<Quat> = her
            .pieces
            .iter()
            .map(|m| m.to_scale_rotation_translation().1)
            .collect();
        let ship_turn = her.ship.to_scale_rotation_translation().1;
        self.on.clear();
        self.on.extend(
            self.hung
                .iter()
                .map(|hung| (her.piece_of)(hung.hinge.pin.x)),
        );

        for (hung, &piece) in self.hung.iter_mut().zip(&self.on) {
            let reach = if hung.indoors { NEAR } else { NEAR_OPEN };
            let near = hung.hinge.pin.distance(eye) < reach;
            if !near {
                hung.near = false;
                continue;
            }
            let motion = self.motions.get(piece).unwrap_or(&self.still);
            let drawn = turns.get(piece).copied().unwrap_or(ship_turn);
            match advance {
                Some(Advance::Steps(steps)) if hung.near => {
                    for back in (0..steps).rev() {
                        let at = self.clock.seconds_back(back);
                        let turn = motion.turn_at(at).unwrap_or(drawn);
                        hung.swing
                            .step(&hung.hinge, |point| motion.felt(turn, point));
                    }
                }
                _ => {
                    let middle = hung.hinge.middle(hung.swing.angle);
                    hung.swing.settle(&hung.hinge, motion.felt(drawn, middle));
                }
            }
            hung.near = true;
            hung.turned = hung.hinge.turned(hung.swing.angle);
        }

        // Those further off hung still again in turn, a few a frame.
        for _ in 0..count.min(HUNG_A_FRAME) {
            let index = self.cursor;
            self.cursor = (self.cursor + 1) % count;
            let hung = &mut self.hung[index];
            if hung.near {
                continue;
            }
            let piece = self.on[index];
            let motion = self.motions.get(piece).unwrap_or(&self.still);
            let turn = turns.get(piece).copied().unwrap_or(ship_turn);
            let middle = hung.hinge.middle(hung.swing.angle);
            hung.swing.settle(&hung.hinge, motion.felt(turn, middle));
            hung.turned = hung.hinge.turned(hung.swing.angle);
        }

        self.placed.clear();
        self.placed.resize(count, None);
        for (index, item) in &self.items {
            let hung = &self.hung[*index];
            if hung.indoors && hung.hinge.pin.distance(eye) > far_cull::METRES {
                continue;
            }
            let on = self.on[*index];
            let at = *self.placed[*index].get_or_insert_with(|| her.matrix(on) * hung.turned);
            out.push(DrawItem {
                transform: at * item.transform,
                ..*item
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::hinge_swing;
    use shoal_render::{MaterialHandle, MeshHandle};

    /// A door's leaf lying open along +x from its pin at x, the room toward +z, free to swing
    /// a quarter turn off its wall: two items (two finishes) of one hinge.
    fn leaf(x: f32) -> Vec<(Hinge, DrawItem)> {
        let pin = Vec3::new(x, 1.0, 0.0);
        let hinge = Hinge::leaf(pin, Vec3::NEG_Y, Vec3::X, 0.0, 0.5, hinge_swing::DOOR);
        let item = DrawItem::new(
            MeshHandle(0),
            MaterialHandle(0),
            Mat4::from_translation(pin),
        )
        .with_layers(LAYER_INSIDE);
        vec![(hinge, item), (hinge, item)]
    }

    fn listed(degrees: f32) -> Mat4 {
        Mat4::from_rotation_x(degrees.to_radians())
    }

    fn frame(swinging: &mut Swinging, seconds: f64, ship: Mat4, eye: Vec3) -> Vec<DrawItem> {
        let pieces = [ship];
        let mut out = Vec::new();
        let tick = (seconds * 30.0).floor();
        swinging.tick(tick as i32, tick / 30.0, &pieces);
        swinging.drawn(
            &Her {
                seconds: Some(seconds),
                ship,
                pieces: &pieces,
                piece_of: &|_| 0,
                eye,
            },
            &mut out,
        );
        out
    }

    #[test]
    fn a_leaf_near_the_eye_swings_off_its_wall_as_she_lists_and_one_far_off_hangs_there() {
        let mut hinged = leaf(0.0);
        hinged.extend(leaf(45.0));
        let mut swinging = Swinging::new(hinged);
        assert_eq!(swinging.counts().0, 2, "one thing a hinge");
        let ship = listed(10.0);
        let eye = ship.transform_point3(Vec3::new(0.0, 1.6, 2.0));
        frame(&mut swinging, 1.0, ship, eye);
        assert_eq!(swinging.counts().1, 1, "the near one swung");
        // Hung where she lists it at once, both of them, near and far.
        assert!(
            swinging.hung.iter().all(|h| h.swing.angle == 0.5),
            "{}",
            swinging.hung[0].swing.angle
        );
        let mut seconds = 1.0;
        for _ in 0..90 {
            seconds += 1.0 / 30.0;
            frame(&mut swinging, seconds, listed(-10.0), eye);
        }
        assert_eq!(
            swinging.hung[0].swing.angle, 0.0,
            "swung back against its wall"
        );
        assert_eq!(swinging.hung[1].swing.angle, 0.0, "hung there, far off");
    }

    #[test]
    fn its_items_are_drawn_turned_with_her_and_those_in_her_rooms_far_off_are_not() {
        let mut hinged = leaf(0.0);
        hinged.extend(leaf(200.0));
        let mut swinging = Swinging::new(hinged);
        let ship = Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0));
        let out = frame(&mut swinging, 1.0, ship, Vec3::ZERO);
        assert_eq!(out.len(), 2, "the far leaf's items left out");
        let at = out[0].transform.transform_point3(Vec3::ZERO);
        assert!((at - Vec3::new(5.0, 1.0, 0.0)).length() < 1e-5, "{at}");
    }
}
