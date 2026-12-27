//! What swings aboard her as her motion pulls it; only what is NEAR the eye swings each frame.

use drawing::far_cull;
use drawing::her_motion::HerMotion;
use drawing::hinge_swing::{Advance, Clock, Hinge, Swing};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{DrawItem, LAYER_INSIDE, LAYER_OPEN_AIR};
use std::collections::BTreeMap;

/// Metres of her ship space from the eye.
pub const NEAR: f32 = 25.0;
const NEAR_OPEN: f32 = 80.0;

/// Things further off hung still again each frame, in turn.
const HUNG_A_FRAME: usize = 48;

struct Hinged {
    hinge: Hinge,
    swing: Swing,
    indoors: bool,
}

/// Her pieces' motion as what hangs aboard feels it, stepped on the swings' clock.
struct Felt {
    clock: Clock,
    motions: Vec<HerMotion>,
    told: Option<i32>,
    /// For a piece never told.
    still: HerMotion,
}

impl Default for Felt {
    fn default() -> Felt {
        Felt {
            clock: Clock::new(),
            motions: Vec::new(),
            told: None,
            still: HerMotion::new(),
        }
    }
}

impl Felt {
    fn tick(&mut self, tick: i32, seconds: f64, pieces: &[Mat4]) {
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

    fn advance(&mut self, seconds: Option<f64>) -> Option<Advance> {
        seconds.map(|seconds| self.clock.advance(seconds))
    }

    fn seconds_back(&self, back: u32) -> f64 {
        self.clock.seconds_back(back)
    }

    fn motion(&self, piece: usize) -> &HerMotion {
        self.motions.get(piece).unwrap_or(&self.still)
    }
}

/// Her placing this frame as what swings aboard feels it.
pub struct Rolling<'a> {
    /// The tick shown last, its seconds and her pieces then; none outside a match.
    pub told: Option<(i32, f64, Vec<Mat4>)>,
    /// None outside a match.
    pub seconds: Option<f64>,
    pub ship: Mat4,
    /// By piece number (her whole ship's alone until she parts).
    pub pieces: Vec<Mat4>,
    pub piece_of: Box<dyn Fn(f32) -> usize + 'a>,
    pub eye: Vec3,
}

impl Rolling<'_> {
    fn matrix(&self, piece: usize) -> Mat4 {
        self.pieces.get(piece).copied().unwrap_or(self.ship)
    }

    /// The eye in her ship space.
    pub fn eye_aboard(&self) -> Vec3 {
        self.ship.inverse().transform_point3(self.eye)
    }
}

/// A thing that hangs aboard, by its hinge or its hook.
pub trait Hangs {
    fn pin(&self) -> Vec3;

    /// Whether it swings each frame with the eye this many metres off.
    fn swings_from(&self, metres: f32) -> bool;

    /// A step a turn of its piece, the oldest first.
    fn swing(&mut self, motion: &HerMotion, turns: impl Iterator<Item = Quat>);

    /// Hung at once where it would come to rest.
    fn settle(&mut self, motion: &HerMotion, turn: Quat);

    /// How it hangs now, off how her data has it.
    fn turned(&self) -> Mat4;
}

struct Held<T> {
    thing: T,
    /// Swung last frame.
    near: bool,
}

/// Things of one kind hung aboard: those near the eye swing, the others are hung still in turn.
pub struct Rack<T> {
    held: Vec<Held<T>>,
    felt: Felt,
    cursor: usize,
    /// The piece each is on.
    on: Vec<usize>,
    placed: Vec<Option<Mat4>>,
}

impl<T: Hangs> Rack<T> {
    pub fn new(things: Vec<T>) -> Rack<T> {
        let held = things.into_iter().map(|thing| Held { thing, near: false });
        Rack {
            held: held.collect(),
            felt: Felt::default(),
            cursor: 0,
            on: Vec::new(),
            placed: Vec::new(),
        }
    }

    /// Her motion so far unfelt; `hang` hangs each as when new.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self, hang: impl Fn(&mut T)) {
        for held in &mut self.held {
            hang(&mut held.thing);
            held.near = false;
        }
        self.felt = Felt::default();
        self.cursor = 0;
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    #[cfg(any(test, feature = "dev"))]
    pub fn near(&self) -> usize {
        self.held.iter().filter(|held| held.near).count()
    }

    pub fn thing(&self, index: usize) -> &T {
        &self.held[index].thing
    }

    pub fn frame(&mut self, her: &Rolling) {
        if let Some((tick, seconds, pieces)) = &her.told {
            self.felt.tick(*tick, *seconds, pieces);
        }
        let eye = her.eye_aboard();
        let advance = self.felt.advance(her.seconds);
        let turn_of = |matrix: &Mat4| matrix.to_scale_rotation_translation().1;
        let turns: Vec<Quat> = her.pieces.iter().map(turn_of).collect();
        let ship_turn = turn_of(&her.ship);
        let turned = |piece: usize| turns.get(piece).copied().unwrap_or(ship_turn);
        let piece_of = |held: &Held<T>| (her.piece_of)(held.thing.pin().x);
        self.on.clear();
        self.on.extend(self.held.iter().map(piece_of));

        for (held, &piece) in self.held.iter_mut().zip(&self.on) {
            let thing = &mut held.thing;
            if !thing.swings_from(thing.pin().distance(eye)) {
                held.near = false;
                continue;
            }
            let motion = self.felt.motion(piece);
            let drawn = turned(piece);
            match advance {
                Some(Advance::Steps(steps)) if held.near => {
                    let back = (0..steps).rev().map(|back| self.felt.seconds_back(back));
                    thing.swing(motion, back.map(|at| motion.turn_at(at).unwrap_or(drawn)));
                }
                _ => thing.settle(motion, drawn),
            }
            held.near = true;
        }

        let count = self.held.len();
        for _ in 0..count.min(HUNG_A_FRAME) {
            let index = self.cursor;
            self.cursor = (self.cursor + 1) % count;
            let held = &mut self.held[index];
            if !held.near {
                let piece = self.on[index];
                held.thing.settle(self.felt.motion(piece), turned(piece));
            }
        }

        self.placed.clear();
        self.placed.resize(count, None);
    }

