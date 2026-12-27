//! Her lit panes (C3's LitPanes), a group to a cell, a material to a power (ADR 0042).

use super::Emission;
use crate::fitted::Gathered;
use crate::photometry;
use drawing::broken_glass::BrokenGlass;
use drawing::lit_panes;
use glam::{Mat4, Vec3};
use shoal_render::{DrawItem, MaterialDesc, MaterialHandle, Renderer};
use sim::ship_pose::ShipPose;
use sim::sinking::ship_power::Power;
use std::collections::BTreeMap;

/// Nits: a glow change too small to write the panes' materials again for.
pub const SETTLED: f32 = 0.05;

/// Items in her ship space, each with its middle's x; `along` how far those middles run.
struct Group {
    items: Vec<(f32, DrawItem)>,
    cell: i32,
    lowest: Vec3,
    along: (f32, f32),
}

impl Group {
    fn new(items: Vec<(f32, DrawItem)>, cell: i32, lowest: Vec3) -> Group {
        let along = items
            .iter()
            .fold((f32::MAX, f32::MIN), |(from, to), (x, _)| {
                (from.min(*x), to.max(*x))
            });
        Group {
            items,
            cell,
            lowest,
            along,
        }
    }
}

/// In her ship space.
struct Broken {
    items: Vec<DrawItem>,
    lowest: Vec3,
}

pub struct Panes {
    groups: Vec<Group>,
    /// By their openings' names.
    broken: BTreeMap<String, Broken>,
    glass: BrokenGlass,
    /// Her generator's, her emergency's and the day's alone, in `Power`'s order backwards.
    materials: [MaterialHandle; 3],
    written: Option<[Vec3; 3]>,
}

/// In her ship space: instances, baked corners, and what it set down apart in turn.
fn lowest(gathered: &Gathered) -> Option<Vec3> {
    let placed = gathered
        .instances
        .iter()
        .map(|instance| instance.place.w_axis.truncate());
    let baked = gathered
        .chunks
        .values()
        .flat_map(|chunk| chunk.vertices.iter().map(|v| Vec3::from(v.pos)));
    let deeper = gathered.aparts.values().filter_map(lowest);
    placed
        .chain(baked)
        .chain(deeper)
        .min_by(|a, b| a.y.total_cmp(&b.y))
}

impl Panes {
    /// `aparts` from `fitted::Fitted::aparts`; `lamplit` the kit's Finish::Lamplit.
    pub fn sew(
        r: &mut Renderer,
        aparts: &BTreeMap<String, Vec<DrawItem>>,
        gathered: &Gathered,
        lamplit: MaterialHandle,
    ) -> Panes {
        let mut groups = Vec::new();
        let mut broken = BTreeMap::new();
        for (name, items) in aparts {
            if !lit_panes::is_lit(name) {
                let lowest = gathered.aparts.get(name).and_then(lowest);
                if let (Some(lowest), false) = (lowest, items.is_empty()) {
                    let items = items.clone();
                    broken.insert(name.clone(), Broken { items, lowest });
                }
                continue;
            }
            let (Some(cell), Some(gathering)) =
                (lit_panes::cell_of(name), gathered.aparts.get(name))
            else {
                continue;
            };
            let Some(lowest) = lowest(gathering) else {
                continue;
            };
            if items.is_empty() {
                continue;
            }
            let middle = |item: &DrawItem| {
                let centre = r.mesh_sphere(item.mesh).truncate();
                item.transform.transform_point3(centre).x
            };
            let items = items.iter().map(|item| (middle(item), *item)).collect();
            groups.push(Group::new(items, cell, lowest));
        }
        let dark = MaterialDesc {
            emissive: Vec3::ZERO,
            ..r.material_desc(lamplit).clone()
        };
        let materials = [
            r.add_material(&dark),
            r.add_material(&dark),
            r.add_material(&dark),
        ];
        let glass = BrokenGlass::new(broken.keys().cloned());
        Panes {
            groups,
            broken,
            glass,
            materials,
            written: None,
        }
    }

    pub fn count(&self) -> usize {
        self.groups.len()
    }

    /// No pane: its materials 20, 21, 22 by power.
    #[cfg(test)]
    pub fn placeholder() -> Panes {
        Panes {
            groups: Vec::new(),
            broken: BTreeMap::new(),
            glass: BrokenGlass::new(std::iter::empty::<String>()),
            materials: [20, 21, 22].map(MaterialHandle::placeholder),
            written: None,
        }
    }

    /// `mains`: 1 but at the end of a night's sinking; none once settled.
    pub fn glow(&mut self, sun_degrees: f32, mains: f32) -> Vec<Emission> {
        let day = drawing::window_daylight::nits(sun_degrees);
        let glow = lit_panes::glow(day) * mains.clamp(0.0, 1.0);
        let day_glow = lit_panes::day_glow(day);
        let filament = photometry::lamp_colour();
        let glows = [Power::Main, Power::Emergency, Power::Dark]
            .map(|power| lit_panes::light(power, false, glow, day_glow, filament));
        let settled = self.written.is_some_and(|written| {
            written
                .iter()
                .zip(&glows)
                .all(|(a, b)| (*a - *b).abs().max_element() < SETTLED)
        });
        if settled {
            return Vec::new();
        }
        self.written = Some(glows);
        self.materials
            .iter()
            .zip(glows)
            .map(|(&material, glow)| Emission::Glow(material, glow))
            .collect()
    }

