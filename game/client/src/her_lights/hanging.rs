//! Her lamps' fittings, swung near the eye as her motion pulls them, lit as their lamps are.

use super::lamps::Lamps;
use super::photometry;
use crate::kit::{KitGpu, ModelKit, PieceKey};
use crate::swinging::{Felt, Rolling, HUNG_A_FRAME, NEAR};
use drawing::far_cull;
use drawing::grand_stair::Flame;
use drawing::hall_suites::HallLamp;
use drawing::hinge_swing::Advance;
use drawing::lamp_hang::{self, Pendant};
use drawing::lamp_places::GLOBE_RADIUS;
use drawing::lamp_swing::{self, LampSwing};
use drawing::paint::Finish;
use glam::{Mat4, Quat, Vec3};
use shoal_render::{DrawItem, MaterialHandle, Renderer};
use std::collections::BTreeMap;

/// In her ship space as it hangs plumb to her deckhead.
#[derive(Clone, Copy, Debug)]
pub struct LampItem {
    pub item: DrawItem,
    /// Dark, emergency, generator (by `Power`'s number).
    pub glows: Option<[MaterialHandle; 3]>,
}

struct Pendulum {
    pendant: Pendant,
    swing: LampSwing,
    near: bool,
    turn: Quat,
}

pub struct Hanging {
    lamps: Vec<Pendulum>,
    items: Vec<(usize, LampItem)>,
    by_lamp: BTreeMap<usize, usize>,
    felt: Felt,
    cursor: usize,
    on: Vec<usize>,
    placed: Vec<Option<Mat4>>,
}

impl Hanging {
    pub fn new(pendants: Vec<Pendant>, items: Vec<(usize, LampItem)>) -> Hanging {
        let by_lamp = pendants
            .iter()
            .enumerate()
            .filter_map(|(index, pendant)| Some((pendant.lamp?, index)))
            .collect();
        let lamps = pendants
            .into_iter()
            .map(|pendant| Pendulum {
                swing: pendant.swing(),
                pendant,
                near: false,
                turn: Quat::IDENTITY,
            })
            .collect();
        Hanging {
            lamps,
            items,
            by_lamp,
            felt: Felt::default(),
            cursor: 0,
            on: Vec::new(),
            placed: Vec::new(),
        }
    }