    /// Where what is drawn of it stands, worked out once a frame.
    pub fn placed(&mut self, index: usize, her: &Rolling) -> Mat4 {
        let (thing, on) = (&self.held[index].thing, self.on[index]);
        *self.placed[index].get_or_insert_with(|| her.matrix(on) * thing.turned())
    }
}

impl Hangs for Hinged {
    fn pin(&self) -> Vec3 {
        self.hinge.pin
    }

    fn swings_from(&self, metres: f32) -> bool {
        metres < if self.indoors { NEAR } else { NEAR_OPEN }
    }

    fn swing(&mut self, motion: &HerMotion, turns: impl Iterator<Item = Quat>) {
        for turn in turns {
            self.swing
                .step(&self.hinge, |point| motion.felt(turn, point));
        }
    }

    fn settle(&mut self, motion: &HerMotion, turn: Quat) {
        let middle = self.hinge.middle(self.swing.angle);
        self.swing.settle(&self.hinge, motion.felt(turn, middle));
    }

    fn turned(&self) -> Mat4 {
        self.hinge.turned(self.swing.angle)
    }
}

pub struct Swinging {
    hung: Rack<Hinged>,
    items: Vec<(usize, DrawItem)>,
}

impl Swinging {
    /// Items of one hinge pin are one thing.
    pub fn new(hinged: Vec<(Hinge, DrawItem)>) -> Swinging {
        let mut by_pin: BTreeMap<[u32; 3], usize> = BTreeMap::new();
        let mut hung = Vec::new();
        let mut items = Vec::with_capacity(hinged.len());
        for (hinge, item) in hinged {
            let key = hinge.pin.to_array().map(f32::to_bits);
            let index = *by_pin.entry(key).or_insert_with(|| {
                hung.push(Hinged {
                    hinge,
                    swing: Swing::default(),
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
            hung: Rack::new(hung),
            items,
        }
    }

    /// Hung still, her motion so far unfelt.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        self.hung.forget(|hinged| hinged.swing = Swing::default());
    }

    /// All, and those swung now.
    #[cfg(any(test, feature = "dev"))]
    pub fn counts(&self) -> (usize, usize) {
        (self.hung.len(), self.hung.near())
    }

    pub fn drawn(&mut self, her: &Rolling, out: &mut Vec<DrawItem>) {
        self.hung.frame(her);
        let eye = her.eye_aboard();
        for (index, item) in &self.items {
            let hinged = self.hung.thing(*index);
            if hinged.indoors && hinged.hinge.pin.distance(eye) > far_cull::METRES {
                continue;
            }
            out.push(DrawItem {
                transform: self.hung.placed(*index, her) * item.transform,
                ..*item
            });
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use drawing::hinge_swing;
    use shoal_render::{MaterialHandle, MeshHandle};

    /// Open along +x from its pin, the room toward +z: two items (two finishes) of one hinge.
    fn leaf(x: f32) -> Vec<(Hinge, DrawItem)> {
        let pin = Vec3::new(x, 1.0, 0.0);
        let hinge = Hinge::leaf(pin, Vec3::NEG_Y, Vec3::X, 0.0, 0.5, hinge_swing::DOOR);
        let item = DrawItem::new(
            MeshHandle::placeholder(0),
            MaterialHandle::placeholder(0),
            Mat4::from_translation(pin),
        )
        .with_layers(LAYER_INSIDE);
        vec![(hinge, item), (hinge, item)]
    }

    pub fn listed(degrees: f32) -> Mat4 {
        Mat4::from_rotation_x(degrees.to_radians())
    }

    pub fn rolled(seconds: f64) -> Mat4 {
        listed(8.0 * (seconds as f32 * 1.7).sin())
    }

    fn frame(swinging: &mut Swinging, seconds: f64, ship: Mat4, eye: Vec3) -> Vec<DrawItem> {
        let mut out = Vec::new();
        let tick = (seconds * 30.0).floor();
        swinging.drawn(
            &Rolling {
                told: Some((tick as i32, tick / 30.0, vec![ship])),
                seconds: Some(seconds),
                ship,
                pieces: vec![ship],
                piece_of: Box::new(|_| 0),
                eye,
            },
            &mut out,
        );
        out
    }

    fn angle(swinging: &Swinging, index: usize) -> f32 {
        swinging.hung.thing(index).swing.angle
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
            [0, 1].map(|index| angle(&swinging, index)) == [0.5; 2],
            "{}",
            angle(&swinging, 0)
        );
        let mut seconds = 1.0;
        for _ in 0..90 {
            seconds += 1.0 / 30.0;
            frame(&mut swinging, seconds, listed(-10.0), eye);
        }
        assert_eq!(angle(&swinging, 0), 0.0, "swung back against its wall");
        assert_eq!(angle(&swinging, 1), 0.0, "hung there, far off");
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
