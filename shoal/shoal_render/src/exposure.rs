//! Camera exposure: fixed EV100, or metered on the GPU each frame (ADR 0002).

use bytemuck::{Pod, Zeroable};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exposure {
    /// A fixed EV100 (sunny day ~15, overcast ~12, lit interior ~5-7).
    Fixed { ev100: f32 },
    /// Metered from the frame, kept within [min_ev, max_ev].
    Auto {
        min_ev: f32,
        max_ev: f32,
        /// In stops; positive brightens the image (lowers the EV100 aimed at).
        compensation: f32,
        /// Adaptation rates (1/s) towards a brighter scene and towards a darker one.
        speed_up: f32,
        speed_down: f32,
        /// Held whatever the average asks; none by default.
        highlights: Option<Highlights>,
    },
}

/// ADR 0095: the luminance `share` of the frame lies under is put at most `stops` over grey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlights {
    pub share: f32,
    pub stops: f32,
    /// The most stops it stops down from what the average asks.
    pub most: f32,
}

/// What the eye does under lamps: part of a warm frame's cast, as log2(red / blue), is taken off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WhiteBalance {
    /// The share of the frame's warmth, past `spare`, that is taken off.
    pub share: f32,
    /// The stops of red over blue a frame keeps: wood and brass are warm in white light.
    pub spare: f32,
    pub most: f32,
    /// How fast the eye follows (1/s).
    pub speed: f32,
}

impl WhiteBalance {
    /// As `exposure.wgsl`'s `average`; never below none: a cold frame is left cold.
    pub fn stops(&self, warmth: f32) -> f32 {
        ((warmth - self.spare).max(0.0) * self.share).min(self.most)
    }

    fn packed(balance: Option<WhiteBalance>) -> [f32; 4] {
        balance.map_or([0.0; 4], |b| {
            [
                b.share.clamp(0.0, 1.0),
                b.spare,
                b.most.max(0.0),
                b.speed.max(0.0),
            ]
        })
    }
}

impl Default for Exposure {
    fn default() -> Self {
        Exposure::Auto {
            min_ev: 2.0,
            max_ev: 16.0,
            // The meter puts the average at ~0.1 of white; a stop up reads as daylight in AgX.
            compensation: 1.0,
            speed_up: 3.0,
            speed_down: 1.2,
            highlights: None,
        }
    }
}

/// The linear factor a fixed EV100 multiplies luminance by (Lagarde: 1 / (1.2 · 2^EV)).
pub fn ev100_to_exposure(ev100: f32) -> f32 {
    1.0 / (1.2 * 2f32.powf(ev100))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeterU {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
    w: [f32; 4],
}

const MIN_LOG_LUM: f32 = -10.0;
const LOG_RANGE: f32 = 30.0;

/// A pixel in the middle counts 1 + this many times (ADR 0037): the eye, not the sky, sets it.
pub const EXPOSURE_CENTRE_WEIGHT: f32 = 3.0;

/// As `exposure.wgsl`'s `build`: 0 for black, 1 to 255 over the log2 luminance's range.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the shader's arithmetic, here for the tests")
)]
pub fn bin_of(lum: f32) -> u32 {
    if lum <= 1e-6 {
        return 0;
    }
    let t = (lum.log2() - MIN_LOG_LUM) / LOG_RANGE;
    (t * 254.0 + 1.0).clamp(1.0, 255.0) as u32
}

/// The log2 luminance a share of the counted pixels lies under (`exposure.wgsl`'s `under_share`).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the shader's arithmetic, here for the tests")
)]
pub fn under_share(counts: &[f32; 256], share: f32) -> f32 {
    let total: f32 = counts[1..].iter().sum();
    let at = total * share;
    let mut seen = 0.0;
    for (i, &n) in counts.iter().enumerate().skip(1) {
        if n > 0.0 && seen + n >= at {
            let into = ((at - seen) / n).clamp(0.0, 1.0);
            return MIN_LOG_LUM + (i as f32 - 1.0 + into) / 254.0 * LOG_RANGE;
        }
        seen += n;
    }
    MIN_LOG_LUM + LOG_RANGE
}

/// Before the meter's limits, as `exposure.wgsl`'s `average`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the shader's arithmetic, here for the tests")
)]
pub fn aimed_ev(average: f32, compensation: f32, held: Option<(f32, Highlights)>) -> f32 {
    let grey = (100.0f32 / 12.5).log2();
    let aim = average + grey - compensation;
    match held {
        Some((under, hold)) => aim + (under + grey - hold.stops - aim).clamp(0.0, hold.most),
        None => aim,
    }
}

