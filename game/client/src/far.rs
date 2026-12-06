//! Her indoor fittings left undrawn far from the eye (`drawing::far_cull`, Unity's FarCull).
//!
//! What stands in her rooms (items on her layer, not the open air's) is binned into cells of
//! CELL metres in her own space, each held by a FarCull as the box round its items. Every
//! frame the eye, taken into her space, says which cells are drawn. Her body and what stands
//! in the open air (railings, boats, funnels) are always drawn, so nothing opens up behind what
//! goes: her plating stands between the eye and every room far off.

use drawing::far_cull::FarCull;
use glam::{Mat4, Vec3};
use shoal_render::{DrawItem, Renderer, LAYER_INSIDE, LAYER_OPEN_AIR};
use std::collections::BTreeMap;

/// How big a cell of her rooms is, metres: well under FarCull's reach, so a cell goes whole.
pub const CELL: f32 = 12.0;

/// A cell's items and the box round them.
type Cell = (Vec<DrawItem>, Vec3, Vec3);

/// Her fittings in her own space, binned for culling.
pub struct FarFittings {
    /// Always drawn: what stands in the open air, binned by her length (x) alone.
    kept: Vec<(f32, Vec<DrawItem>)>,
    /// Each cell's middle along her and its items; held by `cull` in the same order.
    cells: Vec<(f32, Vec<DrawItem>)>,
    cull: FarCull,
}

impl FarFittings {
    /// Bins `items` (in her space); `sphere` gives a mesh's bounding sphere (centre, radius).
    pub fn new(items: Vec<DrawItem>, sphere: impl Fn(&DrawItem) -> (Vec3, f32)) -> Self {
        let mut open: BTreeMap<i32, Vec<DrawItem>> = BTreeMap::new();
        let mut binned: BTreeMap<(i32, i32, i32), Cell> = BTreeMap::new();
        for item in items {
            let indoors = item.layers & LAYER_INSIDE != 0 && item.layers & LAYER_OPEN_AIR == 0;
            let (centre, radius) = sphere(&item);
            if !indoors {
                open.entry((centre.x / CELL).floor() as i32)
                    .or_default()
                    .push(item);
                continue;
            }
            let at = (centre / CELL).floor();
            let key = (at.x as i32, at.y as i32, at.z as i32);
            let cell = binned
                .entry(key)
                .or_insert_with(|| (Vec::new(), Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)));
            cell.0.push(item);
            cell.1 = cell.1.min(centre - Vec3::splat(radius));
            cell.2 = cell.2.max(centre + Vec3::splat(radius));
        }
        let mut cull = FarCull::new();
        let mut cells = Vec::with_capacity(binned.len());
        for (_, (items, low, high)) in binned {
            cull.hold(low, high);
            cells.push(((low.x + high.x) * 0.5, items));
        }
        let kept = open
            .into_iter()
            .map(|(x, items)| ((x as f32 + 0.5) * CELL, items))
            .collect();
        FarFittings { kept, cells, cull }
    }

    /// Bins her fittings with the renderer's mesh bounds.
    pub fn of(r: &Renderer, items: Vec<DrawItem>) -> Self {
        Self::new(items, |item| {
            let s = r.mesh_sphere(item.mesh);
            let centre = item.transform.transform_point3(s.truncate());
            let scale = item
                .transform
                .x_axis
                .truncate()
                .length()
                .max(item.transform.y_axis.truncate().length())
                .max(item.transform.z_axis.truncate().length());
            (centre, s.w * scale)
        })
    }

    /// What is drawn from `eye` (world) with her at `ship`, placed in the world into `out`:
    /// each cell under `piece(x)`, the matrix of the piece of hers standing at her `x` (her
    /// whole matrix until she parts).
    pub fn drawn(
        &mut self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        eye: Vec3,
        out: &mut Vec<DrawItem>,
    ) {
        self.cull.show(ship.inverse().transform_point3(eye), None);
        let place = |at: Mat4| {
            move |item: &DrawItem| DrawItem {
                transform: at * item.transform,
                ..*item
            }
        };
        for (x, items) in &self.kept {
            out.extend(items.iter().map(place(piece(*x))));
        }
        for (index, (x, items)) in self.cells.iter().enumerate() {
            if !self.cull.is_off(index) {
                out.extend(items.iter().map(place(piece(*x))));
            }
        }
    }

    /// Cells held, and how many are undrawn now.
    pub fn counts(&self) -> (usize, usize) {
        (self.cull.count(), self.cull.culled())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_render::{MaterialHandle, MeshHandle};

    fn item(x: f32, layers: u32) -> DrawItem {
        DrawItem {
            mesh: MeshHandle(0),
            material: MaterialHandle(0),
            transform: Mat4::from_translation(Vec3::new(x, 0.0, 0.0)),
            layers,
        }
    }

    fn far(items: Vec<DrawItem>) -> FarFittings {
        FarFittings::new(items, |i| (i.transform.w_axis.truncate(), 0.5))
    }

    #[test]
    fn rooms_far_off_go_and_the_open_air_stays() {
        let mut f = far(vec![
            item(0.0, LAYER_INSIDE),
            item(200.0, LAYER_INSIDE),
            item(200.0, LAYER_OPEN_AIR),
            item(201.0, LAYER_OPEN_AIR | LAYER_INSIDE),
        ]);
        let mut out = Vec::new();
        f.drawn(Mat4::IDENTITY, |_| Mat4::IDENTITY, Vec3::ZERO, &mut out);
        let xs: Vec<f32> = out.iter().map(|i| i.transform.w_axis.x).collect();
        assert_eq!(xs, [200.0, 201.0, 0.0], "the far room's fitting goes");
        let mut parted = Vec::new();
        f.drawn(
            Mat4::IDENTITY,
            |x| Mat4::from_translation(Vec3::Y * if x > 100.0 { 5.0 } else { 0.0 }),
            Vec3::ZERO,
            &mut parted,
        );
        let ys: Vec<f32> = parted.iter().map(|i| i.transform.w_axis.y).collect();
        assert_eq!(
            ys,
            [5.0, 5.0, 0.0],
            "each cell under the piece it stands on"
        );
        assert_eq!(f.counts(), (2, 1));
    }

    #[test]
    fn the_eye_is_taken_into_her_space() {
        let mut f = far(vec![item(0.0, LAYER_INSIDE), item(200.0, LAYER_INSIDE)]);
        let ship = Mat4::from_translation(Vec3::new(-200.0, 0.0, 0.0));
        let mut out = Vec::new();
        // The eye at the world's origin stands at her x 200.
        f.drawn(ship, |_| ship, Vec3::ZERO, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].transform.w_axis.x, 0.0, "placed by her: 200 - 200");
    }
}
