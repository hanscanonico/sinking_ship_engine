//! Shader modules from `#import name` lines, each file put in the first time only (ADR 0061).

use std::collections::BTreeMap;
use std::fmt;

const FILES: &[(&str, &str)] = &[
    ("atmosphere", include_str!("shaders/atmosphere.wgsl")),
    ("bloom", include_str!("shaders/bloom.wgsl")),
    ("clear", include_str!("shaders/clear.wgsl")),
    ("clouds", include_str!("shaders/clouds.wgsl")),
    ("clusters", include_str!("shaders/clusters.wgsl")),
    ("coat", include_str!("shaders/coat.wgsl")),
    ("common", include_str!("shaders/common.wgsl")),
    ("contact", include_str!("shaders/contact.wgsl")),
    ("cube_face", include_str!("shaders/cube_face.wgsl")),
    ("debug_view", include_str!("shaders/debug_view.wgsl")),
    ("exposure", include_str!("shaders/exposure.wgsl")),
    ("fog_volume", include_str!("shaders/fog_volume.wgsl")),
    ("fullscreen", include_str!("shaders/fullscreen.wgsl")),
    ("fxaa", include_str!("shaders/fxaa.wgsl")),
    ("gtao", include_str!("shaders/gtao.wgsl")),
    ("history", include_str!("shaders/history.wgsl")),
    ("hiz", include_str!("shaders/hiz.wgsl")),
    ("ice", include_str!("shaders/ice.wgsl")),
    ("indirect", include_str!("shaders/indirect.wgsl")),
    ("instances", include_str!("shaders/instances.wgsl")),
    ("lens", include_str!("shaders/lens.wgsl")),
    ("lights", include_str!("shaders/lights.wgsl")),
    ("lit", include_str!("shaders/lit.wgsl")),
    ("local", include_str!("shaders/local.wgsl")),
    ("material", include_str!("shaders/material.wgsl")),
    (EXTENSION, include_str!("shaders/material_extension.wgsl")),
    ("motion", include_str!("shaders/motion.wgsl")),
    ("occlusion", include_str!("shaders/occlusion.wgsl")),
    ("ocean", include_str!("shaders/ocean.wgsl")),
    ("ocean_mips", include_str!("shaders/ocean_mips.wgsl")),
    ("ocean_sim", include_str!("shaders/ocean_sim.wgsl")),
    ("oct", include_str!("shaders/oct.wgsl")),
    ("pbr", include_str!("shaders/pbr.wgsl")),
    ("plated", include_str!("shaders/plated.wgsl")),
    ("plating", include_str!("shaders/plating.wgsl")),
    ("mirror", include_str!("shaders/mirror.wgsl")),
    ("probe", include_str!("shaders/probe.wgsl")),
    ("sh", include_str!("shaders/sh.wgsl")),
    ("catmull_rom", include_str!("shaders/catmull_rom.wgsl")),
    ("dither", include_str!("shaders/dither.wgsl")),
    ("probe_filter", include_str!("shaders/probe_filter.wgsl")),
    ("probe_sh", include_str!("shaders/probe_sh.wgsl")),
    ("ripples", include_str!("shaders/ripples.wgsl")),
    ("ripples_mips", include_str!("shaders/ripples_mips.wgsl")),
    ("room_box", include_str!("shaders/room_box.wgsl")),
    ("rooms", include_str!("shaders/rooms.wgsl")),
    ("screen", include_str!("shaders/screen.wgsl")),
    ("screen_pass", include_str!("shaders/screen_pass.wgsl")),
    ("sea_contact", include_str!("shaders/sea_contact.wgsl")),
    ("sea_wash", include_str!("shaders/sea_wash.wgsl")),
    (
        "shading_models",
        include_str!("shaders/shading_models.wgsl"),
    ),
    ("figure_detail", include_str!("shaders/figure_detail.wgsl")),
    ("shadow", include_str!("shaders/shadow.wgsl")),
    ("shadow_map", include_str!("shaders/shadow_map.wgsl")),
    ("shadows", include_str!("shaders/shadows.wgsl")),
    ("shutter", include_str!("shaders/shutter.wgsl")),
    ("skin_pbr", include_str!("shaders/skin_pbr.wgsl")),
    ("skin_shadow", include_str!("shaders/skin_shadow.wgsl")),
    ("sky", include_str!("shaders/sky.wgsl")),
    ("speed", include_str!("shaders/speed.wgsl")),
    ("splash", include_str!("shaders/splash.wgsl")),
    ("splash_bar", include_str!("shaders/splash_bar.wgsl")),
    ("sprites", include_str!("shaders/sprites.wgsl")),
    ("ssgi", include_str!("shaders/ssgi.wgsl")),
    ("ssr", include_str!("shaders/ssr.wgsl")),
    ("taa", include_str!("shaders/taa.wgsl")),
    ("taa_common", include_str!("shaders/taa_common.wgsl")),
    ("taa_finish", include_str!("shaders/taa_finish.wgsl")),
    ("tile_clear", include_str!("shaders/tile_clear.wgsl")),
    ("tonemap", include_str!("shaders/tonemap.wgsl")),
    ("under", include_str!("shaders/under.wgsl")),
    ("under_sea", include_str!("shaders/under_sea.wgsl")),
    ("under_view", include_str!("shaders/under_view.wgsl")),
    ("upscale", include_str!("shaders/upscale.wgsl")),
    ("wakes", include_str!("shaders/wakes.wgsl")),
    ("wakes_mips", include_str!("shaders/wakes_mips.wgsl")),
    ("wear", include_str!("shaders/wear.wgsl")),
    ("wet_map", include_str!("shaders/wet_map.wgsl")),
    ("window", include_str!("shaders/window.wgsl")),
];

