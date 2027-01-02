//! A number told in two places, in Rust and a shader or in crates apart, is one number (ADR 0581).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Told = (&'static str, &'static str);

/// What must agree. Those a test beside them holds, by `const NAME` in a string, are not here.
const SAME: &[(Told, Told)] = &[
    (("render/wakes.wgsl", "REACH"), ("render/wakes.rs", "REACH")),
    (
        ("render/splash_bar.wgsl", "LIT"),
        ("client/intro/plate.rs", "LIT"),
    ),
    (
        ("render/splash_bar.wgsl", "SOFT"),
        ("client/intro/plate.rs", "SOFT"),
    ),
    (
        ("render/common.wgsl", "AIR_REFRACTION"),
        ("render/air.rs", "AIR_REFRACTION"),
    ),
    (
        ("render/common.wgsl", "AIR_T_SIZE"),
        ("render/atmosphere.rs", "TRANSMITTANCE_SIZE"),
    ),
    (
        ("render/common.wgsl", "AIR_SKY_SIZE"),
        ("render/atmosphere.rs", "SKY_VIEW_SIZE"),
    ),
    (
        ("render/common.wgsl", "AIR_MULTI_SIZE"),
        ("render/atmosphere.rs", "MULTI_SIZE"),
    ),
    (
        ("render/taa_common.wgsl", "NO_VELOCITY"),
        ("render/taa.rs", "NO_VELOCITY"),
    ),
    (
        ("render/lights.wgsl", "HOLDS_PEOPLE"),
        ("render/lights.rs", "HOLDS_PEOPLE"),
    ),
    (
        ("render/lights.wgsl", "BODY_LIMBS"),
        ("render/bodies.rs", "BODY_LIMBS"),
    ),
    (
        ("render/rooms.wgsl", "ROOM_OVER"),
        ("render/rooms.rs", "FLOOR_OVER"),
    ),
    (
        ("render/rooms.wgsl", "ROOM_TIE"),
        ("render/rooms.rs", "DEPTH_TIE"),
    ),
    (
        ("render/rooms.wgsl", "ROOM_IN_BY"),
        ("render/rooms.rs", "IN_BY"),
    ),
    (
        ("render/rooms.wgsl", "SEAM_ASIDE"),
        ("drawing/room_daylight.rs", "SEAM_BLEND"),
    ),
    (
        ("render/rooms.rs", "FLOOR_OVER"),
        ("drawing/room_daylight.rs", "FLOOR_OVER"),
    ),
    (
        ("render/rooms.rs", "MAX_ROOMS"),
        ("drawing/room_daylight.rs", "MOST"),
    ),
    (
        ("render/sea_wash.wgsl", "FOAM_DRIFT"),
        ("render/wakes.rs", "DRIFT"),
    ),
    (
        ("render/ocean.wgsl", "LACE_TEXELS"),
        ("render/sea_foam.rs", "DRAWN_SIZE"),
    ),
    (
        ("render/ocean.wgsl", "CAP_FRONT"),
        ("render/ocean.rs", "CAP_FRONT"),
    ),
    (
        ("render/clear.wgsl", "FOAM_TEXELS"),
        ("render/sea_foam.rs", "SIZE"),
    ),
    (
        ("render/clear.wgsl", "WATER_IOR"),
        ("render/ocean.wgsl", "SEA_IOR"),
    ),
    (
        ("render/clear.wgsl", "RIPPLE_DEEP"),
        ("drawing/flood_mesh.rs", "DEEP"),
    ),
    (
        ("render/clear.wgsl", "FLUNG_MOST"),
        ("client/sinking/water.rs", "FLUNG_MOST"),
    ),
    (
        ("render/ripples.wgsl", "RACES"),
        ("drawing/flood_pool.rs", "RACES"),
    ),
    (
        ("render/ripples.wgsl", "RACES_BEATEN"),
        ("drawing/flood_pool.rs", "RACES_BEATEN"),
    ),
    (
        ("render/ice.wgsl", "ICE_CARRIER"),
        ("drawing/ice_carving.rs", "CARRIER"),
    ),
    (
        ("render/debug_view.wgsl", "LOCAL_MIDDLE"),
        ("render/tonemap.wgsl", "LOCAL_MIDDLE"),
    ),
    (
        ("client/livery.wgsl", "PORT_LINE"),
        ("drawing/livery.rs", "PORT_LINE"),
    ),
    (
        ("client/livery.wgsl", "PORT_LINE_UNDER"),
        ("drawing/livery.rs", "PORT_LINE_UNDER"),
    ),
    (("ui/ui.wgsl", "SHARPER"), ("ui/soft.rs", "SHARPER")),
];

