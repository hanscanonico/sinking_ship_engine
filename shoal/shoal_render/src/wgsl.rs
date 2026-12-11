//! The shaders' files and how a module is put together from them (ADR 0061). A file names
//! each file it uses on a line of its own, `#import name`; that file's text (its own imports
//! put in the same way) goes where the line stands, the first time only.

use std::fmt;

/// Every file in `shaders/`, by the name an import gives it.
const FILES: &[(&str, &str)] = &[
    ("atmosphere", include_str!("shaders/atmosphere.wgsl")),
    ("bloom", include_str!("shaders/bloom.wgsl")),
    ("clear", include_str!("shaders/clear.wgsl")),
    ("clusters", include_str!("shaders/clusters.wgsl")),
    ("common", include_str!("shaders/common.wgsl")),
    ("contact", include_str!("shaders/contact.wgsl")),
    ("cube_face", include_str!("shaders/cube_face.wgsl")),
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
    ("lights", include_str!("shaders/lights.wgsl")),
    ("lit", include_str!("shaders/lit.wgsl")),
    ("local", include_str!("shaders/local.wgsl")),
    ("material", include_str!("shaders/material.wgsl")),
    (EXTENSION, include_str!("shaders/material_extension.wgsl")),
    ("motion", include_str!("shaders/motion.wgsl")),
    ("ocean", include_str!("shaders/ocean.wgsl")),
    ("ocean_mips", include_str!("shaders/ocean_mips.wgsl")),
    ("ocean_sim", include_str!("shaders/ocean_sim.wgsl")),
    ("pbr", include_str!("shaders/pbr.wgsl")),
    ("plated", include_str!("shaders/plated.wgsl")),
    ("plating", include_str!("shaders/plating.wgsl")),
    ("probe", include_str!("shaders/probe.wgsl")),
    ("probe_filter", include_str!("shaders/probe_filter.wgsl")),
    ("probe_sh", include_str!("shaders/probe_sh.wgsl")),
    ("rooms", include_str!("shaders/rooms.wgsl")),
    ("screen", include_str!("shaders/screen.wgsl")),
    ("screen_pass", include_str!("shaders/screen_pass.wgsl")),
    ("sea_contact", include_str!("shaders/sea_contact.wgsl")),
    (
        "shading_models",
        include_str!("shaders/shading_models.wgsl"),
    ),
    ("shadow", include_str!("shaders/shadow.wgsl")),
    ("shadow_map", include_str!("shaders/shadow_map.wgsl")),
    ("shadows", include_str!("shaders/shadows.wgsl")),
    ("skin_pbr", include_str!("shaders/skin_pbr.wgsl")),
    ("skin_shadow", include_str!("shaders/skin_shadow.wgsl")),
    ("sky", include_str!("shaders/sky.wgsl")),
    ("splash", include_str!("shaders/splash.wgsl")),
    ("sprites", include_str!("shaders/sprites.wgsl")),
    ("ssgi", include_str!("shaders/ssgi.wgsl")),
    ("ssr", include_str!("shaders/ssr.wgsl")),
    ("taa", include_str!("shaders/taa.wgsl")),
    ("taa_common", include_str!("shaders/taa_common.wgsl")),
    ("taa_finish", include_str!("shaders/taa_finish.wgsl")),
    ("tile_clear", include_str!("shaders/tile_clear.wgsl")),
    ("tonemap", include_str!("shaders/tonemap.wgsl")),
    ("upscale", include_str!("shaders/upscale.wgsl")),
    ("wear", include_str!("shaders/wear.wgsl")),
    ("window", include_str!("shaders/window.wgsl")),
];

/// The file a renderer made with a material extension puts the extension's in place of
/// (`extension_file`, ADR 0066).
pub(crate) const EXTENSION: &str = "material_extension";

/// Why a module could not be put together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportError {
    /// `by` imports `name`, which is no file.
    Missing { name: String, by: Option<String> },
    /// A file imports itself through the others: the chain, from it back to it.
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

/// The name a line imports, if it is an import.
pub(crate) fn import_of(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix("#import ").map(str::trim)
}

/// The text of the file `name`.
pub(crate) fn file(name: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, text)| *text)
}

/// The names of every file.
#[cfg(test)]
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|(n, _)| *n)
}

/// The module whose root is the file `name`, its imports put in.
pub(crate) fn compose(name: &str) -> Result<String, ImportError> {
    compose_from(name, file)
}

/// As `compose`, the files read through `files`.
pub(crate) fn compose_from<'a>(
    name: &str,
    files: impl Fn(&str) -> Option<&'a str>,
) -> Result<String, ImportError> {
    let mut put = Put {
        files: &files,
        out: String::new(),
        done: Vec::new(),
        path: Vec::new(),
    };
    put.file(name, None)?;
    Ok(put.out)
}

struct Put<'f, F> {
    files: &'f F,
    out: String,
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
        for line in text.lines() {
            match import_of(line) {
                Some(dep) => self.file(dep, Some(name))?,
                None => {
                    self.out.push_str(line);
                    self.out.push('\n');
                }
            }
        }
        self.path.pop();
        self.done.push(name.to_string());
        Ok(())
    }
}

/// The material extension's file: its blocks' binding, sized as it says, then its WGSL (ADR 0066).
/// None: the default file, which binds one vec4 and lays nothing.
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

/// As `source`, `extension` (an `extension_file`) read in place of the default extension's file.
pub(crate) fn source_with(name: &str, extension: &str) -> String {
    compose_from(name, |n| {
        if n == EXTENSION {
            Some(extension)
        } else {
            file(n)
        }
    })
    .unwrap_or_else(|e| panic!("shader `{name}`: {e}"))
}

/// The module whose root is the file `name`; a file missing or imported in a circle is a bug
/// in the shaders, which the tests below catch.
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

    /// Every file, as the root of a module, resolves, parses and validates: each names all it
    /// uses, and the modules the renderer makes are among these.
    #[test]
    fn every_file_resolves_and_validates() {
        for name in names() {
            let src = compose(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            let m = module(name, &src);
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&m)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        }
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

    /// A caller's material extension is put in the modules that lay plating, which then
    /// validate, its block bound at its size and its hook called; the default lays nothing.
    #[test]
    fn a_material_extension_is_put_in_where_plating_is_laid() {
        let extension = crate::MaterialExtension {
            wgsl: "#import plated
fn material_extension(p: vec2<f32>, fw: vec2<f32>, hand: f32,                    upright: f32, own: f32, o: ptr<function, Plated>) {
                       (*o).tone *= mat_ext[2].x * own;
}
"
                .into(),
            vec4s: 3,
        };
        let ext = extension_file(Some(&extension));
        assert!(ext.contains("var<uniform> mat_ext: array<vec4<f32>, 3>;"));
        for name in ["pbr", "clear", "skin_pbr"] {
            let src = source_with(name, &ext);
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

    /// The names a module declares at its top level.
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

    /// A file's own text: its comments and imports left out.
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

    /// Imports that stand where their text has always stood in the module, for the files after
    /// them: pbr.wgsl's sun cascades, which its lamps and shadows read.
    const PLACED: &[(&str, &str)] = &[("pbr", "shadow_map")];

    /// Every import is used: the importing file names something the imported one declares
    /// itself (not through its own imports), or the imported file brings stages.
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
