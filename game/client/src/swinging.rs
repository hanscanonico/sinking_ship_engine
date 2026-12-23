//! What swings aboard her as her motion pulls it; only what is NEAR the eye swings each frame.

use drawing::far_cull;
use drawing::her_motion::HerMotion;
use drawing::hinge_swing::{Advance, Clock, Hinge, Swing};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{DrawItem, LAYER_INSIDE, LAYER_OPEN_AIR};
use std::collections::BTreeMap;

/// Metres of her ship space from the eye.
pub const NEAR: f32 = 25.0;
pub const NEAR_OPEN: f32 = 80.0;

/// Hinged things further off hung still again each frame, in turn.
pub const HUNG_A_FRAME: usize = 48;

struct Hung {
    hinge: Hinge,
    swing: Swing,
    /// Swung last frame.
    near: bool,
    turned: Mat4,
    indoors: bool,
}

/// Her pieces' motion as what hangs aboard feels it, stepped on the swings' clock.
pub struct Felt {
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

    pub fn advance(&mut self, seconds: Option<f64>) -> Option<Advance> {
        seconds.map(|seconds| self.clock.advance(seconds))
    }

    pub fn seconds_back(&self, back: u32) -> f64 {
        self.clock.seconds_back(back)
    }

    pub fn motion(&self, piece: usize) -> &HerMotion {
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
    pub fn matrix(&self, piece: usize) -> Mat4 {
        self.pieces.get(piece).copied().unwrap_or(self.ship)
    }
}

pub struct Swinging {
    hung: Vec<Hung>,
    items: Vec<(usize, DrawItem)>,
    felt: Felt,
    cursor: usize,
    on: Vec<usize>,
    placed: Vec<Option<Mat4>>,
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
            felt: Felt::default(),
            cursor: 0,
            on: Vec::new(),
            placed: Vec::new(),
        }
    }

    /// Hung still, her motion so far unfelt.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        for hung in &mut self.hung {
            hung.swing = Swing::default();
            hung.near = false;
            hung.turned = Mat4::IDENTITY;
        }
        self.felt = Felt::default();
        self.cursor = 0;
    }

    #[cfg(any(test, feature = "dev"))]
    pub fn counts(&self) -> (usize, usize) {
        (self.hung.len(), self.hung.iter().filter(|h| h.near).count())
    }

    pub fn drawn(&mut self, her: &Rolling, out: &mut Vec<DrawItem>) {
        if let Some((tick, seconds, pieces)) = &her.told {
            self.felt.tick(*tick, *seconds, pieces);
        }
        let count = self.hung.len();
        if count == 0 {
            return;
        }
        let eye = her.ship.inverse().transform_point3(her.eye);
        let advance = self.felt.advance(her.seconds);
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
            let motion = self.felt.motion(piece);
            let drawn = turns.get(piece).copied().unwrap_or(ship_turn);
            match advance {
                Some(Advance::Steps(steps)) if hung.near => {
                    for back in (0..steps).rev() {
                        let at = self.felt.seconds_back(back);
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

        for _ in 0..count.min(HUNG_A_FRAME) {
            let index = self.cursor;
            self.cursor = (self.cursor + 1) % count;
            let hung = &mut self.hung[index];
            if hung.near {
                continue;
            }
            let piece = self.on[index];
            let motion = self.felt.motion(piece);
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