/// Nature's, which no one changes, or of one name and number by chance.
const APART: &[&str] = &["PI", "GRAVITY", "GROUP", "RIM_CALMS"];

struct Constant {
    /// As `SAME` names it: its crate's short name, then its place in `src` (shaders flat).
    file: String,
    name: String,
    numbers: Vec<f64>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources() -> Vec<(String, String)> {
    let crates = [
        ("render", "shoal/shoal_render/src"),
        ("ui", "shoal/shoal_ui/src"),
        ("client", "game/client/src"),
        ("drawing", "game/drawing/src"),
    ];
    let mut found = Vec::new();
    for (short, path) in crates {
        let base = root().join(path);
        let mut folders = vec![base.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("a source folder") {
                let path = entry.expect("an entry").path();
                let shader = path.extension().is_some_and(|e| e == "wgsl");
                if path.is_dir() {
                    folders.push(path);
                } else if shader || path.extension().is_some_and(|e| e == "rs") {
                    let inside = path.strip_prefix(&base).expect("inside its crate");
                    let inside = inside.to_string_lossy().replace('\\', "/");
                    let inside = inside.strip_prefix("shaders/").unwrap_or(&inside);
                    let text = std::fs::read_to_string(&path).expect("a source");
                    found.push((format!("{short}/{inside}"), text));
                }
            }
        }
    }
    found.sort();
    found
}

/// Its numbers in order, types and signs of a vector left out; none where it is worked out.
fn numbers(value: &str) -> Option<Vec<f64>> {
    let mut value = value.to_owned();
    for shape in [
        "vec2<f32>",
        "vec3<f32>",
        "vec4<f32>",
        "Vec2::new",
        "Vec3::new",
        "Vec4::new",
    ] {
        value = value.replace(shape, "");
    }
    let parts = value.split(['(', ')', '[', ']', ',', ' ', '\n']);
    let read = |part: &str| {
        let bare = part.replace('_', "");
        let typed = ["f32", "f64", "u32", "i32", "usize", "u", "i", "f"];
        let bare = typed
            .iter()
            .find_map(|t| bare.strip_suffix(t))
            .unwrap_or(&bare);
        bare.parse::<f64>().ok()
    };
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    if let [one, "<<", by] = parts[..] {
        return Some(vec![read(one)? * 2f64.powf(read(by)?)]);
    }
    let read: Option<Vec<f64>> = parts.into_iter().map(read).collect();
    read.filter(|numbers| !numbers.is_empty())
}

fn constants(file: &str, text: &str) -> Vec<Constant> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices("const ") {
        let line = &text[text[..at].rfind('\n').map_or(0, |end| end + 1)..at];
        let open = line.trim_start();
        if !(open.is_empty() || open.starts_with("pub")) {
            continue;
        }
        let Some((told, _)) = text[at + 6..].split_once(';') else {
            continue;
        };
        // A Rust array's type holds a `;` of its own.
        let told = match told.split_once('=') {
            Some(_) => told,
            None => text[at + 6..]
                .split_inclusive(';')
                .take(2)
                .last()
                .map_or(told, |rest| {
                    let end = at + 6 + told.len() + 1 + rest.len();
                    &text[at + 6..end - 1]
                }),
        };
        let Some((name, value)) = told.split_once('=') else {
            continue;
        };
        let name = name.split(':').next().unwrap_or(name).trim();
        if let Some(numbers) = numbers(value) {
            found.push(Constant {
                file: file.to_owned(),
                name: name.to_owned(),
                numbers,
            });
        }
    }
    found
}