/// Replaced by a material extension's file (`extension_file`, ADR 0066).
pub(crate) const EXTENSION: &str = "material_extension";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportError {
    /// `by` imports `name`, which is no file.
    Missing { name: String, by: Option<String> },
    /// The chain, from the file back to it.
    Circular(Vec<String>),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Missing { name, by: Some(by) } => {
                write!(f, "{by}.wgsl imports `{name}`, which is no shader file")
            }
            ImportError::Missing { name, by: None } => write!(f, "no shader file `{name}`"),
            ImportError::Circular(chain) => {
                write!(f, "circular import: {}", chain.join(" -> "))
            }
        }
    }
}

impl std::error::Error for ImportError {}

pub(crate) fn import_of(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix("#import ").map(str::trim)
}

pub(crate) fn file(name: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, text)| *text)
}

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|(n, _)| *n)
}

pub(crate) fn compose(name: &str) -> Result<String, ImportError> {
    compose_from(name, file)
}

pub(crate) fn compose_from<'a>(
    name: &str,
    files: impl Fn(&str) -> Option<&'a str>,
) -> Result<String, ImportError> {
    put(name, files).map(|(out, _)| out)
}

/// The whole module, and the file and line each of its lines comes from.
fn put<'a>(
    name: &str,
    files: impl Fn(&str) -> Option<&'a str>,
) -> Result<(String, Vec<(String, usize)>), ImportError> {
    let mut put = Put {
        files: &files,
        out: String::new(),
        from: Vec::new(),
        done: Vec::new(),
        path: Vec::new(),
    };
    put.file(name, None)?;
    Ok((put.out, put.from))
}

/// What the shaders have wrong, as wgpu would find it, with the file and line at fault (ADR 0444).
pub fn broken_shaders() -> Option<String> {
    broken_shaders_with(&ShaderFiles::new())
}

/// As `broken_shaders`, with `others` in the place of the built-in files they are named for.
pub fn broken_shaders_with(others: &ShaderFiles) -> Option<String> {
    let files = |name: &str| others.get(name).map(String::as_str).or(file(name));
    let added = others.keys().map(String::as_str);
    let built_in = names().map(|name| -> &str { name });
    let all = built_in.chain(added.filter(|name| file(name).is_none()));
    let mut wrong: Vec<Fault> = Vec::new();
    for fault in all.filter_map(|name| fault(name, files)) {
        // A file at fault is so in every module that imports it.
        if wrong.iter().all(|told| told.place != fault.place) {
            wrong.push(fault);
        }
    }
    let told: Vec<String> = wrong.iter().map(Fault::to_string).collect();
    (!told.is_empty()).then(|| told.join("\n"))
}