/// `uv` 0 to 1 across the frame, as `exposure.wgsl`'s `centre_weight`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the shader's arithmetic, here for the tests")
)]
pub fn centre_weight(uv: [f32; 2], weight: f32) -> u32 {
    let d = [(uv[0] - 0.5) * 2.0, (uv[1] - 0.5) * 2.0];
    let fall = (1.0 - (d[0] * d[0] + d[1] * d[1]) * 0.5).clamp(0.0, 1.0);
    1 + (weight * fall * fall).round() as u32
}

pub(crate) struct ExposureGpu {
    /// [linear pre-exposure, EV100, white balance's stops, -], read by every shader that writes HDR.
    pub state: wgpu::Buffer,
    hist: wgpu::Buffer,
    params: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    build: wgpu::ComputePipeline,
    average: wgpu::ComputePipeline,
    size: (u32, u32),
    /// Adapt at once on the next metered frame (first frame, captures, cuts).
    pub snap: bool,
    /// The exposure held as it is over the frames a still averages.
    pub hold: bool,
    /// `Lighting::white_balance`, as the frame being drawn has it.
    pub balance: Option<WhiteBalance>,
}

/// The state before anything is metered.
fn unmetered() -> [f32; 4] {
    let ev = 13.0;
    [ev100_to_exposure(ev), ev, 0.0, 0.0]
}

