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
//! Her hanging lamps (`drawing::lamp_hang`: her globes on their cords, her chandeliers) swing
//! here too, each a pendulum of its own (`LampSwing`) about its pivot under her deckhead, stepped
//! by the same clock: those within NEAR of the eye swung, the rest hung plumb to the pull felt
//! where they hang, HUNG_A_FRAME of them a frame. Their items are drawn turned with them, a
//! glowing one as its lamp is lit (`Her::glow`), and their lights are lit where they swing
//! (`lamp`).
//!
//! Her motion is read off her poses at each tick (`tick`): each piece's turn and place in the
//! world. A seek, a skip or a stall hangs everything still again (`Clock::advance`).

use drawing::far_cull;
use drawing::her_motion::HerMotion;
use drawing::hinge_swing::{Advance, Clock, Hinge, Swing};
use drawing::lamp_hang::{self, Pendant};
use drawing::lamp_swing::{self, LampSwing};
use glam::{Mat4, Quat, Vec3};
use shoal_render::{DrawItem, MaterialHandle, LAYER_INSIDE, LAYER_OPEN_AIR};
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

/// A drawn item of a hanging lamp, in her ship space as it hangs plumb to her deckhead.
#[derive(Clone, Copy, Debug)]
pub struct LampItem {
    pub item: DrawItem,
    /// Where it glows, its materials dark, on her emergency power and on her generator (by
    /// `Power`'s number).
    pub glows: Option<[MaterialHandle; 3]>,
}

