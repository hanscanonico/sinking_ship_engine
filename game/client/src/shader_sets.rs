//! `--shaders NAME=DIR,…`: a `shot`'s moment taken by other shader files too (ADR 0648).

use std::path::{Path, PathBuf};

use shoal_render::{Camera, DrawItem, Lighting, Renderer, ShaderFiles, ShaderSet};

/// A set's name, and the folder its files are read from.
pub type Told = (String, PathBuf);

/// Its width, its height and its RGBA8.
type Picture = (u32, u32, Vec<u8>);

/// As `--shaders` takes them: `old=DIR,new=DIR`.
pub fn told(given: &str) -> Result<Vec<Told>, String> {
    let mut sets: Vec<Told> = Vec::new();
    for one in given.split(',') {
        let (name, folder) = (one.split_once('='))
            .filter(|(name, folder)| !name.is_empty() && !folder.is_empty())
            .ok_or_else(|| format!("--shaders takes NAME=DIR,NAME=DIR, not \"{one}\""))?;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if !name.chars().all(plain) {
            return Err(format!("--shaders: letters and figures, not \"{name}\""));
        }
        if sets.iter().any(|(before, _)| before == name) {
            return Err(format!("--shaders names \"{name}\" twice"));
        }
        sets.push((name.into(), folder.into()));
    }
    Ok(sets)
}

#[derive(Default)]
pub struct ShaderSets {
    read: Vec<(String, ShaderFiles)>,
    made: Vec<(String, ShaderSet)>,
}

impl ShaderSets {
    /// Or what is wrong with them, told before the run waits for its place.
    pub fn read(told: &[Told]) -> Result<ShaderSets, String> {
        let mut read = Vec::new();
        for (name, folder) in told {
            let files = files_of(folder).map_err(|why| format!("--shaders {name}: {why}"))?;
            if let Some(wrong) = shoal_render::broken_shaders_with(&files) {
                return Err(format!("--shaders {name}: a shader is broken:\n{wrong}"));
            }
            read.push((name.clone(), files));
        }
        Ok(ShaderSets {
            read,
            made: Vec::new(),
        })
    }

    /// The moment by each set, without the overlay; made at the first asked for.
    pub fn taken(
        &mut self,
        r: &mut Renderer,
        items: &[DrawItem],
        (camera, light): (&Camera, &Lighting),
    ) -> Vec<(String, Picture)> {
        for (name, files) in self.read.drain(..) {
            let began = std::time::Instant::now();
            let set = r.shader_set(files);
            log::info!("--shaders {name}: made in {:?}", began.elapsed());
            if !set.left_as_built.is_empty() {
                let left = set.left_as_built.join(", ");
                let text = format!("--shaders {name}: NOT SHOWN, build it to see: {left}");
                log::warn!("{text}");
                println!("{text}");
            }
            self.made.push((name, set));
        }
        (self.made.iter_mut())
            .map(|(name, set)| (name.clone(), r.capture_by(set, items, camera, light)))
            .collect()
    }
}

fn files_of(folder: &Path) -> Result<ShaderFiles, String> {
    let told = |why: std::io::Error| format!("{}: {why}", folder.display());
    let mut files = ShaderFiles::new();
    for entry in std::fs::read_dir(folder).map_err(told)? {
        let path = entry.map_err(told)?.path();
        let name = path.file_stem().and_then(|stem| stem.to_str());
        if let (Some(name), true) = (name, path.extension().is_some_and(|e| e == "wgsl")) {
            files.insert(name.into(), std::fs::read_to_string(&path).map_err(told)?);
        }
    }
    if files.is_empty() {
        return Err(format!("no .wgsl file in {}", folder.display()));
    }
    Ok(files)
}

/// `a/b.png` as `name`'s: `a/b.name.png`.
pub fn path_of(path: &str, name: &str) -> String {
    let path = Path::new(path);
    let end = path
        .extension()
        .map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let file = format!("{stem}.{name}{end}");
    path.with_file_name(file)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_are_named_each_with_its_folder() {
        let sets = told("old=C:/a/b,new=../c").unwrap();
        assert_eq!(sets[0], ("old".into(), PathBuf::from("C:/a/b")));
        assert_eq!(sets[1], ("new".into(), PathBuf::from("../c")));
        for wrong in ["", "old", "=a", "old=", "a b=c", "a=b,a=c"] {
            assert!(told(wrong).unwrap_err().contains("--shaders"), "{wrong}");
        }
    }

    #[test]
    fn a_sets_shot_lies_beside_the_shot() {
        assert_eq!(path_of("out/a.png", "new"), "out/a.new.png");
        assert_eq!(path_of("a.b.png", "new"), "a.b.new.png");
    }

    #[test]
    fn a_folder_of_none_is_refused() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/play");
        let why = ShaderSets::read(&[("a".into(), folder)]).err().unwrap();
        assert!(why.contains("no .wgsl file"), "{why}");
        let nowhere = ShaderSets::read(&[("a".into(), "nowhere".into())]);
        assert!(nowhere.err().unwrap().contains("nowhere"));
    }
}
