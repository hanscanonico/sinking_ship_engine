//! CPU-side load times of every model and figure from the baked cache (no GPU is opened).
//!
//! ```sh
//! cargo run --release -p shoal_asset --bin bake -- assets
//! cargo run --release -p shoal_asset --example cache_bench          # add --gltf to compare
//! ```
//!
//! The first load in the process is "cold" (fresh process; the OS file cache may still hold the
//! files from the bake), the rest "warm". `--gltf` also times the old path, `load_gltf` on
//! each file in turn (its mip chains, made later at upload, are not counted).

use std::path::{Path, PathBuf};
use std::time::Instant;

use shoal_asset::bake::{default_cache_dir, find_models, load_all, load_or_bake, BakeOptions};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut glbs: Vec<PathBuf> = find_models(&root.join("models"));
    glbs.extend(find_models(&root.join("figures")));
    let cache = default_cache_dir();
    let with_gltf = std::env::args().any(|a| a == "--gltf");

    let t = Instant::now();
    let (lib, baked) = load_or_bake(&glbs, &cache, BakeOptions::default()).expect("load");
    let cold = t.elapsed().as_secs_f64();
    if let Some(r) = baked {
        println!(
            "(cache was stale: baked {} textures in {:.2} s first; cold number includes it)",
            r.textures.len(),
            r.seconds
        );
    }

    let mesh_bytes: usize = lib
        .models
        .iter()
        .flat_map(|m| {
            m.parts
                .iter()
                .map(|p| std::mem::size_of_val(m.vertices(p)) + std::mem::size_of_val(m.indices(p)))
        })
        .sum();
    let tex_bytes: usize = lib
        .textures
        .values()
        .map(|t| t.mips().iter().map(|m| m.len()).sum::<usize>())
        .sum();
    let parts: usize = lib.models.iter().map(|m| m.parts.len()).sum();
    println!(
        "{} models, {} parts, {} textures; {:.1} MiB read; uploads: {:.1} MiB meshes + {:.1} MiB textures",
        lib.models.len(),
        parts,
        lib.textures.len(),
        lib.file_bytes() as f64 / 1048576.0,
        mesh_bytes as f64 / 1048576.0,
        tex_bytes as f64 / 1048576.0,
    );

    // What the single upload thread does to every byte at least once: one memcpy.
    let t = Instant::now();
    let mut staging = Vec::with_capacity(mesh_bytes + tex_bytes);
    for m in &lib.models {
        for p in &m.parts {
            staging.extend_from_slice(bytemuck::cast_slice(m.vertices(p)));
            staging.extend_from_slice(bytemuck::cast_slice(m.indices(p)));
        }
    }
    for t in lib.textures.values() {
        for m in t.mips() {
            staging.extend_from_slice(m);
        }
    }
    let copy = t.elapsed().as_secs_f64();
    drop(staging);
    drop(lib);

    let mut warm = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        let lib = load_all(&glbs, &cache).expect("load");
        warm.push(t.elapsed().as_secs_f64());
        drop(lib);
    }
    warm.sort_by(f64::total_cmp);
    println!(
        "cache load, all {} files: cold {:.1} ms, warm median {:.1} ms (best {:.1}); upload memcpy {:.1} ms",
        glbs.len(),
        cold * 1000.0,
        warm[warm.len() / 2] * 1000.0,
        warm[0] * 1000.0,
        copy * 1000.0
    );

    if with_gltf {
        let t = Instant::now();
        for g in &glbs {
            shoal_asset::load_gltf(g).expect("gltf");
        }
        println!(
            "load_gltf, all {} files one by one: {:.2} s (plus CPU mips at upload)",
            glbs.len(),
            t.elapsed().as_secs_f64()
        );
    }
}