#[test]
fn a_number_told_twice_is_one_number() {
    let sources = sources();
    let all: Vec<Constant> = sources
        .iter()
        .flat_map(|(f, text)| constants(f, text))
        .collect();
    let numbers = |(file, name): Told| {
        let mut found = all.iter().filter(|c| c.file == file && c.name == name);
        let first = found.next();
        assert!(found.next().is_none(), "{name} is told twice in {file}");
        let first = first.unwrap_or_else(|| panic!("no number {name} in {file}"));
        first.numbers.clone()
    };
    for &(one, other) in SAME {
        let (a, b) = (numbers(one), numbers(other));
        assert_eq!(a, b, "{one:?} and {other:?} are one number");
    }
    // The view's is half of it: none of a real pixel's motion comes near.
    let half = numbers(("render/debug_view.wgsl", "NO_VELOCITY"))[0];
    assert_eq!(half * 2.0, numbers(("render/taa.rs", "NO_VELOCITY"))[0]);
}

#[test]
fn no_number_of_a_shader_is_told_again_unheld() {
    let sources = sources();
    let mut by_name: BTreeMap<String, Vec<Constant>> = BTreeMap::new();
    for (file, text) in &sources {
        for constant in constants(file, text) {
            by_name
                .entry(constant.name.clone())
                .or_default()
                .push(constant);
        }
    }
    let listed: BTreeSet<Told> = SAME.iter().flat_map(|&(one, other)| [one, other]).collect();
    let held =
        |constant: &Constant| listed.contains(&(constant.file.as_str(), constant.name.as_str()));
    let tested = |name: &str| {
        let rust = sources.iter().filter(|(file, _)| file.ends_with(".rs"));
        let told = [
            format!("\"const {name}: "),
            format!("(\"{name}\""),
            format!("const {name}: f32 = {{"),
        ];
        rust.filter_map(|(_, text)| text.split_once("#[cfg(test)]"))
            .any(|(_, tests)| told.iter().any(|told| tests.contains(told.as_str())))
    };
    let mut unheld = Vec::new();
    for (name, told) in &by_name {
        for shader in told.iter().filter(|c| c.file.ends_with(".wgsl")) {
            for other in told {
                let again = other.file != shader.file && other.numbers == shader.numbers;
                let small = shader
                    .numbers
                    .iter()
                    .all(|n| n.abs() <= 1.0 && n.fract() == 0.0);
                let known = held(shader) && held(other);
                if again && !small && !known && !APART.contains(&name.as_str()) && !tested(name) {
                    unheld.push(format!("{name}: {} and {}", shader.file, other.file));
                }
            }
        }
    }
    assert!(
        unheld.is_empty(),
        "held in SAME, or named in APART:\n{}",
        unheld.join("\n")
    );
}

#[test]
fn numbers_are_read_alike_in_both_languages() {
    let shader = "const A: vec2<f32> = vec2<f32>(1.1, -0.5);\nconst N: u32 = 32768u;";
    let rust =
        "pub(crate) const A: [f32; 2] = [1.1, -0.5];\nconst N: u32 = 1 << 15;\nconst B: f32 = A[0];";
    let read = |text| -> Vec<(String, Vec<f64>)> {
        let found = constants("x", text).into_iter();
        found.map(|c| (c.name, c.numbers)).collect()
    };
    assert_eq!(read(shader), read(rust));
    assert_eq!(read(shader).len(), 2, "what is worked out is none");
}
