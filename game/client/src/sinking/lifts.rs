//! Her lifts in motion (ADR 0392): cars, ropes, gates and hands near the eye, each car's lamp.

use super::scene::{piece_matrix, standing, Eye};
use super::SinkingPlan;
use crate::her_lights::ids;
use crate::kit::Finishes;
use crate::photometry;
use crate::seen::Seen;
use drawing::lift_look::{self, Moment, Shaft, LAMP, MOVING};
use drawing::paint::Finish;
use drawing::{lamp_places, ship_lamps};
use glam::{Mat4, Vec3};
use shoal_render::{
    lumens_to_candela, DrawItem, LightKind, LightShadow, LocalLight, MaterialHandle, MeshHandle,
    Renderer, LAYER_INSIDE,
};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_power::Power;

/// Metres from the eye along her decks a lift is still drawn moving.
const REACH: f32 = 30.0;
/// A landing's gates are drawn for an eye this far over or under one stood on it.
const DECKS: f64 = 3.3;
const EYE: f64 = 1.6;
/// A car's lamp, dimmer than a room's: its walls are near and white.
const LUMENS: f32 = 380.0;
const RANGE: f32 = 5.0;
/// Its bowl's radius in tools/models/lifts.py.
const BOWL: f32 = 0.137;
/// A lamp's shadow is drawn again once its car has gone this far.
const REDRAW: f64 = 0.02;

/// One of `MOVING`, where it is in the world, and what its car's lamp is lit by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftShown {
    pub part: usize,
    pub at: Mat4,
    pub lit: Power,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarLamp {
    pub lift: usize,
    pub at: Vec3,
    pub lit: Power,
    pub shadow: LightShadow,
}

/// Where a car's lamp's shadow was last drawn from.
#[derive(Clone, Copy, Debug, Default)]
struct DrawnFrom {
    floor: f64,
    shut: f64,
    version: u64,
}

pub struct Lifts {
    shafts: Vec<Option<Shaft>>,
    drawn: Vec<DrawnFrom>,
    pub shown: Vec<LiftShown>,
    pub lamps: Vec<CarLamp>,
}

impl Lifts {
    pub fn new(layout: &ShipLayout) -> Lifts {
        let shafts = lift_look::shafts(layout);
        Lifts {
            drawn: vec![DrawnFrom::default(); shafts.len()],
            shafts,
            shown: Vec::new(),
            lamps: Vec::new(),
        }
    }

    pub fn place(
        &mut self,
        plan: Option<&SinkingPlan>,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        eye: &Eye,
    ) {
        self.shown.clear();
        self.lamps.clear();
        let poses = then.pose.lifts.iter().zip(&now.pose.lifts);
        for (lift, (shaft, (&was, &is))) in self.shafts.iter().zip(poses).enumerate() {
            let Some(shaft) = shaft else {
                continue;
            };
            let along = shaft.gate.x;
            let on = plan.map_or(0, |plan| plan.along(&standing(now), along));
            let ship = piece_matrix(then, now, on, alpha);
            let eye = ship.inverse().transform_point3(eye.at);
            let away = shaft.centre(eye.y as f64) - eye;
            if away.length() > REACH {
                continue;
            }

            let moment = Moment {
                was,
                is,
                along: alpha,
            };
            let floor = moment.floor();
            let lit = power(now, shaft, floor);
            let near = |landing: f64| (landing + EYE - eye.y as f64).abs() < DECKS;
            let shown = &mut self.shown;
            shaft.moving(&moment, near, |part, place| {
                if let Some(part) = MOVING.iter().position(|&name| name == part) {
                    let at = ship * place;
                    shown.push(LiftShown { part, at, lit });
                }
            });

            if lit == Power::Dark {
                continue;
            }
            let drawn = &mut self.drawn[lift];
            let shut = was.shut + (is.shut - was.shut) * alpha;
            if (floor - drawn.floor).abs() >= REDRAW || (shut - drawn.shut).abs() >= REDRAW {
                *drawn = DrawnFrom {
                    floor,
                    shut,
                    version: drawn.version + 1,
                };
            }
            let (_, turn, _) = ship.to_scale_rotation_translation();
            self.lamps.push(CarLamp {
                lift,
                at: ship.transform_point3(shaft.centre(floor + LAMP)),
                lit,
                shadow: LightShadow {
                    frame: turn,
                    version: drawn.version,
                    people: false,
                },
            });
        }
    }

    pub fn lights(&self) -> impl Iterator<Item = LocalLight> + '_ {
        self.lamps.iter().map(|lamp| {
            let (colour, share) = match lamp.lit {
                Power::Main => (Vec3::ONE, 1.0),
                _ => (ship_lamps::EMERGENCY, photometry::emergency_share()),
            };
            LocalLight {
                id: ids::car(lamp.lift),
                kind: LightKind::Point,
                position: lamp.at,
                direction: Vec3::NEG_Y,
                color: photometry::lamp_colour() * colour,
                intensity: lumens_to_candela(LUMENS * share),
                range: RANGE,
                radius: BOWL,
                shadow: Some(lamp.shadow),
                layers: LAYER_INSIDE,
                bounces: true,
            }
        })
    }
}

/// What lights a car: her cell's power at the landing it is nearest.
fn power(now: &Seen, shaft: &Shaft, floor: f64) -> Power {
    let nearest = (shaft.landings.iter())
        .copied()
        .min_by(|a, b| (a - floor).abs().total_cmp(&(b - floor).abs()));
    let middle = shaft.cell.get_center();
    let at = sim::Vec3::new(middle.x, nearest.unwrap_or(floor) + 0.1, middle.y);
    Power::from_i32(now.pose.lit_at(at)).unwrap_or(Power::Main)
}