#[derive(Debug, PartialEq, Eq)]
struct Fault {
    place: String,
    why: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\n{}", self.place, self.why)
    }
}

fn fault<'a>(name: &str, files: impl Fn(&str) -> Option<&'a str>) -> Option<Fault> {
    let told = |place: Option<String>, why: String| Fault {
        place: place.unwrap_or_else(|| format!("{name}.wgsl")),
        why,
    };
    let (src, from) = match put(name, files) {
        Ok(put) => put,
        Err(why) => return Some(told(None, why.to_string())),
    };
    let place = |at: Option<naga::SourceLocation>| {
        let (file, line) = from.get(at?.line_number as usize - 1)?;
        Some(format!("{file}.wgsl:{line}"))
    };
    // What is shown numbers the whole module's lines.
    let shown = format!("{name}.wgsl with its imports");
    let module = match naga::front::wgsl::parse_str(&src) {
        Ok(module) => module,
        Err(e) => {
            let why = e.emit_to_string_with_path(&src, &shown);
            return Some(told(place(e.location(&src)), why));
        }
    };
    let flags = naga::valid::ValidationFlags::all();
    let e = naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
        .validate(&module)
        .err()?;
    let why = e.emit_to_string_with_path(&src, &shown);
    Some(told(place(e.location(&src)), why))
}

struct Put<'f, F> {
    files: &'f F,
    out: String,
    from: Vec<(String, usize)>,
    done: Vec<String>,
    path: Vec<String>,
}

impl<'a, F: Fn(&str) -> Option<&'a str>> Put<'_, F> {
    fn file(&mut self, name: &str, by: Option<&str>) -> Result<(), ImportError> {
        if let Some(at) = self.path.iter().position(|n| n == name) {
            let mut chain = self.path[at..].to_vec();
            chain.push(name.to_string());
            return Err(ImportError::Circular(chain));
        }
        if self.done.iter().any(|n| n == name) {
            return Ok(());
        }
        let text = (self.files)(name).ok_or_else(|| ImportError::Missing {
            name: name.to_string(),
            by: by.map(str::to_string),
        })?;
        self.path.push(name.to_string());
        for (at, line) in text.lines().enumerate() {
            match import_of(line) {
                Some(dep) => self.file(dep, Some(name))?,
                None => {
                    self.out.push_str(line);
                    self.out.push('\n');
                    self.from.push((name.to_string(), at + 1));
                }
            }
        }
        self.path.pop();
        self.done.push(name.to_string());
        Ok(())
    }
}

/// Its block bound at its size, then its WGSL; `None` the default, one vec4 (ADR 0066).
pub(crate) fn extension_file(extension: Option<&crate::MaterialExtension>) -> String {
    match extension {
        None => file(EXTENSION).expect("the default extension").to_string(),
        Some(e) => format!(
            "#import plated
@group(1) @binding(5) var<uniform> mat_ext: array<vec4<f32>, {}>;
{}
",
            e.vec4s, e.wgsl
        ),
    }
}

/// Shader files by name, without `.wgsl`, to stand in for the built-in ones (ADR 0648).
pub type ShaderFiles = BTreeMap<String, String>;

/// What a renderer's passes are made from: the built-in files, or others in their place.
#[derive(Clone)]
pub(crate) struct Sources {
    extension: String,
    others: ShaderFiles,
}

impl Sources {
    pub fn built_in(extension: Option<&crate::MaterialExtension>) -> Sources {
        Sources {
            extension: extension_file(extension),
            others: ShaderFiles::new(),
        }
    }

    pub fn with(&self, others: ShaderFiles) -> Sources {
        Sources {
            extension: self.extension.clone(),
            others,
        }
    }

    fn file(&self, name: &str) -> Option<&str> {
        if name == EXTENSION {
            return Some(&self.extension);
        }
        self.others.get(name).map(String::as_str).or(file(name))
    }

    pub fn source(&self, name: &str) -> String {
        compose_from(name, |n| self.file(n)).unwrap_or_else(|e| panic!("shader `{name}`: {e}"))
    }

