//! Where the sea meets her (ADR 0048): what the lit pass and the sea read of each other. The
//! frame group's bindings 34 to 36 (`sea_contact.wgsl`): a uniform of the sea's level and
//! cascades and of the hull afloat in it ([`HullAfloat`]: her plan at the waterline, how she
//! moves through the water and where the sea has stood on her), and the sea's displacement
//! cascades with a repeating sampler. Her plating reads the live sea's height there for its wet
//! band (`pbr.wgsl`'s `wetness`, an item `Wet::sea`), and the sea foams round her
//! (`ocean.wgsl`'s `hull_skirt`).

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

use crate::ocean::OceanSettings;
use crate::ocean_spectrum::{CASCADES, PATCHES, SIZE};

/// Stations along her the hull's plan is given at, evenly from her aft end to her fore end.
pub const HULL_STATIONS: usize = 32;
/// The most moments of her past the sea remembers.
pub const HULL_PAST: usize = 8;

/// A hull afloat as the sea meets it, given each frame (`Renderer::set_hull_afloat`). Her ship
/// space: x along her, y up, z across her, her middle line at z = 0.
#[derive(Clone, Debug, PartialEq)]
pub struct HullAfloat {
    /// The world to her ship space, this frame.
    pub to_hull: Mat4,
    /// Her ends, ship x: the stations run evenly between them.
    pub aft: f32,
    pub fore: f32,
    /// Per station: how far out her side stands at her waterline (0 where she has none), her
    /// sheer and her keel (ship y).
    pub half_breadth: [f32; HULL_STATIONS],
    pub sheer: [f32; HULL_STATIONS],
    pub keel: [f32; HULL_STATIONS],
    /// A world point of hers now to where it was `span` seconds ago: how she moves through the
    /// water (her settling, her heel and trim changing, her drift). Identity for none.
    pub moved: Mat4,
    pub span: f32,
    /// Her past, youngest first (at most HULL_PAST, more left out): an age in seconds, and a
    /// world point of hers now to where it stood that long ago. None, and her plating is wet
    /// only where the sea stands now.
    pub past: Vec<(f32, Mat4)>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SeaContactU {
    sea: [f32; 4],
    cascades: [[f32; 4]; CASCADES],
    to_hull: [[f32; 4]; 4],
    ends: [f32; 4],
    breadth: [[f32; 4]; HULL_STATIONS / 4],
    sheer: [[f32; 4]; HULL_STATIONS / 4],
    keel: [[f32; 4]; HULL_STATIONS / 4],
    moved: [[f32; 4]; 4],
    past_y: [[f32; 4]; HULL_PAST],
    past_age: [[f32; 4]; HULL_PAST / 4],
}

fn packed(values: &[f32; HULL_STATIONS]) -> [[f32; 4]; HULL_STATIONS / 4] {
    let mut out = [[0.0; 4]; HULL_STATIONS / 4];
    for (k, v) in values.iter().enumerate() {
        out[k / 4][k % 4] = if v.is_finite() { *v } else { 0.0 };
    }
    out
}

/// The uniform for a frame: the sea drawn (or none: its mean level 0, nothing read off the
/// cascades) and the hull afloat in it (or none).
pub(crate) fn uniform(sea: Option<&OceanSettings>, hull: Option<&HullAfloat>) -> SeaContactU {
    let (level, drawn, height) = match sea {
        Some(o) => (o.sea_level, 1.0, o.spectrum().significant_height),
        None => (0.0, 0.0, 0.0),
    };
    let mut u = SeaContactU {
        sea: [level, drawn, height, 0.0],
        cascades: PATCHES.map(|p| [1.0 / p, p / SIZE as f32, 0.0, 0.0]),
        to_hull: Mat4::IDENTITY.to_cols_array_2d(),
        ends: [0.0, 1.0, 0.0, 0.0],
        breadth: [[0.0; 4]; HULL_STATIONS / 4],
        sheer: [[0.0; 4]; HULL_STATIONS / 4],
        keel: [[0.0; 4]; HULL_STATIONS / 4],
        moved: Mat4::IDENTITY.to_cols_array_2d(),
        past_y: [[0.0; 4]; HULL_PAST],
        past_age: [[0.0; 4]; HULL_PAST / 4],
    };
    let Some(h) = hull else {
        return u;
    };
    u.sea[3] = 1.0;
    u.to_hull = h.to_hull.to_cols_array_2d();
    let past = h.past.len().min(HULL_PAST);
    let span = if h.span > 1e-4 { 1.0 / h.span } else { 0.0 };
    u.ends = [h.aft, h.fore.max(h.aft + 1e-3), span, past as f32];
    u.breadth = packed(&h.half_breadth.map(|b| b.max(0.0)));
    u.sheer = packed(&h.sheer);
    u.keel = packed(&h.keel);
    u.moved = h.moved.to_cols_array_2d();
    for (k, (age, m)) in h.past.iter().take(past).enumerate() {
        // The world height of the point that long ago: the matrix's second row.
        u.past_y[k] = m.row(1).into();
        u.past_age[k / 4][k % 4] = age.max(0.0);
    }
    u
}

/// The uniform's buffer.
pub(crate) struct SeaContactGpu {
    pub uniform: wgpu::Buffer,
}

impl SeaContactGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sea contact"),
                size: std::mem::size_of::<SeaContactU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    pub fn write(
        &self,
        queue: &wgpu::Queue,
        sea: Option<&OceanSettings>,
        hull: Option<&HullAfloat>,
    ) {
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform(sea, hull)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn hull() -> HullAfloat {
        HullAfloat {
            to_hull: Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0)),
            aft: -100.0,
            fore: 120.0,
            half_breadth: [10.0; HULL_STATIONS],
            sheer: [18.0; HULL_STATIONS],
            keel: [0.0; HULL_STATIONS],
            moved: Mat4::from_translation(Vec3::new(0.0, 0.5, 0.0)),
            span: 2.0,
            past: (0..HULL_PAST + 3)
                .map(|k| {
                    (
                        k as f32 * 10.0 + 1.0,
                        Mat4::from_translation(Vec3::new(0.0, k as f32, 0.0)),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn none_is_no_sea_and_no_hull() {
        let u = uniform(None, None);
        assert_eq!(u.sea, [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(u.ends[3], 0.0, "no past");
        assert_eq!(u.cascades[0][0], 1.0 / PATCHES[0]);
        assert_eq!(u.cascades[2][1], PATCHES[2] / SIZE as f32);
    }

    #[test]
    fn a_hull_is_packed_and_its_past_capped() {
        let sea = OceanSettings::default();
        let u = uniform(Some(&sea), Some(&hull()));
        assert_eq!(u.sea[1], 1.0);
        assert_eq!(u.sea[3], 1.0);
        assert_eq!(u.sea[2], sea.spectrum().significant_height);
        assert_eq!(u.ends, [-100.0, 120.0, 0.5, HULL_PAST as f32]);
        assert_eq!(u.breadth[7][3], 10.0);
        assert_eq!(u.sheer[0][0], 18.0);
        // Row y of a translation by (0, k, 0): (0, 1, 0, k).
        assert_eq!(u.past_y[3], [0.0, 1.0, 0.0, 3.0]);
        assert_eq!(u.past_age[1][3], 71.0);
        assert_eq!(u.to_hull[3][0], 1.0);
    }

    /// The uniform as sea_contact.wgsl lays out its `SeaContact` (naga's layout) and as the
    /// renderer writes it.
    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = format!(
            "{}\n{}",
            include_str!("shaders/common.wgsl"),
            include_str!("shaders/sea_contact.wgsl")
        );
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("sea contact: {}", e.emit_to_string(&src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("SeaContact"))
            .expect("struct SeaContact");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<SeaContactU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("SeaContact is a struct");
        };
        let rust = [
            ("sea", offset_of!(SeaContactU, sea)),
            ("cascades", offset_of!(SeaContactU, cascades)),
            ("to_hull", offset_of!(SeaContactU, to_hull)),
            ("ends", offset_of!(SeaContactU, ends)),
            ("breadth", offset_of!(SeaContactU, breadth)),
            ("sheer", offset_of!(SeaContactU, sheer)),
            ("keel", offset_of!(SeaContactU, keel)),
            ("moved", offset_of!(SeaContactU, moved)),
            ("past_y", offset_of!(SeaContactU, past_y)),
            ("past_age", offset_of!(SeaContactU, past_age)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
        assert!(src.contains(&format!("const HULL_STATIONS: u32 = {}u;", HULL_STATIONS)));
        assert!(src.contains(&format!(
            "const CONTACT_HALF_TEXEL: f32 = {};",
            0.5 / SIZE as f32
        )));
    }
}
