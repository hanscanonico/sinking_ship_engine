//! The people close up, sixteen seats' looks, for judging skin, hair, eyes and cloth.
//! ```sh
//! cargo run --profile play -p last_one_dry --example portraits -- [out_dir] [only=faces_day,hands] [seats=0,1]
//! cargo run --profile play -p last_one_dry --example portraits -- [out_dir] clips=Stagger@0.4,Walk@0.3 [thrown=BACK,HEAD] [turns=0.4,2.8] [body=HEIGHT,HIGH]
//! ```

use glam::{Mat4, Vec3, Vec4};
use last_one_dry::portraits::{Portraits, Pose};
use shoal_render::*;

struct Shot {
    name: String,
    eye: Vec3,
    at: Vec3,
    fov: f32,
    light: Lighting,
    /// Seats in the row, taken from the sixteen in turn, a picture for each turn.
    row: usize,
    turn: f32,
    wet: bool,
    pose: Pose,
    /// Kinds of bonus each holds, so sashes worn.
    held: usize,
}

const POSES: [(&str, Pose); 8] = [
    ("rest", Pose::Rest),
    ("run", Pose::Run),
    ("reel", Pose::Reel),
    ("shove", Pose::Shove),
    ("brace", Pose::Brace),
    ("fall", Pose::Fall),
    ("hang", Pose::Hang),
    ("swim", Pose::Swim),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = |key: &str| -> Vec<String> {
        args.iter()
            .find_map(|a| a.strip_prefix(key))
            .map(|names| names.split(',').map(str::to_owned).collect())
            .unwrap_or_default()
    };
    let out = args
        .iter()
        .find(|a| !a.contains('='))
        .cloned()
        .unwrap_or_else(|| "captures/portraits".into());
    let only = list("only=");
    let mut seats: Vec<usize> = list("seats=")
        .iter()
        .filter_map(|s| s.parse().ok())
        .collect();
    if seats.is_empty() {
        seats = (0..16).collect();
    }
    std::fs::create_dir_all(&out).expect("out dir");

    last_one_dry::keep_shaders();
    let ctx = GpuContext::new(None).expect("a GPU");
    let mut r = Renderer::new(ctx, 1600, 900, pool_per_core());
    r.exposure = Exposure::Auto {
        min_ev: 0.0,
        max_ev: 13.6,
        compensation: 0.0,
        speed_up: 3.0,
        speed_down: 1.2,
        highlights: None,
    };
    let deck = r.add_material(&MaterialDesc {
        base_color: Vec4::new(0.35, 0.27, 0.2, 1.0),
        roughness: 0.8,
        ..Default::default()
    });
    let ground = r.add_mesh(&MeshData::plane(60.0, 1.0));
    let floor = [DrawItem::new(ground, deck, Mat4::IDENTITY)];
    let mut people = Portraits::new(&mut r, 16);

    let day = || Lighting::from_sun_elevation(35.0, 150.0);
    let shade = || Lighting::from_sun_elevation(20.0, 330.0);
    let dusk = || Lighting::from_sun_elevation(4.0, 110.0);
    let head = Vec3::new(0.0, 1.55, 0.0);
    let face = |name: &str, light, turn| Shot {
        name: name.to_owned(),
        eye: Vec3::new(0.0, 1.6, 3.4),
        at: head,
        fov: 13.0,
        light,
        row: 2,
        turn,
        wet: false,
        pose: Pose::Rest,
        held: 0,
    };
    let close = |name: &str, light, turn| Shot {
        eye: Vec3::new(0.0, 1.56, 2.0),
        at: Vec3::new(0.0, 1.53, 0.0),
        fov: 13.0,
        row: 1,
        ..face(name, light, turn)
    };
    let whole = |name: &str, light, turn, wet| Shot {
        name: name.to_owned(),
        eye: Vec3::new(0.0, 1.3, 5.0),
        at: Vec3::new(0.0, 0.88, 0.0),
        fov: 23.0,
        light,
        row: 4,
        turn,
        wet,
        pose: Pose::Rest,
        held: 0,
    };
    let sashed = |name: &str, light, turn, held, pose| Shot {
        eye: Vec3::new(0.0, 1.3, 3.6),
        at: Vec3::new(0.0, 1.05, 0.0),
        held,
        pose,
        ..whole(name, light, turn, false)
    };
    let below = |name: &str, turn, pose| Shot {
        eye: Vec3::new(0.0, 1.2, 1.9),
        at: Vec3::new(0.0, 1.42, 0.0),
        fov: 24.0,
        pose,
        ..close(name, day(), turn)
    };
    let mut posed = Vec::new();
    for (name, pose) in POSES {
        for (side, turn) in [("front", 0.3), ("side", 1.4), ("left", -1.4), ("back", 2.8)] {
            let named = format!("sash_{name}_{side}");
            posed.push(sashed(&named, day(), turn, 3, pose));
        }
        if pose != Pose::Rest {
            posed.push(below(&format!("jaw_{name}"), 1.2, pose));
        }
    }
    let shots = [
        face("faces_day", day(), 0.35),
        face("faces_shade", shade(), -0.3),
        face("faces_side", day(), 1.35),
        close("close_day", day(), 0.5),
        close("close_shade", shade(), -0.2),
        whole("whole_day", day(), 0.3, false),
        whole("whole_back", shade(), 2.8, false),
        whole("whole_dusk", dusk(), 0.3, false),
        whole("whole_wet", day(), 0.3, true),
        sashed("sash_one", day(), 0.3, 1, Pose::Rest),
        sashed("sash_front", day(), 0.3, 4, Pose::Rest),
        sashed("sash_side", day(), 1.4, 4, Pose::Rest),
        sashed("sash_back", day(), 2.8, 4, Pose::Rest),
        sashed("sash_most", day(), 0.3, 11, Pose::Rest),
        below("jaw_rest", 1.2, Pose::Rest),
        Shot {
            name: "hands".to_owned(),
            eye: Vec3::new(0.0, 1.0, 2.4),
            at: Vec3::new(0.0, 0.88, 0.0),
            fov: 20.0,
            light: day(),
            row: 2,
            turn: 0.4,
            wet: false,
            pose: Pose::Rest,
            held: 0,
        },
    ];
    let numbers = |key: &str, or: &[f32]| -> Vec<f32> {
        let told: Vec<f32> = list(key).iter().filter_map(|n| n.parse().ok()).collect();
        if told.is_empty() {
            or.to_vec()
        } else {
            told
        }
    };
    let clips = list("clips=");
    let thrown = numbers("thrown=", &[0.0, 0.0]);
    let body = numbers("body=", &[0.88, 2.0]);
    for told in &clips {
        let (clip, at) = told.split_once('@').unwrap_or((told, "0"));
        let seconds: f32 = at.parse().expect("CLIP@SECONDS");
        for (which, turn) in numbers("turns=", &[0.4, 1.6, 2.8]).into_iter().enumerate() {
            for (row, seated) in seats.chunks(4).enumerate() {
                let bend = [thrown[0], thrown[1]];
                people.act(&mut r, seated, turn, (clip, seconds), bend);
                let at = Vec3::Y * body[0];
                let mut camera = Camera::look_at(at + Vec3::new(0.0, 0.3, 6.0), at);
                camera.fov_y = 2.0 * (body[1] * 0.5 / 6.0).atan();
                let (w, h, px, _) = r.capture(&floor, &camera, &day());
                let path = format!("{out}/{clip}_{seconds}_{which}_{row}.png");
                image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8)
                    .expect("save png");
                println!("wrote {path}");
            }
        }
    }
    if !clips.is_empty() {
        return;
    }
    for shot in shots.into_iter().chain(posed) {
        if !only.is_empty() && !only.contains(&shot.name) {
            continue;
        }
        for (turn, row) in seats.chunks(shot.row).enumerate() {
            let wet = if shot.wet {
                Wet {
                    amount: 1.0,
                    below: 1.2,
                    ..Wet::DRY
                }
            } else {
                Wet::DRY
            };
            people.sit(&mut r, row, shot.turn, (shot.pose, shot.held), wet);
            let mut camera = Camera::look_at(shot.eye, shot.at);
            camera.fov_y = shot.fov.to_radians();
            let (w, h, px, _) = r.capture(&floor, &camera, &shot.light);
            let path = format!("{out}/{}_{turn}.png", shot.name);
            image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8)
                .expect("save png");
            println!("wrote {path}");
        }
    }
}