    /// Hung still, her motion so far unfelt.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        for lamp in &mut self.lamps {
            lamp.swing = lamp.pendant.swing();
            lamp.near = false;
            lamp.turn = Quat::IDENTITY;
        }
        self.felt = Felt::default();
        self.cursor = 0;
    }

    /// None casts a shadow: each hangs about a light. On the render thread.
    pub fn sew(
        r: &mut Renderer,
        gpu: &mut KitGpu,
        kit: &ModelKit,
        lamps: &Lamps,
        halls: &[(&'static HallLamp, Mat4)],
        flames: &[Flame],
    ) -> Hanging {
        let globe = kit.part(drawing::lamp_fittings::GLOBE);
        let chandelier = kit.part(drawing::public_fittings::CHANDELIER);
        let caged = kit.part(drawing::lamp_fittings::CAGED);
        let cord = kit.part(lamp_hang::CORD_PART);
        let mut pendants = lamp_hang::pendants(lamps.planned(), halls);
        // Her caged fittings drawn with them, still, their bulbs lit as their lamps are.
        let hung: std::collections::HashSet<usize> =
            pendants.iter().filter_map(|p| p.lamp).collect();
        pendants.extend(
            lamps
                .planned()
                .iter()
                .enumerate()
                .filter(|(index, _)| !hung.contains(index))
                .filter_map(|(index, lamp)| lamp_hang::caged(index, lamp)),
        );
        let burning = |flame| lamp_hang::burning(lamps.planned(), flame);
        pendants.extend(flames.iter().map(burning));
        let part_of = |fitting: lamp_hang::Fitting| match fitting {
            lamp_hang::Fitting::Globe => globe,
            lamp_hang::Fitting::Chandelier(_) => chandelier,
            lamp_hang::Fitting::Caged(_) => caged,
            lamp_hang::Fitting::Burning(part, _) => kit.part(part),
        };
        pendants.retain(|p| part_of(p.fitting).is_some());
        let [emergency, generator] = photometry::lamp_glass(photometry::disc(GLOBE_RADIUS as f32));
        let glows = [
            gpu.material(Finish::Opal, false),
            gpu.glowing(r, kit, Finish::Opal, emergency),
            gpu.glowing(r, kit, Finish::Opal, generator),
        ];
        // A caged fitting's bulb glows behind its well glass as a globe does.
        let bulbs = [
            gpu.material(Finish::Glow, false),
            gpu.glowing(r, kit, Finish::Glow, emergency),
            gpu.glowing(r, kit, Finish::Glow, generator),
        ];
        let layers = crate::fitted::layers(true);
        let mut items = Vec::new();
        for (at, pendant) in pendants.iter().enumerate() {
            let part = part_of(pendant.fitting).expect("a part the kit has");
            let place = pendant.fitting();
            let mirrored = place.determinant() < 0.0;
            for (index, piece) in kit.at(part).pieces.iter().enumerate() {
                let key = PieceKey {
                    part: part as u32,
                    piece: index as u32,
                    mirrored,
                };
                let mesh = gpu.mesh(r, kit, key);
                let item = DrawItem::new(mesh, gpu.material(piece.finish, false), place)
                    .with_layers(layers);
                let glows = match piece.finish {
                    Finish::Opal => Some(glows),
                    Finish::Glow => Some(bulbs),
                    _ => None,
                };
                items.push((at, LampItem { item, glows }));
            }
            if let (Some(cord), Some(place)) = (cord, pendant.cord()) {
                for index in 0..kit.at(cord).pieces.len() {
                    let key = PieceKey {
                        part: cord as u32,
                        piece: index as u32,
                        mirrored: false,
                    };
                    let mesh = gpu.mesh(r, kit, key);
                    let item = DrawItem::new(mesh, gpu.material(Finish::Brass, false), place)
                        .with_layers(layers)
                        .with_wire(true);
                    items.push((at, LampItem { item, glows: None }));
                }
            }
        }
        Hanging::new(pendants, items)
    }

    pub fn len(&self) -> usize {
        self.lamps.len()
    }

    /// All, and those swung now.
    #[cfg(any(test, feature = "dev"))]
    pub fn counts(&self) -> (usize, usize) {
        (
            self.lamps.len(),
            self.lamps.iter().filter(|l| l.near).count(),
        )
    }

    /// In its piece's space, and its turn off plumb to her deckhead.
    pub fn lamp(&self, lamp: usize) -> Option<(Vec3, Quat)> {
        let hung = &self.lamps[*self.by_lamp.get(&lamp)?];
        Some((hung.pendant.light_at(hung.turn), hung.turn))
    }

    /// `glow`: the power each lamp is shown on now (`Power`'s number).
    pub fn drawn(&mut self, her: &Rolling, glow: impl Fn(usize) -> usize, out: &mut Vec<DrawItem>) {
        if let Some((tick, seconds, pieces)) = &her.told {
            self.felt.tick(*tick, *seconds, pieces);
        }
        let count = self.lamps.len();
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
            self.lamps
                .iter()
                .map(|lamp| (her.piece_of)(lamp.pendant.pivot.x)),
        );
        for (lamp, &piece) in self.lamps.iter_mut().zip(&self.on) {
            let pivot = lamp.pendant.pivot;
            if !lamp.pendant.swings() || pivot.distance(eye) >= NEAR {
                lamp.near = false;
                continue;
            }
            let motion = self.felt.motion(piece);
            let drawn = turns.get(piece).copied().unwrap_or(ship_turn);
            match advance {
                Some(Advance::Steps(steps)) if lamp.near => {
                    for back in (0..steps).rev() {
                        let turn = motion
                            .turn_at(self.felt.seconds_back(back))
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

        for _ in 0..count.min(HUNG_A_FRAME) {
            let index = self.cursor;
            self.cursor = (self.cursor + 1) % count;
            let lamp = &mut self.lamps[index];
            if lamp.near || !lamp.pendant.swings() {
                continue;
            }
            let piece = self.on[index];
            let motion = self.felt.motion(piece);
            let turn = turns.get(piece).copied().unwrap_or(ship_turn);
            let felt = motion.felt(turn, lamp.pendant.pivot);
            lamp.pendant.hang_still(&mut lamp.swing, felt);
            lamp.turn = lamp_hang::turn(lamp.swing.hang());
        }

        self.placed.clear();
        self.placed.resize(count, None);
        for (index, drawn) in &self.items {
            let lamp = &self.lamps[*index];
            if lamp.pendant.pivot.distance(eye) > far_cull::METRES {
                continue;
            }
            let on = self.on[*index];
            let at = *self.placed[*index]
                .get_or_insert_with(|| her.matrix(on) * lamp.pendant.turned(lamp.turn));
            let material = match (drawn.glows, lamp.pendant.lamp) {
                (Some(glows), Some(lit)) => glows[glow(lit).min(2)],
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
    use crate::swinging::tests::{listed, rolled};
    use shoal_render::{MeshHandle, LAYER_INSIDE};

    /// Hung 3 m up, each the fitting of the lamp of its number.
    fn chandeliers(xs: &[f32]) -> Hanging {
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
            items.push((
                index,
                LampItem {
                    item,
                    glows: Some(glows()),
                },
            ));
        }
        Hanging::new(pendants, items)
    }

    fn glows() -> [MaterialHandle; 3] {
        [10, 11, 12].map(MaterialHandle::placeholder)
    }

    /// Told the tick at or after `seconds`: a frame is drawn between the last two ticks.
    fn rolling(hanging: &mut Hanging, seconds: f64, eye: Vec3) -> Vec<DrawItem> {
        let tick = (seconds * 30.0 - 1e-6).ceil();
        let ship = rolled(seconds);
        let mut out = Vec::new();
        let her = Rolling {
            told: Some((tick as i32, tick / 30.0, vec![rolled(tick / 30.0)])),
            seconds: Some(seconds),
            ship,
            pieces: vec![ship],
            piece_of: Box::new(|_| 0),
            eye,
        };
        hanging.drawn(&her, |lamp| lamp, &mut out);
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
            let world = rolled(seconds).to_scale_rotation_translation().1 * turn;
            most = most.max(
                (world * Vec3::NEG_Y)
                    .angle_between(Vec3::NEG_Y)
                    .to_degrees(),
            );
        }
        assert_eq!(thirty.counts(), (1, 1), "swung near the eye");
        assert!(most > 0.5, "swinging off plumb as she rolls: {most}");
        // Her roll shoves its deckhead, 3 m over her turn's middle, as well as leaning it.
        assert!(most < 20.0, "bounded: {most}");
    }

    #[test]
    fn at_rest_a_lamp_hangs_plumb_to_her_heel_near_the_eye_or_far() {
        let mut hanging = chandeliers(&[0.0, 80.0]);
        let ship = listed(12.0);
        let eye = ship.transform_point3(Vec3::new(1.0, 1.6, 0.0));
        let mut out = Vec::new();
        for frame in 0..90 {
            let seconds = 1.0 + frame as f64 / 30.0;
            let tick = (seconds * 30.0).floor();
            out.clear();
            let her = Rolling {
                told: Some((tick as i32, tick / 30.0, vec![ship])),
                seconds: Some(seconds),
                ship,
                pieces: vec![ship],
                piece_of: Box::new(|_| 0),
                eye,
            };
            hanging.drawn(&her, |lamp| lamp, &mut out);
        }
        assert_eq!(hanging.counts(), (2, 1), "the near one swung");
        for lamp in 0..2 {
            let (light, _) = hanging.lamp(lamp).expect("it hangs");
            let pivot = Vec3::new(lamp as f32 * 80.0, 3.0, 0.0);
            let off = ship.transform_point3(light) - ship.transform_point3(pivot);
            assert!(
                off.x.abs() < 1e-4 && off.z.abs() < 1e-4,
                "lamp {lamp}: {off}"
            );
            assert!(off.y < 0.0);
        }
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].material, MaterialHandle::placeholder(10));
        let (light, turn) = hanging.lamp(0).expect("it hangs");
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
        let glows = Some(glows());
        let mut hanging = Hanging::new(vec![caged], vec![(0, LampItem { item, glows })]);
        let eye = Vec3::new(1.0, 1.6, 0.0);
        let mut out = Vec::new();
        for frame in 0..90 {
            out = rolling(&mut hanging, 1.0 + frame as f64 / 30.0, eye);
            let (light, turn) = hanging.lamp(2).expect("its lamp lit where it is");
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
}