impl ExposureGpu {
    pub fn new(device: &wgpu::Device, hdr: &wgpu::TextureView, w: u32, h: u32) -> Self {
        use wgpu::util::DeviceExt;
        let state = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("exposure state"),
            contents: bytemuck::cast_slice(&unmetered()),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
        });
        let hist = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("exposure histogram"),
            contents: &[0u8; 258 * 4],
            usage: wgpu::BufferUsages::STORAGE,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("meter params"),
            size: std::mem::size_of::<MeterU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cs = wgpu::ShaderStages::COMPUTE;
        let storage_rw = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("exposure"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: cs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                storage_rw(1),
                storage_rw(2),
                crate::uniform_entry(3, cs),
            ],
        });
        let module = crate::shader(device, "exposure", "exposure");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("exposure"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let build = pipe("build");
        let average = pipe("average");
        let group = Self::group(device, &layout, hdr, &hist, &state, &params);
        Self {
            state,
            hist,
            params,
            layout,
            group,
            build,
            average,
            size: (w, h),
            snap: true,
            hold: false,
            balance: None,
        }
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        hdr: &wgpu::TextureView,
        hist: &wgpu::Buffer,
        state: &wgpu::Buffer,
        params: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: hist.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }

    pub fn resize(&mut self, device: &wgpu::Device, hdr: &wgpu::TextureView, w: u32, h: u32) {
        self.group = Self::group(
            device,
            &self.layout,
            hdr,
            &self.hist,
            &self.state,
            &self.params,
        );
        self.size = (w, h);
    }

    pub fn forget(&mut self, queue: &wgpu::Queue) {
        queue.write_buffer(&self.state, 0, bytemuck::cast_slice(&unmetered()));
        self.snap = true;
    }

    /// Before the frame: a fixed exposure is written from the CPU.
    pub fn begin(&self, queue: &wgpu::Queue, e: &Exposure) {
        if let Exposure::Fixed { ev100 } = *e {
            queue.write_buffer(
                &self.state,
                0,
                bytemuck::cast_slice(&[ev100_to_exposure(ev100), ev100, 0.0]),
            );
        }
    }

    /// After the HDR target is complete: meter it and adapt for the next frame.
    pub fn meter(
        &mut self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        e: &Exposure,
        dt: f32,
        timer: &crate::timing::GpuTimer,
    ) {
        let Exposure::Auto {
            min_ev,
            max_ev,
            compensation,
            speed_up,
            speed_down,
            highlights,
        } = *e
        else {
            return;
        };
        if self.hold {
            return;
        }
        let u = MeterU {
            a: [
                MIN_LOG_LUM,
                LOG_RANGE,
                dt,
                if self.snap { 1.0 } else { 0.0 },
            ],
            b: [min_ev, max_ev, compensation, speed_up],
            c: [speed_down, 0.4, 0.95, EXPOSURE_CENTRE_WEIGHT],
            d: match highlights {
                Some(held) => [
                    held.share.clamp(0.0, 1.0),
                    held.stops,
                    held.most.max(0.0),
                    0.0,
                ],
                None => [0.0; 4],
            },
            w: WhiteBalance::packed(self.balance),
        };
        self.snap = false;
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&u));
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("exposure"),
            timestamp_writes: timer.compute("exposure"),
        });
        let mut laps = timer.laps(&mut pass);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.build);
        let (w, h) = (self.size.0.div_ceil(2), self.size.1.div_ceil(2));
        pass.dispatch_workgroups(w.div_ceil(16), h.div_ceil(16), 1);
        laps.lap(&mut pass, "exposure: histogram");
        pass.set_pipeline(&self.average);
        pass.dispatch_workgroups(1, 1, 1);
        laps.lap(&mut pass, "exposure: average");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luminance_falls_in_the_bin_of_its_log() {
        assert_eq!(bin_of(0.0), 0);
        assert_eq!(bin_of(1e-7), 0);
        // The bottom of the range is bin 1, the top bin 255; out of range is held to them.
        assert_eq!(bin_of(2f32.powf(MIN_LOG_LUM)), 1);
        assert_eq!(bin_of(2f32.powf(MIN_LOG_LUM - 3.0)), 1);
        assert_eq!(bin_of(2f32.powf(MIN_LOG_LUM + LOG_RANGE)), 255);
        assert_eq!(bin_of(1e12), 255);
        // A stop is 254 / 30 bins: middle grey and a stop over it are 8 or 9 apart.
        let (grey, over) = (bin_of(0.18), bin_of(0.36));
        assert!((8..=9).contains(&(over - grey)), "{grey} {over}");
        // Brighter is never a lower bin.
        let mut last = 0;
        for k in 0..400 {
            let b = bin_of(2f32.powf(-12.0 + k as f32 * 0.1));
            assert!(b >= last);
            last = b;
        }
    }

    #[test]
    fn lamps_are_taken_for_white_by_a_share_and_daylight_is_left() {
        let eye = WhiteBalance {
            share: 0.5,
            spare: 0.8,
            most: 1.2,
            speed: 1.0,
        };
        assert_eq!(eye.stops(0.5), 0.0, "sunlit planks");
        assert_eq!(eye.stops(-2.0), 0.0, "the sea by night");
        assert!((eye.stops(1.8) - 0.5).abs() < 1e-6);
        assert_eq!(eye.stops(9.0), 1.2);
        assert_eq!(WhiteBalance::packed(None), [0.0; 4]);
    }

    /// A dark frame with a lamp-lit fifth, which its average alone would burn out.
    #[test]
    fn the_highlights_are_held_whatever_the_average_asks() {
        let mut counts = [0.0f32; 256];
        let (dark, lit) = (bin_of(0.01) as usize, bin_of(0.01 * 64.0) as usize);
        counts[dark] = 800.0;
        counts[lit] = 200.0;
        let under = under_share(&counts, 0.9);
        let lit_log = (0.01f32 * 64.0).log2();
        assert!((under - lit_log).abs() < 0.12, "{under} for {lit_log}");
        // A share within the dark pixels: their bin.
        assert!((under_share(&counts, 0.5) - 0.01f32.log2()).abs() < 0.12);

        let average = 0.01f32.log2() + 1.0;
        let hold = |most| Highlights {
            share: 0.9,
            stops: 2.5,
            most,
        };
        let free = aimed_ev(average, 1.0, None);
        let held = aimed_ev(average, 1.0, Some((under, hold(8.0))));
        let grey = (100.0f32 / 12.5).log2();
        assert!((held - (under + grey - 2.5)).abs() < 1e-5);
        assert!(held - free > 2.0, "stopped down: {free} to {held}");
        // No further than the most it may stop down: what is in the dark is kept.
        let kept = aimed_ev(average, 1.0, Some((under, hold(1.5))));
        assert!((kept - free - 1.5).abs() < 1e-5, "{free} to {kept}");
        // Highlights a stop over the average, two over grey: within the hold, nothing changes.
        assert_eq!(
            aimed_ev(average, 1.0, Some((average + 1.0, hold(8.0)))),
            free
        );
    }

    /// The exposure does not step as a highlight grows.
    #[test]
    fn the_share_is_placed_within_its_bin() {
        let mut counts = [0.0f32; 256];
        counts[100] = 500.0;
        counts[140] = 500.0;
        let mut last = f32::MIN;
        for k in 1..=100 {
            let under = under_share(&counts, k as f32 / 100.0);
            assert!(under >= last, "{k}: {last} to {under}");
            last = under;
        }
        let bin = LOG_RANGE / 254.0;
        let (low, high) = (under_share(&counts, 0.51), under_share(&counts, 0.99));
        assert!(high > low && high - low < bin, "{low} {high}");
        // Nothing counted: the top of the range.
        assert_eq!(under_share(&[0.0; 256], 0.9), MIN_LOG_LUM + LOG_RANGE);
    }

    #[test]
    fn the_middle_counts_more_than_the_corners() {
        let w = EXPOSURE_CENTRE_WEIGHT;
        assert_eq!(centre_weight([0.5, 0.5], w), 1 + w as u32);
        assert_eq!(centre_weight([0.0, 0.0], w), 1);
        assert_eq!(centre_weight([1.0, 1.0], w), 1);
        assert!(centre_weight([0.5, 0.1], w) < centre_weight([0.5, 0.4], w));
        // Unweighted, every pixel counts once.
        assert_eq!(centre_weight([0.5, 0.5], 0.0), 1);
    }
}
