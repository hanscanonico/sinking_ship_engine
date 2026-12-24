//! Her boilers' coals (ADR 0469): what glows in a front, and the flames in one standing open.

use super::scene::FireShown;
use crate::intro::blaze::Blaze;
use crate::kit::Finishes;
use drawing::furnace_fires::COALS;
use drawing::machinery_fittings::{FIRED_FRONT, FRONT};
use drawing::paint::Finish;
use drawing::sprites::Sprite;
use glam::{Vec3, Vec4};
use shoal_render::{DrawItem, MaterialDesc, MaterialHandle, MeshHandle, Renderer};

/// Shades of a fire going out, for a material is one brightness.
const STEPS: usize = 16;
/// Metres from the eye flames are drawn within.
const FLAMES_SEEN: f32 = 20.0;
/// In a front's open door (machinery.py's `fired_door`): out of it, up, across.
const FLAMES: Blaze = Blaze {
    at: [0.088, 1.56, 0.0],
    reach: [0.008, 0.02, 0.2],
    high: 0.17,
    bright: 14.0,
};

pub struct Coals {
    /// By the kit's front they lie in.
    beds: Vec<(&'static str, Vec<MeshHandle>)>,
    /// From a `STEPS`th of the whole fire to all of it.
    glows: Vec<MaterialHandle>,
}

impl Coals {
    pub fn new(r: &mut Renderer, finishes: Option<&Finishes>) -> Coals {
        let glows = (1..=STEPS).map(|step| {
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(0.02, 0.018, 0.017, 1.0),
                roughness: 0.9,
                emissive: COALS * (step as f32 / STEPS as f32),
                casts_shadow: false,
                ..Default::default()
            })
        });
        let glows = glows.collect();
        let kit = finishes.map(|finishes| &finishes.kit);
        let beds = [FRONT, FIRED_FRONT]
            .into_iter()
            .filter_map(|name| Some((name, kit?.at(kit?.part(name)?))))
            .map(|(name, part)| {
                let burning = (part.pieces.iter()).filter(|piece| piece.finish == Finish::Fire);
                // Every front is stood mirrored (`fittings::stand_scaled`).
                let meshes = burning.map(|piece| {
                    let (vertices, indices) = piece.mirrored();
                    r.add_mesh_slices(&vertices, &indices)
                });
                (name, meshes.collect())
            })
            .collect();
        Coals { beds, glows }
    }

    pub fn materials(&self) -> &[MaterialHandle] {
        &self.glows
    }

    pub fn take_meshes(&mut self) -> impl Iterator<Item = MeshHandle> + '_ {
        self.beds.drain(..).flat_map(|(_, bed)| bed)
    }

    pub fn items(&self, fires: &[FireShown], out: &mut Vec<DrawItem>) {
        for fire in fires {
            let Some((at, part)) = fire.front else {
                continue;
            };
            let glow = self.glows[step_of(fire.level)];
            let beds = self.beds.iter().filter(|(front, _)| *front == part);
            out.extend(beds.flat_map(|(_, bed)| bed).map(|&mesh| {
                DrawItem::new(mesh, glow, at).with_layers(crate::fitted::layers(true))
            }));
        }
    }
}

/// The nearest of the glows; a fire that burns at all is seen to.
fn step_of(level: f32) -> usize {
    ((level * STEPS as f32).round() as usize).clamp(1, STEPS) - 1
}

pub fn flames(fires: &[FireShown], eye: Vec3, seconds: f64, out: &mut Vec<Sprite>) {
    for fire in fires {
        let Some((at, _)) = fire.front.filter(|&(_, part)| part == FIRED_FRONT) else {
            continue;
        };
        if fire.mouth.distance(eye) > FLAMES_SEEN {
            continue;
        }
        let first = out.len();
        let own = seconds + fire.fire as f64 * 0.61;
        FLAMES.grains(
            (own, fire.level),
            |p| at.transform_point3(Vec3::new(p.z, p.y, p.x)),
            out,
        );
        out[first..]
            .iter_mut()
            .for_each(|tongue| tongue.inside = true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;

    fn fire(part: &'static str, level: f32) -> FireShown {
        FireShown {
            fire: 0,
            level,
            mouth: Vec3::new(0.0, 1.5, 0.25),
            out: Vec3::Z,
            wash: Vec3::Z,
            front: Some((Mat4::IDENTITY, part)),
        }
    }

    #[test]
    fn flames_stand_in_an_open_door_near_the_eye_and_nowhere_else() {
        let seen = |fire: FireShown, eye: Vec3| {
            let mut out = Vec::new();
            flames(&[fire], eye, 2.0, &mut out);
            out
        };
        let near = Vec3::new(0.0, 1.6, 3.0);
        let burning = seen(fire(FIRED_FRONT, 1.0), near);
        assert!(!burning.is_empty());
        for tongue in &burning {
            assert!(tongue.at.x.abs() < 0.27, "{:?}", tongue.at);
            assert!((1.5..1.85).contains(&tongue.at.y), "{:?}", tongue.at);
            // Behind the door's frame (FRAME in tools/models/machinery.py).
            assert!((0.074..0.112).contains(&tongue.at.z), "{:?}", tongue.at);
        }
        assert!(seen(fire(FRONT, 1.0), near).is_empty(), "shut");
        assert!(seen(fire(FIRED_FRONT, 0.0), near).is_empty(), "drowned");
        assert!(seen(fire(FIRED_FRONT, 1.0), near * 20.0).is_empty(), "far");
        let film = FireShown {
            front: None,
            ..fire(FIRED_FRONT, 1.0)
        };
        assert!(seen(film, near).is_empty(), "a film has its own");
    }

    #[test]
    fn a_fire_going_out_takes_every_shade_down_to_the_last() {
        assert_eq!((step_of(1.0), step_of(0.5)), (STEPS - 1, STEPS / 2 - 1));
        assert_eq!((step_of(0.001), step_of(1.5)), (0, STEPS - 1));
    }
}
