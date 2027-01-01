//! Where the sea meets a hull: frame bindings 34 to 36, `sea_contact.wgsl` (ADR 0048, 0066).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::ocean::OceanSettings;
use crate::ocean_spectrum::{CASCADES, PATCHES, SIZE};

/// Evenly from her aft end to her fore end.
pub const HULL_STATIONS: usize = 32;
/// Evenly from her keel to her sheer, at each station.
pub const HULL_HEIGHTS: usize = 32;
pub const HULL_PAST: usize = 8;
pub const HULL_LIGHTS: usize = 512;

/// Her lights' share aft of each step from her aft end to her fore end, 1 a whole side's.
pub type LightsAlong = [f32; HULL_LIGHTS];

/// Her half breadth at each height, station by station.
pub type Sides = [[f32; HULL_STATIONS]; HULL_HEIGHTS];

/// One hull (ADR 0066), in her space: x along, y up, z across, middle line at z = 0.
#[derive(Clone, Debug, PartialEq)]
pub struct HullAfloat {
    pub to_hull: Mat4,
    pub aft: f32,
    pub fore: f32,
    /// Per station, her widest from her waterline half way up to her sheer; 0 where she has none.
    pub half_breadth: [f32; HULL_STATIONS],
    pub sheer: [f32; HULL_STATIONS],
    pub keel: [f32; HULL_STATIONS],
    pub sides: Sides,
    /// A world point of her now to where it was `span` seconds ago; identity for none.
    pub moved: Mat4,
    pub span: f32,
    /// Youngest first, at most HULL_PAST: age in seconds, a world point now to where it stood then.
    pub past: Vec<(f32, Mat4)>,
    /// Port side, then starboard; None for lit evenly along her.
    pub lights: Option<Box<[LightsAlong; 2]>>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SeaContactU {
    sea: [f32; 4],
    stream: [f32; 4],
    told: [f32; 4],
    wind: [f32; 4],
    cascades: [[f32; 4]; CASCADES],
    to_hull: [[f32; 4]; 4],
    ends: [f32; 4],
    breadth: [[f32; 4]; HULL_STATIONS / 4],
    sheer: [[f32; 4]; HULL_STATIONS / 4],
    keel: [[f32; 4]; HULL_STATIONS / 4],
    sides: [[[f32; 4]; HULL_STATIONS / 4]; HULL_HEIGHTS],
    moved: [[f32; 4]; 4],
    past_y: [[f32; 4]; HULL_PAST],
    past_age: [[f32; 4]; HULL_PAST / 4],
    lights: [[f32; 4]; HULL_LIGHTS / 2],
    /// `wakes.rs`'s, written by it alone.
    window: [f32; 4],
}

/// Bytes into the uniform where the wakes' window is.
pub(crate) const WINDOW: u64 = std::mem::offset_of!(SeaContactU, window) as u64;

fn even(k: usize) -> f32 {
    k as f32 / (HULL_LIGHTS - 1) as f32
}

fn packed(values: &[f32; HULL_STATIONS]) -> [[f32; 4]; HULL_STATIONS / 4] {
    let mut out = [[0.0; 4]; HULL_STATIONS / 4];
    for (k, v) in values.iter().enumerate() {
        out[k / 4][k % 4] = if v.is_finite() { *v } else { 0.0 };
    }
    out
}

/// No sea: its mean level 0, nothing read off the cascades.
pub(crate) fn uniform(sea: Option<&OceanSettings>, hull: Option<&HullAfloat>) -> SeaContactU {
    let (level, drawn, height) = match sea {
        Some(o) => (o.sea_level, 1.0, o.spectrum().significant_height),
        None => (0.0, 0.0, 0.0),
    };
    let mut u = SeaContactU {
        sea: [level, drawn, height, 0.0],
        stream: sea.map_or([0.0; 4], |o| [o.gone.x, o.gone.y, o.going.x, o.going.y]),
        told: sea.map_or([0.0; 4], |o| [o.told, o.wash, 0.0, 0.0]),
        wind: sea.map_or([0.0; 4], |o| {
            let way = o.wind_dir.normalize_or(Vec2::X);
            [way.x, way.y, 0.0, 0.0]
        }),
        cascades: PATCHES.map(|p| [1.0 / p, p / SIZE as f32, 0.0, 0.0]),
        to_hull: Mat4::IDENTITY.to_cols_array_2d(),
        ends: [0.0, 1.0, 0.0, 0.0],
        breadth: [[0.0; 4]; HULL_STATIONS / 4],
        sheer: [[0.0; 4]; HULL_STATIONS / 4],
        keel: [[0.0; 4]; HULL_STATIONS / 4],
        sides: [[[0.0; 4]; HULL_STATIONS / 4]; HULL_HEIGHTS],
        moved: Mat4::IDENTITY.to_cols_array_2d(),
        past_y: [[0.0; 4]; HULL_PAST],
        past_age: [[0.0; 4]; HULL_PAST / 4],
        lights: [[0.0; 4]; HULL_LIGHTS / 2],
        window: [0.0; 4],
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
    u.sides = h.sides.map(|at| packed(&at));
    u.moved = h.moved.to_cols_array_2d();
    for (k, (age, m)) in h.past.iter().take(past).enumerate() {
        // The second row: the world height of the point that long ago.
        u.past_y[k] = m.row(1).into();
        u.past_age[k / 4][k % 4] = age.max(0.0);
    }
    for k in 0..2 * HULL_LIGHTS {
        let (side, at) = (k / HULL_LIGHTS, k % HULL_LIGHTS);
        u.lights[k / 4][k % 4] = h.lights.as_ref().map_or(even(at), |l| l[side][at]);
    }
    u
}

/// How high an eye is told to be that the sea never wets, metres.
const FAR_OVER: f32 = 1e3;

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
        filmed: f32,
        eye: Option<Vec3>,
    ) {
        let mut u = uniform(sea, hull);
        let eye = eye.unwrap_or(Vec3::new(0.0, FAR_OVER, 0.0));
        u.told[2] = filmed;
        u.told[3] = eye.y;
        (u.wind[2], u.wind[3]) = (eye.x, eye.z);
        queue.write_buffer(&self.uniform, 0, &bytemuck::bytes_of(&u)[..WINDOW as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hull() -> HullAfloat {
        HullAfloat {
            to_hull: Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0)),
            aft: -100.0,
            fore: 120.0,
            half_breadth: [10.0; HULL_STATIONS],
            sheer: [18.0; HULL_STATIONS],
            keel: [0.0; HULL_STATIONS],
            sides: std::array::from_fn(|height| [height as f32; HULL_STATIONS]),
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
            lights: None,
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
        assert_eq!((u.sides[0][7][3], u.sides[5][0][0]), (0.0, 5.0));
        // Row y of a translation by (0, k, 0): (0, 1, 0, k).
        assert_eq!(u.past_y[3], [0.0, 1.0, 0.0, 3.0]);
        assert_eq!(u.past_age[1][3], 71.0);
        assert_eq!(u.to_hull[3][0], 1.0);
        assert_eq!(
            (u.lights[0][0], u.lights[127][3], u.lights[128][0]),
            (0.0, 1.0, 0.0)
        );
    }

    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = crate::wgsl::source("sea_contact");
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
            ("stream", offset_of!(SeaContactU, stream)),
            ("told", offset_of!(SeaContactU, told)),
            ("wind", offset_of!(SeaContactU, wind)),
            ("cascades", offset_of!(SeaContactU, cascades)),
            ("to_hull", offset_of!(SeaContactU, to_hull)),
            ("ends", offset_of!(SeaContactU, ends)),
            ("breadth", offset_of!(SeaContactU, breadth)),
            ("sheer", offset_of!(SeaContactU, sheer)),
            ("keel", offset_of!(SeaContactU, keel)),
            ("sides", offset_of!(SeaContactU, sides)),
            ("moved", offset_of!(SeaContactU, moved)),
            ("past_y", offset_of!(SeaContactU, past_y)),
            ("past_age", offset_of!(SeaContactU, past_age)),
            ("lights", offset_of!(SeaContactU, lights)),
            ("window", offset_of!(SeaContactU, window)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
        assert!(src.contains(&format!("const HULL_STATIONS: u32 = {}u;", HULL_STATIONS)));
        assert!(src.contains(&format!("const HULL_HEIGHTS: u32 = {HULL_HEIGHTS}u;")));
        assert!(src.contains(&format!("const HULL_LIGHTS: u32 = {HULL_LIGHTS}u;")));
        assert!(src.contains(&format!(
            "const CONTACT_HALF_TEXEL: f32 = {};",
            0.5 / SIZE as f32
        )));
    }
}
