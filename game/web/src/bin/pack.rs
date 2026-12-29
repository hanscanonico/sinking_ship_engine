//! Packs the game's files for a browser to fetch: `pack OUT [--most TEXELS]`, from the checkout.

#[cfg(target_family = "wasm")]
fn main() {}

#[cfg(not(target_family = "wasm"))]
fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("the folder to write");
    let most = match (args.next().as_deref(), args.next()) {
        (Some("--most"), Some(most)) => most.parse().expect("--most TEXELS"),
        _ => packing::MOST,
    };
    packing::pack(std::path::Path::new(&out), most);
}

#[cfg(not(target_family = "wasm"))]
mod packing {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::fs;
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::time::UNIX_EPOCH;

    use lzma_rust2::{LzmaOptions, LzmaWriter};
    use shoal_asset::bake;

    /// A texture's widest level, texels: a quarter of the download, and of the GPU's memory.
    pub const MOST: u32 = 1024;
    /// A file that packs smaller goes in one with the others, fetched before the game starts.
    const SMALL: usize = 96 << 10;
    /// Read as they are; the film's simulated waters are 230 MB, so a page has no film.
    const SHIPPED: [&str; 9] = [
        "data",
        "assets/audio",
        "assets/fonts",
        "assets/ui",
        "assets/CREDITS.md",
        "assets/models/icebergs.glb",
        "assets/textures/drop",
        "assets/textures/smoke",
        "assets/textures/spray",
    ];
    /// Known by size and time alone, which tell the baked files are of them.
    const KNOWN: [&str; 3] = ["assets/models", "assets/figures", "assets/textures"];

    fn files_under(at: &Path, found: &mut Vec<PathBuf>) {
        if at.is_file() {
            return found.push(at.to_path_buf());
        }
        let entries = fs::read_dir(at).unwrap_or_else(|why| panic!("{}: {why}", at.display()));
        let mut inside: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        inside.sort();
        inside.iter().for_each(|path| files_under(path, found));
    }

    fn modified(path: &Path) -> u64 {
        let modified = fs::metadata(path).and_then(|file| file.modified());
        let since = modified.expect("its time").duration_since(UNIX_EPOCH);
        since.map_or(0, |since| since.as_nanos() as u64)
    }

    fn packed(bytes: &[u8]) -> Vec<u8> {
        let how = LzmaOptions::with_preset(6);
        let len = Some(bytes.len() as u64);
        let mut into = LzmaWriter::new_use_header(Vec::new(), &how, len).expect("a packer");
        into.write_all(bytes).expect("packed");
        into.finish().expect("packed")
    }

    /// FNV-1a: a name that changes with what is in the file, so a browser may keep it for good.
    fn named(bytes: &[u8]) -> String {
        let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
        format!("{hash:016x}.bin")
    }

    struct Packed {
        at: String,
        len: usize,
        modified: u64,
        bytes: Vec<u8>,
    }

    pub fn pack(out: &Path, most: u32) {
        last_one_dry::bake();
        let root = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .expect("the checkout");
        let place = |path: &Path| {
            let path = fs::canonicalize(path).expect("a file there");
            let rel = path.strip_prefix(&root).expect("a file of the checkout");
            format!("/{}", rel.to_string_lossy().replace('\\', "/"))
        };
        let mut shipped = bake::files_read();
        for from in SHIPPED {
            files_under(&root.join(from), &mut shipped);
        }
        let packed = shoal_asset::par_map(&shipped, |path| {
            let mut bytes =
                fs::read(path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
            if path.extension().is_some_and(|x| x == "tex") {
                bytes = bake::smaller(bytes, most).expect("a texture");
            }
            Packed {
                at: place(path),
                len: bytes.len(),
                modified: modified(path),
                bytes: packed(&bytes),
            }
        });

        let files = out.join("files");
        let _ = fs::remove_dir_all(&files);
        fs::create_dir_all(&files).expect("the folder made");
        let (mut listed, mut small) = (String::new(), Vec::new());
        let mut sizes: BTreeMap<String, usize> = BTreeMap::new();
        for file in &packed {
            let kind = file.at.rsplit('.').next().unwrap_or_default().to_string();
            *sizes.entry(kind).or_default() += file.bytes.len();
            let url = if file.bytes.len() < SMALL {
                let from = small.len();
                small.extend_from_slice(&file.bytes);
                format!("@{from}+{}", file.bytes.len())
            } else {
                let name = named(&file.bytes);
                fs::write(files.join(&name), &file.bytes).expect("written");
                format!("files/{name}")
            };
            let _ = writeln!(
                listed,
                "{}\t{}\t{}\t{url}",
                file.at, file.len, file.modified
            );
        }
        let mut known = Vec::new();
        for from in KNOWN {
            files_under(&root.join(from), &mut known);
        }
        known.retain(|path| !shipped.contains(path));
        for path in &known {
            let len = fs::metadata(path).expect("a file there").len();
            let _ = writeln!(listed, "{}\t{len}\t{}\t", place(path), modified(path));
        }
        let bundle = named(&small);
        fs::write(files.join(&bundle), &small).expect("written");
        let all: usize = sizes.values().sum();
        let listed = format!("{bundle} {all}\n{listed}");
        fs::write(out.join("files.txt"), &listed).expect("written");
        println!(
            "packed {} files, {:.0} MB; {:.1} MB of it before the game starts",
            packed.len(),
            all as f64 / 1e6,
            small.len() as f64 / 1e6
        );
        for (kind, size) in sizes {
            println!("  {kind:8} {:7.1} MB", size as f64 / 1e6);
        }
    }
}