/// `MOVING`'s models on the GPU.
pub struct LiftLooks {
    parts: Vec<Vec<(Finish, MeshHandle, MaterialHandle)>>,
    /// A bowl on her emergency power, then on her generators'.
    bowls: Option<[MaterialHandle; 2]>,
}

impl LiftLooks {
    pub fn new(r: &mut Renderer, finishes: Option<&Finishes>) -> LiftLooks {
        let Some(finishes) = finishes else {
            return LiftLooks {
                parts: Vec::new(),
                bowls: None,
            };
        };
        let parts = MOVING
            .iter()
            .map(|name| {
                let Some(part) = finishes.kit.part(name) else {
                    log::warn!("sinking: no {name} in the kit, her lifts drawn without it");
                    return Vec::new();
                };
                (finishes.kit.at(part).pieces.iter())
                    .map(|piece| {
                        let mesh = r.add_mesh_slices(&piece.vertices, &piece.indices);
                        let casts = !matches!(piece.finish, Finish::Opal | Finish::Clear);
                        (piece.finish, mesh, finishes.material(piece.finish, casts))
                    })
                    .collect()
            })
            .collect();
        let glass = photometry::lamp_glass(photometry::disc(BOWL));
        let bowls = glass.map(|emissive| {
            let mut desc = (r.material_desc(finishes.material(Finish::Opal, false))).clone();
            desc.emissive = emissive * (LUMENS / lamp_places::LUMENS);
            r.add_material(&desc)
        });
        LiftLooks {
            parts,
            bowls: Some(bowls),
        }
    }

    pub fn items(&self, lifts: &Lifts, out: &mut Vec<DrawItem>) {
        let layers = crate::draw_layers::layers(true);
        for shown in &lifts.shown {
            let Some(parts) = self.parts.get(shown.part) else {
                continue;
            };
            out.extend(parts.iter().map(|&(finish, mesh, material)| {
                let material = match (finish, shown.lit, self.bowls) {
                    (Finish::Opal, Power::Main, Some(bowls)) => bowls[1],
                    (Finish::Opal, Power::Emergency, Some(bowls)) => bowls[0],
                    _ => material,
                };
                DrawItem::new(mesh, material, shown.at).with_layers(layers)
            }));
        }
    }

    pub fn free(&mut self, r: &mut Renderer) {
        for (_, mesh, _) in self.parts.drain(..).flatten() {
            r.remove_mesh(mesh);
        }
        for bowl in self.bowls.take().into_iter().flatten() {
            r.remove_material(bowl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sinking::tests::{config, seen};

    /// Before her middle first-class lift on C deck, in the world.
    fn before_the_gates(seen: &Seen) -> Eye {
        let ship = piece_matrix(seen, seen, 0, 0.0);
        Eye {
            at: ship.transform_point3(Vec3::new(39.0, 1.6, 0.0)),
            looking: Vec3::NEG_X,
            seat: None,
        }
    }

    #[test]
    fn her_cars_ride_between_two_ticks_and_only_near_gates_are_drawn() {
        let config = config("titanic", 2, false);
        let schedule = config.schedule();
        let mut lifts = Lifts::new(&config.ship);
        assert_eq!(lifts.shafts.iter().flatten().count(), 4);
        let tick = (0..600)
            .find(|&tick| schedule.pose_at(tick).lifts[0].landing.is_none())
            .expect("one under way");
        let (then, now) = (seen(&schedule, tick), seen(&schedule, tick + 1));
        lifts.place(None, &then, &now, 0.5, &before_the_gates(&now));
        let cars: Vec<_> = (lifts.shown.iter())
            .filter(|shown| MOVING[shown.part] == "lift_car")
            .collect();
        assert_eq!(cars.len(), 3, "not the second class's, far aft");
        let ship = piece_matrix(&then, &now, 0, 0.5);
        let floor = (ship.inverse() * cars[0].at).w_axis.y as f64;
        let (low, high) = (then.pose.lifts[0].floor, now.pose.lifts[0].floor);
        assert!((floor - (low + high) * 0.5).abs() < 1e-3, "midway: {floor}");
        let leaves = (lifts.shown.iter())
            .filter(|shown| MOVING[shown.part] == "lift_leaf")
            .count();
        assert_eq!(
            leaves,
            3 * 3 * 2,
            "its own deck's, the one over, the one under"
        );
        assert_eq!(lifts.lights().count(), 3);
    }

    #[test]
    fn a_lamps_shadow_is_drawn_again_only_as_its_car_or_its_gate_goes() {
        let config = config("titanic", 2, false);
        let schedule = config.schedule();
        let mut lifts = Lifts::new(&config.ship);
        let versions = |lifts: &mut Lifts, tick: i32| {
            let now = seen(&schedule, tick);
            lifts.place(None, &now, &now, 0.0, &before_the_gates(&now));
            let lamp = lifts.lamps.iter().find(|lamp| lamp.lift == 0);
            lamp.expect("lit").shadow.version
        };
        let still = |tick: i32| {
            let lift = schedule.pose_at(tick).lifts[0];
            lift.landing.is_some() && lift.shut == 0.0
        };
        let open = (0..600)
            .find(|&tick| still(tick) && still(tick + 5))
            .expect("one stood open");
        let first = versions(&mut lifts, open);
        assert_eq!(versions(&mut lifts, open + 5), first, "nothing moved");
        let gone = (open..open + 400).find(|&t| !still(t)).expect("it shuts");
        assert!(versions(&mut lifts, gone + 5) > first);
    }
}