/// One hanging lamp: how it hangs, how it swings, whether it was swung last frame, and its turn
/// as drawn.
struct Pendulum {
    pendant: Pendant,
    swing: LampSwing,
    near: bool,
    turn: Quat,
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
    /// Her hanging lamps, their items, each by its lamp's index; the next of those further off
    /// to be hung again; this frame, the piece each hangs on and its matrix as drawn, turned.
    lamps: Vec<Pendulum>,
    lamp_items: Vec<(usize, LampItem)>,
    by_lamp: BTreeMap<usize, usize>,
    lamp_cursor: usize,
    lamp_on: Vec<usize>,
    lamp_placed: Vec<Option<Mat4>>,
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
    /// The power each of her lamps is shown on now, by its index (`Power`'s number).
    pub glow: &'a dyn Fn(usize) -> usize,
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
            lamps: Vec::new(),
            lamp_items: Vec::new(),
            by_lamp: BTreeMap::new(),
            lamp_cursor: 0,
            lamp_on: Vec::new(),
            lamp_placed: Vec::new(),
        }
    }

    /// Her hanging lamps (`lamp_hang::pendants`) swung too, each item with the one it is part
    /// of, by its place among them.
    pub fn with_lamps(mut self, pendants: Vec<Pendant>, items: Vec<(usize, LampItem)>) -> Self {
        self.by_lamp = pendants
            .iter()
            .enumerate()
            .filter_map(|(index, pendant)| Some((pendant.lamp?, index)))
            .collect();
        self.lamps = pendants
            .into_iter()
            .map(|pendant| Pendulum {
                swing: pendant.swing(),
                pendant,
                near: false,
                turn: Quat::IDENTITY,
            })
            .collect();
        self.lamp_items = items;
        self
    }

    /// How many lamps hang to swing, and how many are swung now.
    #[cfg(any(test, feature = "dev"))]
    pub fn lamp_counts(&self) -> (usize, usize) {
        (
            self.lamps.len(),
            self.lamps.iter().filter(|l| l.near).count(),
        )
    }

    /// Where a lamp of hers (by its index) is lit as it hangs now, in the space of the piece of
    /// her it hangs on, and its turn off plumb to her deckhead; None for one that does not hang.
    pub fn lamp(&self, lamp: usize) -> Option<(Vec3, Quat)> {
        let hung = &self.lamps[*self.by_lamp.get(&lamp)?];
        Some((hung.pendant.light_at(hung.turn), hung.turn))
    }

    /// How many things swing on their hinges, and how many are swung now.
    #[cfg(any(test, feature = "dev"))]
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
        if self.hung.is_empty() && self.lamps.is_empty() {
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
        self.swing_lamps(her, advance, eye, &turns, ship_turn, out);
        let count = self.hung.len();
        if count == 0 {
            return;
        }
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

    /// Swings her hanging lamps near the eye on to the time drawn, hangs a few further off
    /// plumb again, and draws what is in reach into `out`.
    fn swing_lamps(
        &mut self,
        her: &Her,
        advance: Option<Advance>,
        eye: Vec3,
        turns: &[Quat],
        ship_turn: Quat,
        out: &mut Vec<DrawItem>,
    ) {
        let count = self.lamps.len();
        if count == 0 {
            return;
        }
        self.lamp_on.clear();
        self.lamp_on.extend(
            self.lamps
                .iter()
                .map(|lamp| (her.piece_of)(lamp.pendant.pivot.x)),
        );
        for (lamp, &piece) in self.lamps.iter_mut().zip(&self.lamp_on) {
            let pivot = lamp.pendant.pivot;
            if !lamp.pendant.swings() || pivot.distance(eye) >= NEAR {
                lamp.near = false;
                continue;
            }
            let motion = self.motions.get(piece).unwrap_or(&self.still);
            let drawn = turns.get(piece).copied().unwrap_or(ship_turn);
            match advance {
                Some(Advance::Steps(steps)) if lamp.near => {
                    for back in (0..steps).rev() {
                        let turn = motion
                            .turn_at(self.clock.seconds_back(back))
                            .unwrap_or(drawn);
                        lamp.swing
                            .step_felt(motion.felt(turn, pivot), lamp_swing::STEP);
                    }
                }
                _ => lamp
                    .pendant
                    .hang_still(&mut lamp.swing, motion.felt(drawn, pivot)),
            }
            lamp.near = true;
            lamp.turn = lamp_hang::turn(lamp.swing.hang());
        }

        // Those further off hung plumb again in turn, a few a frame.
        for _ in 0..count.min(HUNG_A_FRAME) {
            let index = self.lamp_cursor;
            self.lamp_cursor = (self.lamp_cursor + 1) % count;
            let lamp = &mut self.lamps[index];
            if lamp.near || !lamp.pendant.swings() {
                continue;
            }
            let piece = self.lamp_on[index];
            let motion = self.motions.get(piece).unwrap_or(&self.still);
            let turn = turns.get(piece).copied().unwrap_or(ship_turn);
            let felt = motion.felt(turn, lamp.pendant.pivot);
            lamp.pendant.hang_still(&mut lamp.swing, felt);
            lamp.turn = lamp_hang::turn(lamp.swing.hang());
        }

        self.lamp_placed.clear();
        self.lamp_placed.resize(count, None);
        for (index, drawn) in &self.lamp_items {
            let lamp = &self.lamps[*index];
            if lamp.pendant.pivot.distance(eye) > far_cull::METRES {
                continue;
            }
            let on = self.lamp_on[*index];
            let at = *self.lamp_placed[*index]
                .get_or_insert_with(|| her.matrix(on) * lamp.pendant.turned(lamp.turn));
            let material = match (drawn.glows, lamp.pendant.lamp) {
                (Some(glows), Some(lit)) => glows[(her.glow)(lit).min(2)],
                (Some(glows), None) => glows[0],
                (None, _) => drawn.item.material,
            };
            out.push(DrawItem {
                transform: at * drawn.item.transform,
                material,
                ..drawn.item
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
            MeshHandle::placeholder(0),
            MaterialHandle::placeholder(0),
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
                glow: &|_| 2,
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

    /// Chandeliers hung from her deckhead 3 m up at so many x along her, each the fitting of
    /// the lamp of its number, an item each glowing as that lamp is lit.
    fn chandeliers(xs: &[f32]) -> Swinging {
        let mut pendants = Vec::new();
        let mut items = Vec::new();
        for (index, &x) in xs.iter().enumerate() {
            let place = Mat4::from_translation(Vec3::new(x, 3.0, 0.0));
            pendants.push(lamp_hang::chandelier(place, Some(index)));
            let item = DrawItem::new(
                MeshHandle::placeholder(0),
                MaterialHandle::placeholder(0),
                place,
            )
            .with_layers(LAYER_INSIDE);
            let glows = Some([
                MaterialHandle::placeholder(10),
                MaterialHandle::placeholder(11),
                MaterialHandle::placeholder(12),
            ]);
            items.push((index, LampItem { item, glows }));
        }
        Swinging::new(Vec::new()).with_lamps(pendants, items)
    }

    /// Her roll at a time of the match, degrees.
    fn rolled(seconds: f64) -> Mat4 {
        listed(8.0 * (seconds as f32 * 1.7).sin())
    }

    /// A frame of hers rolling, drawn at a time: told her poses to the tick at or after it (a
    /// frame is drawn between the last two ticks), drawn at the time's.
    fn rolling(swinging: &mut Swinging, seconds: f64, eye: Vec3) -> Vec<DrawItem> {
        let tick = (seconds * 30.0 - 1e-6).ceil();
        swinging.tick(tick as i32, tick / 30.0, &[rolled(tick / 30.0)]);
        let ship = rolled(seconds);
        let mut out = Vec::new();
        swinging.drawn(
            &Her {
                seconds: Some(seconds),
                ship,
                pieces: &[ship],
                piece_of: &|_| 0,
                eye,
                glow: &|lamp| lamp,
            },
            &mut out,
        );
        out
    }

    #[test]
    fn a_lamp_near_the_eye_swings_as_she_rolls_the_same_at_any_frame_rate() {
        let mut thirty = chandeliers(&[0.0]);
        let mut hundred_twenty = chandeliers(&[0.0]);
        let eye = Vec3::new(1.0, 1.6, 0.0);
        let mut most = 0f32;
        for frame in 0..300 {
            let seconds = 1.0 + frame as f64 / 30.0;
            rolling(&mut thirty, seconds, eye);
            // Both begun at the same time, then one drawn four times as often.
            let quarters = if frame == 0 { 4..=4 } else { 1..=4 };
            for quarter in quarters {
                rolling(
                    &mut hundred_twenty,
                    seconds - (4 - quarter) as f64 / 120.0,
                    eye,
                );
            }
            let (a, turn) = thirty.lamp(0).expect("it hangs");
            let (b, _) = hundred_twenty.lamp(0).expect("it hangs");
            assert!((a - b).length() < 1e-5, "frame {frame}: {a} against {b}");
            // How far off plumb to the world it hangs as she rolls.
            let world = rolled(seconds).to_scale_rotation_translation().1 * turn;
            most = most.max(
                (world * Vec3::NEG_Y)
                    .angle_between(Vec3::NEG_Y)
                    .to_degrees(),
            );
        }
        assert_eq!(thirty.lamp_counts(), (1, 1), "swung near the eye");
        assert!(most > 0.5, "swinging off plumb as she rolls: {most}");
        // Her roll shoves its deckhead, 3 m over her turn's middle, as well as leaning it.
        assert!(most < 20.0, "bounded: {most}");
    }

    #[test]
    fn at_rest_a_lamp_hangs_plumb_to_her_heel_near_the_eye_or_far() {
        let mut swinging = chandeliers(&[0.0, 80.0]);
        let ship = listed(12.0);
        let eye = ship.transform_point3(Vec3::new(1.0, 1.6, 0.0));
        let mut out = Vec::new();
        for frame in 0..90 {
            out = frame_lamps(&mut swinging, 1.0 + frame as f64 / 30.0, ship, eye);
        }
        assert_eq!(swinging.lamp_counts(), (2, 1), "the near one swung");
        for lamp in 0..2 {
            let (light, _) = swinging.lamp(lamp).expect("it hangs");
            let pivot = Vec3::new(lamp as f32 * 80.0, 3.0, 0.0);
            let off = ship.transform_point3(light) - ship.transform_point3(pivot);
            assert!(
                off.x.abs() < 1e-4 && off.z.abs() < 1e-4,
                "lamp {lamp}: {off}"
            );
            assert!(off.y < 0.0);
        }
        // Drawn as it hangs, glowing as its lamp is lit; the one far off not drawn.
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].material, MaterialHandle::placeholder(10));
        let (light, turn) = swinging.lamp(0).expect("it hangs");
        let drawn = out[0]
            .transform
            .transform_point3(-Vec3::Y * lamp_hang::CHANDELIER_LIGHT);
        assert!((drawn - ship.transform_point3(light)).length() < 1e-5);
        assert!(turn != Quat::IDENTITY, "turned off her deckhead's square");
    }

    #[test]
    fn a_caged_fitting_stands_still_on_her_wall_as_she_rolls_its_bulb_lit_as_its_lamp_is() {
        // On a wall at x 0, standing out toward +z, its lamp the third of hers.
        let place = Mat4::from_translation(Vec3::new(0.0, 2.0, -1.0));
        let caged = Pendant {
            lamp: Some(2),
            fitting: lamp_hang::Fitting::Caged(place),
            pivot: Vec3::new(0.0, 2.0, -1.0),
            light: Vec3::new(0.0, 2.0, -0.9),
            cord: 0.0,
            length: 0.0,
        };
        let item = DrawItem::new(
            MeshHandle::placeholder(0),
            MaterialHandle::placeholder(0),
            place,
        );
        let glows = Some([
            MaterialHandle::placeholder(10),
            MaterialHandle::placeholder(11),
            MaterialHandle::placeholder(12),
        ]);
        let mut swinging =
            Swinging::new(Vec::new()).with_lamps(vec![caged], vec![(0, LampItem { item, glows })]);
        let eye = Vec3::new(1.0, 1.6, 0.0);
        let mut out = Vec::new();
        for frame in 0..90 {
            out = rolling(&mut swinging, 1.0 + frame as f64 / 30.0, eye);
            let (light, turn) = swinging.lamp(2).expect("its lamp lit where it is");
            assert_eq!(turn, Quat::IDENTITY, "frame {frame}: square to her wall");
            assert_eq!(light, Vec3::new(0.0, 2.0, -0.9));
        }
        assert_eq!(out.len(), 1);
        let ship = rolled(1.0 + 89.0 / 30.0);
        assert!((out[0].transform - ship * place).abs_diff_eq(Mat4::ZERO, 1e-5));
        assert_eq!(
            out[0].material,
            MaterialHandle::placeholder(12),
            "lit as its lamp is"
        );
    }

    fn frame_lamps(swinging: &mut Swinging, seconds: f64, ship: Mat4, eye: Vec3) -> Vec<DrawItem> {
        let mut out = Vec::new();
        let tick = (seconds * 30.0).floor();
        swinging.tick(tick as i32, tick / 30.0, &[ship]);
        swinging.drawn(
            &Her {
                seconds: Some(seconds),
                ship,
                pieces: &[ship],
                piece_of: &|_| 0,
                eye,
                glow: &|lamp| lamp,
            },
            &mut out,
        );
        out
    }
}