    /// The built-in modules with a stage of their own that `other` would have made otherwise.
    pub fn changed_in(&self, other: &Sources) -> Vec<&'static str> {
        let stages = ["@vertex", "@fragment", "@compute"];
        let code = |text: &str| -> Vec<String> {
            (text.lines())
                .map(|line| line.split("//").next().unwrap_or("").trim().to_string())
                .filter(|line| !line.is_empty())
                .collect()
        };
        names()
            .filter(|name| file(name).is_some_and(|text| stages.iter().any(|s| text.contains(s))))
            .filter(|name| code(&self.source(name)) != code(&other.source(name)))
            .collect()
    }
}

/// Panics on a bad import: a bug in the shaders, which the tests below catch.
pub(crate) fn source(name: &str) -> String {
    compose(name).unwrap_or_else(|e| panic!("shader `{name}`: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn table<'a>(files: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<&'a str> {
        move |name| files.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
    }

    #[test]
    fn an_import_goes_where_it_stands_and_only_once() {
        let files = [
            ("a", "#import b\nfn a() {}\n#import c"),
            ("b", "fn b() {}"),
            ("c", "#import b\nfn c() {}"),
        ];
        let src = compose_from("a", table(&files)).unwrap();
        assert_eq!(src, "fn b() {}\nfn a() {}\nfn c() {}\n");
    }

    #[test]
    fn a_missing_file_is_named_with_its_importer() {
        let files = [("a", "#import nowhere")];
        let e = compose_from("a", table(&files)).unwrap_err();
        assert_eq!(
            e,
            ImportError::Missing {
                name: "nowhere".into(),
                by: Some("a".into())
            }
        );
        assert_eq!(
            e.to_string(),
            "a.wgsl imports `nowhere`, which is no shader file"
        );
    }

    #[test]
    fn a_circle_of_imports_is_named() {
        let files = [("a", "#import b"), ("b", "#import c"), ("c", "#import b")];
        let e = compose_from("a", table(&files)).unwrap_err();
        assert_eq!(e.to_string(), "circular import: b -> c -> b");
    }

    fn module(name: &str, src: &str) -> naga::Module {
        naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)))
    }

    /// The modules the renderer makes are among these.
    #[test]
    fn every_file_resolves_and_validates() {
        if let Some(wrong) = broken_shaders() {
            panic!("{wrong}");
        }
    }

    #[test]
    fn a_fault_is_told_by_its_own_files_line() {
        let long = "fn one() {}\nfn two() {}\n";
        let unread = [("a", "#import b\n#import c"), ("b", long), ("c", "\nfn {")];
        let told = fault("a", table(&unread)).expect("a fault");
        assert_eq!(told.place, "c.wgsl:2");
        assert!(told.why.contains("fn {"), "{told}");
        let wrong = [
            ("a", "#import b\nfn c() -> f32 {\n    return 1u;\n}"),
            ("b", long),
        ];
        let told = fault("a", table(&wrong)).expect("a fault");
        assert_eq!(told.place, "a.wgsl:3", "{told}");
        assert_eq!(fault("b", table(&wrong)), None);
        let nowhere = [("a", "#import nowhere")];
        let told = fault("a", table(&nowhere)).expect("a fault");
        assert_eq!(told.place, "a.wgsl");
        assert!(told.why.contains("a.wgsl imports `nowhere`"), "{told}");
    }

    #[test]
    fn every_file_in_the_folder_is_listed() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
        let on_disk: BTreeSet<String> = std::fs::read_dir(dir)
            .expect("src/shaders")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|e| e == "wgsl"))
            .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        let listed: BTreeSet<String> = names().map(str::to_string).collect();
        assert_eq!(on_disk, listed);
    }

    #[test]
    fn a_material_extension_is_put_in_where_plating_is_laid() {
        let extension = crate::MaterialExtension {
            wgsl: "#import plated
fn material_extension(p: vec2<f32>, fw: vec2<f32>, height: vec2<f32>, hand: f32,                    upright: f32, own: f32, o: ptr<function, Plated>) {
                       (*o).tone *= mat_ext[2].x * own;
}
"
                .into(),
            vec4s: 3,
        };
        let sources = Sources::built_in(Some(&extension));
        assert!((sources.extension).contains("var<uniform> mat_ext: array<vec4<f32>, 3>;"));
        for name in ["pbr", "clear", "skin_pbr"] {
            let src = sources.source(name);
            assert!(src.contains("mat_ext[2].x * own"), "{name}");
            let m = module(name, &src);
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&m)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        }
        assert_eq!(extension_file(None), file(EXTENSION).unwrap());
        assert!(source("plating").contains("if (mat.extension.x > 0.0) {"));
    }

    fn in_place_of(name: &str, text: &str) -> ShaderFiles {
        ShaderFiles::from([(name.to_string(), text.to_string())])
    }

    #[test]
    fn a_file_in_anothers_place_is_read_and_what_it_changes_named() {
        let own = Sources::built_in(None);
        let ocean = file("ocean").expect("ocean.wgsl");
        let noted = own.with(in_place_of("ocean", &format!("// A note.\n\n{ocean}")));
        assert!(noted.source("ocean").contains("// A note."));
        assert_eq!(own.changed_in(&noted), [""; 0], "a comment draws nothing");
        let added = format!("{ocean}\nfn added() {{}}\n");
        let other = own.with(in_place_of("ocean", &added));
        assert_eq!(own.changed_in(&other), ["ocean"]);
        let common = format!(
            "{}\nfn added() {{}}\n",
            file("common").expect("common.wgsl")
        );
        let wide = own.changed_in(&own.with(in_place_of("common", &common)));
        assert!(wide.contains(&"pbr") && wide.contains(&"ocean"), "{wide:?}");
        assert!(!wide.contains(&"common"), "it has no stage of its own");
    }

    #[test]
    fn a_fault_in_a_file_in_anothers_place_is_told() {
        let told = broken_shaders_with(&in_place_of("ocean", "fn {")).expect("a fault");
        assert!(told.starts_with("ocean.wgsl:1"), "{told}");
        let told = broken_shaders_with(&in_place_of("new", "#import nowhere")).expect("a fault");
        assert!(told.contains("new.wgsl imports `nowhere`"), "{told}");
    }

    fn declared(m: &naga::Module) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        out.extend(m.functions.iter().filter_map(|(_, f)| f.name.clone()));
        out.extend(m.entry_points.iter().map(|e| e.name.clone()));
        out.extend(m.types.iter().filter_map(|(_, t)| t.name.clone()));
        out.extend(m.constants.iter().filter_map(|(_, c)| c.name.clone()));
        out.extend(m.overrides.iter().filter_map(|(_, o)| o.name.clone()));
        out.extend(
            m.global_variables
                .iter()
                .filter_map(|(_, v)| v.name.clone()),
        );
        out
    }

    /// Comments and imports left out.
    fn own_words(text: &str) -> BTreeSet<String> {
        let mut words = BTreeSet::new();
        for line in text.lines().filter(|l| import_of(l).is_none()) {
            let code = line.split("//").next().unwrap_or("");
            words.extend(
                code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .filter(|w| !w.is_empty())
                    .map(str::to_string),
            );
        }
        words
    }

    /// Imports placed for the files after them: pbr.wgsl's sun cascades, read by lamps and shadows.
    const PLACED: &[(&str, &str)] = &[("pbr", "shadow_map")];

    /// Used: names something the import declares itself, not through its imports, or brings stages.
    #[test]
    fn no_import_is_unused() {
        let mut unused = Vec::new();
        for name in names() {
            let text = file(name).unwrap();
            let words = own_words(text);
            for dep in text.lines().filter_map(import_of) {
                let full = module(dep, &source(dep));
                if !full.entry_points.is_empty() || PLACED.contains(&(name, dep)) {
                    continue;
                }
                let dep_text = file(dep).unwrap();
                let imports: String = dep_text
                    .lines()
                    .filter(|l| import_of(l).is_some())
                    .map(|l| format!("{l}\n"))
                    .collect();
                let before = compose_from("_", |n| if n == "_" { Some(&imports) } else { file(n) })
                    .unwrap_or_else(|e| panic!("{dep}: {e}"));
                let inherited = declared(&module(dep, &before));
                if !declared(&full)
                    .difference(&inherited)
                    .any(|d| words.contains(d))
                {
                    unused.push(format!("{name} -> {dep}"));
                }
            }
        }
        assert!(unused.is_empty(), "unused imports: {unused:?}");
    }
}