    /// None flooded, none glowing nothing, and none where her lamps no longer `burn` along her.
    pub fn drawn(
        &mut self,
        pose: &ShipPose,
        piece: impl Fn(f32) -> Mat4,
        burn: impl Fn(f32) -> bool,
        items: &mut Vec<DrawItem>,
    ) {
        self.glass.show(pose);
        for (name, broken) in &self.broken {
            if self.glass.is_broken(name) {
                let on = piece(broken.lowest.x);
                items.extend(broken.items.iter().map(|item| DrawItem {
                    transform: on * item.transform,
                    ..*item
                }));
            }
        }

        let Some(written) = self.written else {
            return;
        };
        for group in &self.groups {
            let at = drawing::axes::to_sim(group.lowest);
            let power = lit_panes::power_of(pose, group.cell, at);
            let tier = match power {
                Power::Main => 0,
                Power::Emergency => 1,
                Power::Dark if lit_panes::flooded(pose, group.cell, at) => continue,
                Power::Dark => 2,
            };
            if written[tier].max_element() <= 0.0 {
                continue;
            }
            // Her pieces are stretches along her: both ends on one, so is all between.
            let (aft, fore) = (piece(group.along.0), piece(group.along.1));
            let whole = aft == fore;
            let lit = group.items.iter().filter(|(x, _)| burn(*x));
            items.extend(lit.map(|(x, item)| DrawItem {
                transform: if whole { aft } else { piece(*x) } * item.transform,
                material: self.materials[tier],
                ..*item
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_render::MeshHandle;

    /// No lit room behind; one porthole that can break, at x 4.
    fn view() -> Panes {
        let item = DrawItem::new(
            MeshHandle::placeholder(3),
            MaterialHandle::placeholder(7),
            Mat4::IDENTITY,
        );
        let mut broken = BTreeMap::new();
        broken.insert(
            "port_3".to_string(),
            Broken {
                items: vec![item],
                lowest: Vec3::new(4.0, 1.0, 2.0),
            },
        );
        Panes {
            groups: Vec::new(),
            glass: BrokenGlass::new(broken.keys().cloned()),
            broken,
            materials: [MaterialHandle::placeholder(0); 3],
            written: None,
        }
    }

    fn pose(opened: i32) -> ShipPose {
        let mut pose = ShipPose::new(0.0, 0.0, 0.0, sim::transform3d::Transform3D::IDENTITY);
        pose.opened.insert("port_3".to_string(), opened);
        pose
    }

    #[test]
    fn a_pane_given_way_is_drawn_broken_on_her_piece_and_mended_by_a_pose_before() {
        let mut view = view();
        let piece = |x: f32| Mat4::from_translation(Vec3::new(x, 0.0, 0.0));
        let mut items = Vec::new();
        view.drawn(&pose(1), piece, |_| true, &mut items);
        assert!(items.is_empty(), "only leaking: whole");
        view.drawn(&pose(2), piece, |_| true, &mut items);
        assert_eq!(items.len(), 1, "given way: broken");
        assert_eq!(items[0].mesh, MeshHandle::placeholder(3));
        assert_eq!(items[0].transform, piece(4.0));
        items.clear();
        view.drawn(&pose(0), piece, |_| true, &mut items);
        assert!(items.is_empty(), "a pose before it mends it");
    }

    #[test]
    fn a_cell_cut_by_her_break_has_its_panes_on_either_piece() {
        let pane = |x: f32| {
            let at = Mat4::from_translation(Vec3::new(x, 2.0, 0.0));
            let mesh = MeshHandle::placeholder(1);
            (x, DrawItem::new(mesh, MaterialHandle::placeholder(7), at))
        };
        let mut view = view();
        let panes = vec![pane(10.0), pane(40.0), pane(90.0)];
        view.groups = vec![Group::new(panes, 0, Vec3::new(10.0, 2.0, 0.0))];
        view.written = Some([Vec3::ONE; 3]);
        let mut heights = |piece: &dyn Fn(f32) -> Mat4, burn: &dyn Fn(f32) -> bool| {
            let mut items = Vec::new();
            view.drawn(&pose(0), piece, burn, &mut items);
            let ys: Vec<f32> = items.iter().map(|i| i.transform.w_axis.y).collect();
            ys
        };
        let whole = heights(&|_| Mat4::from_translation(Vec3::Y), &|_| true);
        assert_eq!(whole, [3.0, 3.0, 3.0], "whole, all of them with her");
        // She parts at x 50, her fore piece 20 m down.
        let parts = |x: f32| Mat4::from_translation(Vec3::Y * if x > 50.0 { -20.0 } else { 0.0 });
        assert_eq!(
            heights(&parts, &|_| true),
            [2.0, 2.0, -18.0],
            "the pane fore of the cut goes down"
        );
        assert_eq!(
            heights(&parts, &|x| x < 20.0),
            [2.0],
            "no pane where her lamps are out"
        );
    }

    #[test]
    fn her_panes_glow_by_night_dark_with_her_mains_and_are_written_once_settled() {
        let mut view = view();
        let night = view.glow(-20.0, 1.0);
        let lit = |glows: &[Emission], tier: usize| match glows[tier] {
            Emission::Glow(_, glow) => glow.max_element(),
            Emission::Ports(..) => panic!("a pane's glow"),
        };
        assert_eq!(night.len(), 3);
        assert!(lit(&night, 0) > lit(&night, 1) && lit(&night, 1) > 0.0);
        assert!(
            view.glow(-20.0, 1.0).is_empty(),
            "settled: not written again"
        );
        let out = view.glow(-20.0, 0.0);
        assert_eq!((lit(&out, 0), lit(&out, 1)), (0.0, 0.0), "her mains out");
    }
}
