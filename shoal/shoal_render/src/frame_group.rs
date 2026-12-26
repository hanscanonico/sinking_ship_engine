//! The frame's bind group (group 0): what every pass drawing the scene binds.

use crate::{
    atmosphere, lights, mirror, motion, ocean, probe, probe_sh, ripples, rooms, sampler_entry,
    screen, sea_contact, shadow, storage_entry, texture_entry, uniform_entry, wet_map, Renderer,
    Targets,
};

/// Each binding as the shaders declare it (common.wgsl and its fellows).
pub(crate) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let vs_fs = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let air_entries = atmosphere::AirGpu::layout_entries();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("frame"),
        entries: &[
            uniform_entry(0, vs_fs),
            storage_entry(1, wgpu::ShaderStages::VERTEX),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                visibility: vs_fs,
                ..sampler_entry(3, wgpu::SamplerBindingType::Comparison)
            },
            texture_entry(4, wgpu::TextureViewDimension::D2),
            sampler_entry(5, wgpu::SamplerBindingType::Filtering),
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // The lamps and their shadows, which light a sprite at its corners.
            storage_entry(7, vs_fs),
            storage_entry(8, vs_fs),
            storage_entry(9, vs_fs),
            uniform_entry(10, vs_fs),
            wgpu::BindGroupLayoutEntry {
                binding: 11,
                visibility: vs_fs,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            texture_entry(12, wgpu::TextureViewDimension::Cube),
            uniform_entry(13, wgpu::ShaderStages::FRAGMENT),
            sampler_entry(14, wgpu::SamplerBindingType::Filtering),
            // The screen's indirect light (ADR 0036): 15, 17 to 21; GTAO's result is binding 4.
            uniform_entry(15, wgpu::ShaderStages::FRAGMENT),
            texture_entry(17, wgpu::TextureViewDimension::D2),
            texture_entry(18, wgpu::TextureViewDimension::D2),
            texture_entry(19, wgpu::TextureViewDimension::D2),
            wgpu::BindGroupLayoutEntry {
                binding: 20,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            uniform_entry(21, wgpu::ShaderStages::FRAGMENT),
            // The air (ADR 0035): bindings 22 to 28.
            air_entries[0],
            air_entries[1],
            air_entries[2],
            air_entries[3],
            air_entries[4],
            air_entries[5],
            air_entries[6],
            // Motion (motion.wgsl) and the shadows' blue noise (ADR 0037): bindings 30 to 32.
            uniform_entry(30, wgpu::ShaderStages::VERTEX),
            storage_entry(31, wgpu::ShaderStages::VERTEX),
            texture_entry(32, wgpu::TextureViewDimension::D2),
            // Her rooms lit through their openings (ADR 0045): binding 33.
            uniform_entry(33, vs_fs),
            // Where the sea meets her (ADR 0048): bindings 34 to 36.
            uniform_entry(34, wgpu::ShaderStages::VERTEX_FRAGMENT),
            texture_entry(35, wgpu::TextureViewDimension::D2Array),
            sampler_entry(36, wgpu::SamplerBindingType::Filtering),
            // The clouds' view (ADR 0078): binding 37.
            air_entries[7],
            // What indoor water has wet (ADR 0159): bindings 16 and 29.
            texture_entry(16, wgpu::TextureViewDimension::D2Array),
            uniform_entry(29, wgpu::ShaderStages::FRAGMENT),
            // A mirror's picture (ADR 0189): bindings 38 and 39.
            texture_entry(38, wgpu::TextureViewDimension::D2Array),
            uniform_entry(39, wgpu::ShaderStages::FRAGMENT),
            // The camera's instances, those hidden left out (ADR 0559): binding 40.
            storage_entry(40, wgpu::ShaderStages::VERTEX),
        ],
    })
}

pub(crate) struct FrameInputs<'a> {
    pub globals: &'a wgpu::Buffer,
    pub instances: &'a wgpu::Buffer,
    pub shadow: &'a shadow::ShadowGpu,
    pub linear_sampler: &'a wgpu::Sampler,
    pub exposure_state: &'a wgpu::Buffer,
    pub lights: &'a lights::LightsGpu,
    pub probe: &'a probe::ProbeGpu,
    pub mirror: &'a mirror::MirrorGpu,
    pub screen: &'a screen::ScreenGpu,
    pub probe_sh: &'a probe_sh::ProbeSh,
    pub air: &'a atmosphere::AirGpu,
    pub motion: &'a motion::MotionGpu,
    pub rooms: &'a rooms::RoomsGpu,
    pub contact: &'a sea_contact::SeaContactGpu,
    pub ocean: &'a ocean::OceanGpu,
    pub wet_map: &'a wet_map::WetMapGpu,
    /// `Occlusion::drawn`.
    pub drawn: &'a wgpu::Buffer,
}

