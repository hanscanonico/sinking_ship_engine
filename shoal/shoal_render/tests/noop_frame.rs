//! The renderer made and a frame recorded on wgpu's noop backend: no GPU is opened and nothing
//! is drawn, but wgpu checks every bind group, pipeline and pass against its layouts as it would
//! on a GPU, so a binding the shaders and the layouts disagree on fails here, on the CPU.

use glam::{Mat4, Vec3, Vec4};
use shoal_render::*;

/// A context on the noop backend, with the limits the real device asks for.
fn noop_context() -> GpuContext {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::NOOP;
    desc.backend_options.noop = wgpu::NoopBackendOptions::enabled();
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        ..Default::default()
    }))
    .expect("the noop adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("noop"),
        required_features: adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC,
        required_limits: shoal_render::gpu::required_limits(&adapter.limits()),
        ..Default::default()
    }))
    .expect("the noop device");
    GpuContext {
        instance,
        adapter,
        device,
        queue,
        surface: None,
        info: GpuInfo {
            name: "noop".into(),
            backend: "noop".into(),
        },
    }
}

#[test]
fn a_frame_is_recorded_against_every_layout() {
    let mut r = Renderer::new(noop_context(), 320, 180);
    r.ocean = Some(OceanSettings::default());
    let cube = r.add_mesh(&MeshData::sphere(1.0, 8, 12));
    let paint = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.6, 0.5, 0.4, 1.0),
        ..Default::default()
    });
    let water = r.add_material(&MaterialDesc {
        surface: Surface::Water(Water::default()),
        ..Default::default()
    });
    let pane = r.add_material(&MaterialDesc {
        surface: Surface::Window(Window::default()),
        ..Default::default()
    });
    // Plate with a livery over it, its ports lit again after it was made (ADR 0038).
    let mut livery = Livery {
        age: 1.0,
        port_radius: 0.2,
        ..Default::default()
    };
    livery.bands[0] = Band {
        from: 0.5,
        to: 0.7,
        colour: Vec3::new(0.6, 0.45, 0.1),
    };
    livery.ports[0] = PortRow {
        v: 1.0,
        from: -3.0,
        to: 3.0,
        pitch: 1.5,
        near: true,
    };
    livery.bow = Letters::new("SHOAL", 0.0, 1.5, 0.4);
    let mut hull_desc = MaterialDesc {
        plating: Some(Plating {
            strake: 1.8,
            seam: 0.3,
            rows: 0.03,
            rivet: 0.02,
            length: 7.5,
            frame: 0.9,
            relief: 1.0,
            weather: 0.7,
            grime: Vec3::splat(0.1),
            tide: 0.6,
        }),
        livery: Some(livery),
        ..Default::default()
    };
    let hull = r.add_material(&hull_desc);
    hull_desc.livery.as_mut().unwrap().lit = 1.0;
    r.update_material(hull, &hull_desc);
    assert_eq!(r.material_desc(hull).livery.unwrap().lit, 1.0);
    let items = vec![
        DrawItem::new(
            cube,
            hull,
            Mat4::from_translation(Vec3::new(0.0, 0.5, -9.0)),
        ),
        DrawItem::new(
            cube,
            pane,
            Mat4::from_translation(Vec3::new(-2.0, 2.0, -7.0)),
        ),
        DrawItem::new(
            cube,
            paint,
            Mat4::from_translation(Vec3::new(0.0, 2.0, -6.0)),
        ),
        DrawItem::new(
            cube,
            water,
            Mat4::from_translation(Vec3::new(2.0, 1.0, -8.0)),
        ),
    ];
    r.set_lights(&[LocalLight {
        id: 1,
        kind: LightKind::Point,
        position: Vec3::new(0.0, 4.0, -5.0),
        direction: Vec3::NEG_Y,
        color: kelvin(2900.0),
        intensity: lumens_to_candela(900.0),
        range: 6.0,
        radius: 0.05,
        shadow: None,
        layers: LAYER_OPEN_AIR,
    }]);
    let cam = Camera {
        position: Vec3::new(0.0, 3.0, 0.0),
        ..Default::default()
    };
    for elevation in [38.0, 4.0, -1.5, -14.0, -28.0] {
        let mut light = Lighting::from_sun_elevation(elevation, 215.0);
        if elevation < -20.0 {
            // The night (ADR 0042): a lit ship's glow over the sea, the rods' shift.
            light.glow_from = Vec3::new(-20.0, 4.0, -30.0);
            light.glow_to = Vec3::new(20.0, 4.0, -30.0);
            light.glow = kelvin(2700.0) * 20_000.0;
            light.purkinje = 0.5;
        }
        r.time += 1.0 / 60.0;
        r.clock = r.time;
        let (w, h, _, _) = r.capture(&items, &cam, &light);
        assert_eq!((w, h), (320, 180));
    }
}
