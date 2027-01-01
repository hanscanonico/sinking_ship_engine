//! The frame's bind group (group 0): what every pass drawing the scene binds.

use crate::bind;
use crate::{
    atmosphere, lights, mirror, motion, ocean, probe, probe_sh, ripples, rooms, screen,
    sea_contact, shadow, wet_map, Renderer, Targets,
};

/// Each binding as the shaders declare it (common.wgsl and its fellows).
pub(crate) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let air_entries = atmosphere::AirGpu::layout_entries();
    bind::layout(
        device,
        "frame",
        &[
            bind::BOTH.uniform(0),
            bind::VERTEX.storage(1),
            bind::FRAGMENT.depth(2, wgpu::TextureViewDimension::D2Array),
            bind::BOTH.comparison(3),
            bind::FRAGMENT.texture(4, wgpu::TextureViewDimension::D2),
            bind::FRAGMENT.sampler(5),
            bind::FRAGMENT.storage(6),
            // The lamps and their shadows, which light a sprite at its corners.
            bind::BOTH.storage(7),
            bind::BOTH.storage(8),
            bind::BOTH.storage(9),
            bind::BOTH.uniform(10),
            bind::BOTH.depth(11, wgpu::TextureViewDimension::D2),
            bind::FRAGMENT.texture(12, wgpu::TextureViewDimension::Cube),
            bind::FRAGMENT.uniform(13),
            bind::FRAGMENT.sampler(14),
            // The screen's indirect light (ADR 0036): 15, 17 to 21; GTAO's result is binding 4.
            bind::FRAGMENT.uniform(15),
            bind::FRAGMENT.texture(17, wgpu::TextureViewDimension::D2),
            bind::FRAGMENT.texture(18, wgpu::TextureViewDimension::D2),
            bind::FRAGMENT.texture(19, wgpu::TextureViewDimension::D2),
            bind::FRAGMENT.texels(20, wgpu::TextureViewDimension::D2),
            bind::FRAGMENT.uniform(21),
            // The air (ADR 0035): bindings 22 to 28.
            air_entries[0],
            air_entries[1],
            air_entries[2],
            air_entries[3],
            air_entries[4],
            air_entries[5],
            air_entries[6],
            // Motion (motion.wgsl) and the shadows' blue noise (ADR 0037): bindings 30 to 32.
            bind::VERTEX.uniform(30),
            bind::VERTEX.storage(31),
            bind::FRAGMENT.texture(32, wgpu::TextureViewDimension::D2),
            // Her rooms lit through their openings (ADR 0045): binding 33.
            bind::BOTH.uniform(33),
            // Where the sea meets her (ADR 0048): bindings 34 to 36.
            bind::BOTH.uniform(34),
            bind::BOTH.texture(35, wgpu::TextureViewDimension::D2Array),
            bind::BOTH.sampler(36),
            // The clouds' view (ADR 0078): binding 37.
            air_entries[7],
            // What indoor water has wet (ADR 0159): bindings 16 and 29.
            bind::FRAGMENT.texture(16, wgpu::TextureViewDimension::D2Array),
            bind::FRAGMENT.uniform(29),
            // A mirror's picture (ADR 0189): bindings 38 and 39.
            bind::FRAGMENT.texture(38, wgpu::TextureViewDimension::D2Array),
            bind::FRAGMENT.uniform(39),
            // The camera's instances, those hidden left out (ADR 0559): binding 40.
            bind::VERTEX.storage(40),
            // What she heaps the sea up by (ADR 0616): binding 41.
            bind::BOTH.texture(41, wgpu::TextureViewDimension::D2),
            // What it throws up her plates: bindings 42 and 43.
            bind::FRAGMENT.texture(42, wgpu::TextureViewDimension::D2Array),
            bind::FRAGMENT.sampler(43),
        ],
    )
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
    let [a0, a1, a2, a3, a4, a5, a6, clouds] = air.group_entries();
    bind::group(
        device,
        "frame",
        layout,
        &[
            bind::whole(0, globals),
            bind::whole(1, instances),
            bind::view(2, shadow_view),
            bind::sampler(3, shadow_sampler),
            bind::view(4, screen.gtao_view()),
            bind::sampler(5, linear_sampler),
            bind::whole(6, exposure_state),
            bind::whole(7, &lights.lights_buf),
            bind::whole(8, &lights.clusters_buf),
            bind::whole(9, &lights.slots_buf),
            bind::whole(10, &lights.grid_buf),
            bind::view(11, &lights.atlas_view),
            bind::view(12, &probe.cube_view),
            bind::whole(13, &probe.uniform),
            bind::sampler(14, &probe.sampler),
            bind::whole(15, &screen.uniform),
            bind::view(17, screen.ssr_view()),
            bind::view(18, screen.ssgi_view()),
            bind::view(19, screen.contact_view()),
            bind::view(20, screen.hiz_view()),
            bind::whole(21, &probe_sh.buffer),
            // The air (ADR 0035): bindings 22 to 28.
            a0,
            a1,
            a2,
            a3,
            a4,
            a5,
            a6,
            // Motion and the shadows' blue noise (ADR 0037): bindings 30 to 32.
            bind::whole(30, &motion.uniform),
            bind::whole(31, &motion.prev_models),
            bind::view(32, &motion.noise_view),
            // Her rooms (ADR 0045).
            bind::whole(33, &rooms.buffer),
            // Where the sea meets her (ADR 0048).
            bind::whole(34, &contact.uniform),
            bind::view(35, ocean.disp_view()),
            bind::sampler(36, ocean.sampler()),
            // The clouds' view (ADR 0078).
            clouds,
            bind::view(16, &wet_map.view),
            bind::whole(29, &wet_map.uniform),
            bind::view(38, &mirror.seen_view),
            bind::whole(39, &mirror.uniform),
            bind::whole(40, drawn),
            bind::view(41, ocean.wakes_face()),
            bind::view(42, &ocean.splash),
            bind::sampler(43, &ocean.foam_sampler),
        ],
    )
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
    bind::group(
        device,
        "clear",
        layout,
        &[
            bind::view(0, &targets.scene_color_view),
            bind::view(1, &targets.scene_depth_view),
            bind::sampler(2, sampler),
            bind::view(3, foam),
            bind::view(4, ripples.face()),
            bind::whole(5, ripples.seen()),
            bind::view(6, veil),
        ],
    )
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
