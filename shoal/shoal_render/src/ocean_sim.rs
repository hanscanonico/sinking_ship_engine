//! The sea's waves inverse-FFT'd on the GPU each frame, a texture layer a cascade (ADR 0033).

use crate::bind;
use crate::compute::{ComputeShader, Covers, Step};
use crate::texture::{self, layered};
use std::sync::{Arc, Mutex, MutexGuard};

use bytemuck::{Pod, Zeroable};

use crate::ocean_spectrum::{self as spec, Spectrum, CASCADES, PATCHES, SIZE};

/// 256 texels a side down to 1.
pub(crate) const MIPS: u32 = 9;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SimU {
    a: [f32; 4],
    b: [f32; 4],
    patches: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strengths {
    pub choppiness: f32,
    /// The surface foams where its Jacobian falls under this…
    pub foam_below: f32,
    /// …and is whole this much under it.
    pub foam_width: f32,
    /// How much sooner a face that falls this way foams, by its slope.
    pub foam_front: [f32; 2],
    /// Seconds for foam left behind to fade to a third.
    pub foam_fade: f32,
}

#[derive(Default)]
struct Kept {
    spectrum: Option<Arc<Spectrum>>,
    strengths: Option<Strengths>,
    last: Option<f32>,
}

pub(crate) struct OceanSim {
    uniform: wgpu::Buffer,
    spectrum: wgpu::Buffer,
    turns: wgpu::Buffer,
    group: wgpu::BindGroup,
    mips: Vec<wgpu::BindGroup>,
    spectrum_at: Step,
    fft_rows: Step,
    fft_cols: Step,
    resolve: Step,
    downsample: Step,
    /// Displacement (x, height, z) and foam (w), every mip, a layer a cascade.
    pub disp_view: wgpu::TextureView,
    /// The displacement of the frame before, as `disp_view`.
    pub was_view: wgpu::TextureView,
    disp: wgpu::Texture,
    was: wgpu::Texture,
    /// Slopes of the height (x, z) and stretch of the sideways shift (∂Dx/∂x, ∂Dz/∂z).
    pub deriv_view: wgpu::TextureView,
    kept: Mutex<Kept>,
}

/// All while the clock stands (a shot drawn again is the same); none if it went back or never ran.
pub(crate) fn foam_stays(dt: Option<f32>, fade: f32) -> f32 {
    match dt {
        Some(d) if d >= 0.0 => (-d / fade.max(1e-3)).exp(),
        _ => 0.0,
    }
}

impl OceanSim {
    pub fn new(device: &wgpu::Device) -> Self {
        let texels = (CASCADES * SIZE * SIZE) as u64;
        let buffer = |label, size, usage| bind::bare_buffer(device, label, size, usage);
        let storage = wgpu::BufferUsages::STORAGE;
        let uniform = buffer(
            "ocean sim",
            std::mem::size_of::<SimU>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let spectrum = buffer(
            "ocean spectrum",
            texels * 16,
            storage | wgpu::BufferUsages::COPY_DST,
        );
        let turns = buffer(
            "ocean turns",
            texels * 4,
            storage | wgpu::BufferUsages::COPY_DST,
        );
        let fft = buffer("ocean fft", texels * 32, storage);
        let foam = buffer("ocean foam", texels * 4, storage);
        let texture = |label, written| {
            texture::made(
                device,
                label,
                layered(SIZE as u32, SIZE as u32, CASCADES as u32),
                MIPS,
                FORMAT,
                wgpu::TextureUsages::TEXTURE_BINDING | written,
            )
        };
        let stored = wgpu::TextureUsages::STORAGE_BINDING;
        let disp = texture("ocean displacement", stored | wgpu::TextureUsages::COPY_SRC);
        let was = texture("ocean displacement before", wgpu::TextureUsages::COPY_DST);
        let deriv = texture("ocean derivatives", stored);
        let level = |t: &wgpu::Texture, m: u32| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: m,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let whole = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };

        let store =
            |binding| bind::COMPUTE.image(binding, FORMAT, wgpu::TextureViewDimension::D2Array);
        let read = |binding| bind::COMPUTE.texels(binding, wgpu::TextureViewDimension::D2Array);
        let sim_layout = bind::layout(
            device,
            "ocean sim",
            &[
                bind::COMPUTE.uniform(0),
                bind::COMPUTE.storage(1),
                bind::COMPUTE.storage(2),
                bind::COMPUTE.written(3),
                bind::COMPUTE.written(4),
                store(5),
                store(6),
            ],
        );
        let mip_layout = bind::layout(
            device,
            "ocean mips",
            &[read(0), read(1), store(2), store(3)],
        );
        let (disp0, deriv0) = (level(&disp, 0), level(&deriv, 0));
        let group = bind::group(
            device,
            "ocean sim",
            &sim_layout,
            &[
                bind::whole(0, &uniform),
                bind::whole(1, &spectrum),
                bind::whole(2, &turns),
                bind::whole(3, &fft),
                bind::whole(4, &foam),
                bind::view(5, &disp0),
                bind::view(6, &deriv0),
            ],
        );
        let mips = (1..MIPS)
            .map(|m| {
                let views = [
                    level(&disp, m - 1),
                    level(&deriv, m - 1),
                    level(&disp, m),
                    level(&deriv, m),
                ];
                let entries: Vec<wgpu::BindGroupEntry> = views
                    .iter()
                    .enumerate()
                    .map(|(i, v)| bind::view(i as u32, v))
                    .collect();
                bind::group(device, "ocean mip", &mip_layout, &entries)
            })
            .collect();

        let pipelines = |label: &str, name: &str, layout: &wgpu::BindGroupLayout| {
            let shader = ComputeShader::new(device, label, name);
            let pl = bind::pipeline_layout(device, label, &[layout]);
            move |entry: &str| shader.step(device, entry, &pl, entry)
        };
        let sim = pipelines("ocean sim", "ocean_sim", &sim_layout);
        let mip = pipelines("ocean mips", "ocean_mips", &mip_layout);
        Self {
            uniform,
            spectrum,
            turns,
            group,
            mips,
            spectrum_at: sim("spectrum_at"),
            fft_rows: sim("fft_rows"),
            fft_cols: sim("fft_cols"),
            resolve: sim("resolve"),
            downsample: mip("downsample"),
            disp_view: whole(&disp),
            was_view: whole(&was),
            disp,
            was,
            deriv_view: whole(&deriv),
            kept: Mutex::new(Kept::default()),
        }
    }

    /// The spectrum is uploaded only when it is not the one already there.
    pub fn prepare(&self, queue: &wgpu::Queue, spectrum: Arc<Spectrum>, strengths: Strengths) {
        let mut kept = self.kept();
        kept.strengths = Some(strengths);
        if kept
            .spectrum
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &spectrum))
        {
            return;
        }
        let mut pairs: Vec<[f32; 4]> = Vec::with_capacity(CASCADES * SIZE * SIZE);
        let mut turns: Vec<f32> = Vec::with_capacity(CASCADES * SIZE * SIZE);
        for c in &spectrum.cascades {
            for t in c.gpu_texels() {
                pairs.push([t[0], t[1], t[2], t[3]]);
                turns.push(t[4]);
            }
        }
        queue.write_buffer(&self.spectrum, 0, bytemuck::cast_slice(&pairs));
        queue.write_buffer(&self.turns, 0, bytemuck::cast_slice(&turns));
        kept.spectrum = Some(spectrum);
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Its foam, with the clock it was left by.
    pub fn forget(&self) {
        self.kept().last = None;
    }

    /// Nothing before the first `prepare`.
    pub fn simulate(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        time: f32,
        timer: &crate::timing::GpuTimer,
    ) {
        let mut kept = self.kept();
        let Some(s) = kept.strengths else {
            return;
        };
        let stays = foam_stays(kept.last.map(|l| time - l), s.foam_fade);
        kept.last = Some(time);
        drop(kept);
        let u = SimU {
            a: [spec::cycle_of(time), s.choppiness, stays, s.foam_below],
            b: [s.foam_width, s.foam_front[0], s.foam_front[1], 0.0],
            patches: [PATCHES[0], PATCHES[1], PATCHES[2], 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));

        let n = SIZE as u32;
        let layers = CASCADES as u32;
        for m in 0..MIPS {
            let level = |texture| wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: m,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            };
            let side = (n >> m).max(1);
            enc.copy_texture_to_texture(
                level(&self.disp),
                level(&self.was),
                layered(side, side, layers),
            );
        }
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ocean sim"),
            timestamp_writes: timer.compute("ocean sim"),
        });
        let mut laps = timer.laps(&mut pass);
        pass.set_bind_group(0, &self.group, &[]);
        let whole = || Covers::Texels([n, n, layers]);
        self.spectrum_at.run(&mut pass, whole());
        laps.lap(&mut pass, "ocean sim: spectrum");
        // A group transforms a whole line.
        self.fft_rows.run(&mut pass, Covers::Groups([n, layers, 1]));
        self.fft_cols.run(&mut pass, Covers::Groups([n, layers, 1]));
        laps.lap(&mut pass, "ocean sim: fft");
        self.resolve.run(&mut pass, whole());
        laps.lap(&mut pass, "ocean sim: resolve");
        for (m, group) in self.mips.iter().enumerate() {
            let side = (n >> (m + 1)).max(1);
            pass.set_bind_group(0, group, &[]);
            self.downsample
                .run(&mut pass, Covers::Texels([side, side, layers]));
        }
        laps.lap(&mut pass, "ocean sim: mips");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foam_left_behind_fades_with_the_clock_only() {
        assert_eq!(foam_stays(Some(0.0), 2.0), 1.0, "a shot drawn again");
        assert_eq!(foam_stays(None, 2.0), 0.0, "the first sum");
        assert_eq!(foam_stays(Some(-1.0), 2.0), 0.0, "the clock went back");
        let a = foam_stays(Some(1.0 / 60.0), 2.0);
        assert!(a < 1.0 && a > 0.99);
        assert!((foam_stays(Some(2.0), 2.0) - (-1.0f32).exp()).abs() < 1e-6);
    }

    #[test]
    fn the_uniform_is_as_the_shader_reads_it() {
        let src = include_str!("shaders/ocean_sim.wgsl");
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("ocean sim: {}", e.emit_to_string(src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Sim"))
            .expect("struct Sim");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<SimU>()
        );
        assert!(src.contains(&format!("const SIZE: u32 = {}u;", SIZE)));
        assert!(src.contains(&format!(
            "const LOG_SIZE: u32 = {}u;",
            SIZE.trailing_zeros()
        )));
        assert_eq!(1 << (MIPS - 1), SIZE);
    }
}
