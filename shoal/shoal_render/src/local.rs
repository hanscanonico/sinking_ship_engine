//! Local exposure (ADR 0096): the light round each pixel, found on the bloom chain's eighth
//! size level by a blur that keeps to its side of an edge, for the tonemap to move a region
//! standing far off middle grey part of the way back.

use crate::targets::BloomChain;

/// How far a frame's regions are exposed apart from the frame (`Lighting::local_exposure`): a
/// room seen from the sunlit deck lifted, the day seen from a room lowered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalExposure {
    /// How a region darker than middle grey is lifted.
    pub lift: LocalSide,
    /// How a region brighter than middle grey is lowered.
    pub lower: LocalSide,
}

/// One side of middle grey, for [`LocalExposure`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalSide {
    /// The share of a region's stops off middle grey, past `spare`, it is moved back by.
    pub share: f32,
    /// The stops off middle grey a region is left at.
    pub spare: f32,
    /// The most stops a region is moved by.
    pub most: f32,
}

impl LocalSide {
    /// The stops a region so far off middle grey is moved back by.
    fn moved(&self, off: f32) -> f32 {
        ((off - self.spare).max(0.0) * self.share).min(self.most)
    }

    fn packed(&self, on: f32) -> [f32; 4] {
        [
            self.share.clamp(0.0, 1.0),
            self.spare.max(0.0),
            self.most.max(0.0),
            on,
        ]
    }
}

impl LocalExposure {
    /// The stops a pixel is moved by, the light round it standing `around` stops off middle
    /// grey (over it positive): as tonemap.wgsl's `local_stops`.
    pub fn stops(&self, around: f32) -> f32 {
        if around > 0.0 {
            -self.lower.moved(around)
        } else {
            self.lift.moved(-around)
        }
    }

    /// As the tonemap's uniform takes it, the lift then the lower (the lift's last 1 for on);
    /// all zeros for none.
    pub(crate) fn packed(local: Option<LocalExposure>) -> [[f32; 4]; 2] {
        local.map_or([[0.0; 4]; 2], |l| [l.lift.packed(1.0), l.lower.packed(0.0)])
    }
}

/// The bloom chain's level the blur reads: an eighth of the scene's size.
const LEVEL: usize = 2;

/// The height, in texels, the blur's taps are a texel apart at; taller, as much wider apart.
const HEIGHT: f32 = 135.0;

/// One channel: the stops (log2) of the light round a texel, pre-exposed.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// The blur's two targets and its passes: across from the bloom's level, down from the first.
pub(crate) struct LocalGpu {
    pipeline: wgpu::RenderPipeline,
    views: [wgpu::TextureView; 2],
    groups: [wgpu::BindGroup; 2],
}

impl LocalGpu {
    /// Over a bloom chain, with the bloom's layout (a texture, a sampler, four numbers).
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        bloom: &BloomChain,
    ) -> LocalGpu {
        let module = crate::shader(device, "local", "local");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("local"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let pipeline =
            crate::fullscreen_pipeline(device, "local", &module, &pl, "blur", FORMAT, None);
        let (views, groups) = Self::over(device, layout, sampler, bloom);
        LocalGpu {
            pipeline,
            views,
            groups,
        }
    }

    /// The targets and groups made again over a new bloom chain.
    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        bloom: &BloomChain,
    ) {
        (self.views, self.groups) = Self::over(device, layout, sampler, bloom);
    }

    /// The bloom's levels the blur needs drawn down to, of `levels`.
    pub fn levels(levels: usize) -> usize {
        levels.min(LEVEL + 1)
    }

    /// What the tonemap reads: the light round each texel, blurred both ways.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.views[1]
    }

    fn over(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        bloom: &BloomChain,
    ) -> ([wgpu::TextureView; 2], [wgpu::BindGroup; 2]) {
        let level = LEVEL.min(bloom.mip_views.len() - 1);
        let (w, h) = bloom.size_of(level as u32);
        let target = |label| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            tex.create_view(&Default::default())
        };
        let views = [target("local across"), target("local down")];
        let apart = (h as f32 / HEIGHT).max(1.0);
        let group = |view: &wgpu::TextureView, step: [f32; 2], first: bool| {
            use wgpu::util::DeviceExt;
            let data = [step[0], step[1], if first { 1.0 } else { 0.0 }, 0.0];
            let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("local params"),
                contents: bytemuck::cast_slice(&data),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("local"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
        };
        let groups = [
            group(&bloom.mip_views[level], [apart / w as f32, 0.0], true),
            group(&views[0], [0.0, apart / h as f32], false),
        ];
        (views, groups)
    }

    /// The two passes, once the bloom's levels are drawn down and before they are blended up.
    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, timer: &crate::timing::GpuTimer) {
        for (view, group) in self.views.iter().zip(&self.groups) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("local exposure"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timer.render("local exposure"),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_far_off_middle_grey_is_moved_part_of_the_way_back_and_no_further() {
        let side = |spare, most| LocalSide {
            share: 0.5,
            spare,
            most,
        };
        let local = LocalExposure {
            lift: side(2.0, 3.0),
            lower: side(1.0, 2.5),
        };
        // Within its side's spare stops a region stays as it is.
        for around in [-2.0, -0.7, 0.0, 0.6, 1.0] {
            assert_eq!(local.stops(around), 0.0, "{around}");
        }
        // Past them it is moved back by its share, and never past middle grey.
        assert_eq!(local.stops(-6.0), 2.0);
        assert_eq!(local.stops(5.0), -2.0);
        for around in [-12.0f32, -5.0, 3.0, 9.0] {
            let moved = around + local.stops(around);
            assert!(moved.abs() < around.abs() && moved * around > 0.0);
        }
        // By no more than its most.
        assert_eq!(local.stops(-20.0), 3.0);
        assert_eq!(local.stops(20.0), -2.5);
        // The order of two regions is kept: the darker one never ends the brighter.
        let ends: Vec<f32> = (-40..40)
            .map(|i| i as f32 * 0.25)
            .map(|a| a + local.stops(a))
            .collect();
        assert!(ends.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn none_is_packed_as_zeros_and_the_blur_needs_three_levels_at_most() {
        assert_eq!(LocalExposure::packed(None), [[0.0; 4]; 2]);
        assert_eq!(LocalGpu::levels(6), 3);
        assert_eq!(LocalGpu::levels(2), 2);
    }
}