pub(crate) fn make(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    inputs: &FrameInputs,
) -> wgpu::BindGroup {
    let FrameInputs {
        globals,
        instances,
        shadow,
        linear_sampler,
        exposure_state,
        lights,
        probe,
        mirror,
        screen,
        probe_sh,
        air,
        motion,
        rooms,
        contact,
        ocean,
        wet_map,
        drawn,
    } = *inputs;
    let (shadow_view, shadow_sampler) = (&shadow.array_view, &shadow.sampler);
    let view = |binding, v| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(v),
    };
    let [a0, a1, a2, a3, a4, a5, a6, clouds] = air.group_entries();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: instances.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(shadow_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(shadow_sampler),
            },
            view(4, screen.gtao_view()),
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(linear_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: exposure_state.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: lights.lights_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: lights.clusters_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: lights.slots_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: lights.grid_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::TextureView(&lights.atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 12,
                resource: wgpu::BindingResource::TextureView(&probe.cube_view),
            },
            wgpu::BindGroupEntry {
                binding: 13,
                resource: probe.uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 14,
                resource: wgpu::BindingResource::Sampler(&probe.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 15,
                resource: screen.uniform.as_entire_binding(),
            },
            view(17, screen.ssr_view()),
            view(18, screen.ssgi_view()),
            view(19, screen.contact_view()),
            view(20, screen.hiz_view()),
            wgpu::BindGroupEntry {
                binding: 21,
                resource: probe_sh.buffer.as_entire_binding(),
            },
            // The air (ADR 0035): bindings 22 to 28.
            a0,
            a1,
            a2,
            a3,
            a4,
            a5,
            a6,
            // Motion and the shadows' blue noise (ADR 0037): bindings 30 to 32.
            wgpu::BindGroupEntry {
                binding: 30,
                resource: motion.uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 31,
                resource: motion.prev_models.as_entire_binding(),
            },
            view(32, &motion.noise_view),
            // Her rooms (ADR 0045).
            wgpu::BindGroupEntry {
                binding: 33,
                resource: rooms.buffer.as_entire_binding(),
            },
            // Where the sea meets her (ADR 0048).
            wgpu::BindGroupEntry {
                binding: 34,
                resource: contact.uniform.as_entire_binding(),
            },
            view(35, ocean.disp_view()),
            wgpu::BindGroupEntry {
                binding: 36,
                resource: wgpu::BindingResource::Sampler(ocean.sampler()),
            },
            // The clouds' view (ADR 0078).
            clouds,
            view(16, &wet_map.view),
            wgpu::BindGroupEntry {
                binding: 29,
                resource: wet_map.uniform.as_entire_binding(),
            },
            view(38, &mirror.seen_view),
            wgpu::BindGroupEntry {
                binding: 39,
                resource: mirror.uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 40,
                resource: drawn.as_entire_binding(),
            },
        ],
    })
}

/// The transparent pass's copies of the scene's colour and depth, and the foams' pictures.
pub(crate) fn make_clear_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    targets: &Targets,
    sampler: &wgpu::Sampler,
    [foam, veil]: [&wgpu::TextureView; 2],
    ripples: &ripples::Ripples,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("clear"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&targets.scene_color_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&targets.scene_depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(foam),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(ripples.face()),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: ripples.seen().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(veil),
            },
        ],
    })
}

impl Renderer {
    pub(crate) fn remake_frame_bind_group(&mut self) {
        self.remade.1 += 1;
        self.frame_bind_group = make(
            &self.ctx.device,
            &self.layouts.frame,
            &FrameInputs {
                globals: &self.globals,
                instances: &self.instances.buffer,
                shadow: &self.shadow,
                linear_sampler: &self.linear_clamp,
                exposure_state: &self.exposure_gpu.state,
                lights: &self.lights_gpu,
                probe: &self.probe_gpu,
                mirror: &self.mirror_gpu,
                screen: &self.screen_gpu,
                probe_sh: &self.probe_sh,
                air: &self.air,
                motion: &self.motion,
                rooms: &self.rooms_gpu,
                contact: &self.sea_contact_gpu,
                ocean: &self.ocean_gpu,
                wet_map: &self.wet_map_gpu,
                drawn: &self.occlusion.drawn,
            },
        );
    }
}
