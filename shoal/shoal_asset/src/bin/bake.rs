//! Bake glTF models and skinned figures into the asset cache. A glTF with a skin (everything
//! under `assets/figures`) is baked as a figure too: skeleton, clips, skinned parts and morph
//! targets, read back by `shoal_asset::bake::load_figures`.
//!
//! ```sh
//! cargo run --release -p shoal_asset --bin bake -- assets
//! cargo run --release -p shoal_asset --bin bake -- assets/models/deck.glb --cache out --quality fast
//! ```
//!
//! Arguments are folders (searched for .glb/.gltf) or files. Options: `--cache DIR` (default
//! `target/asset-cache`), `--quality fast|normal|high` (BC7 effort), `--rgba8` (no block
//! compression; precomputed mips only).

use std::path::PathBuf;
use std::process::ExitCode;

use shoal_asset::bake::{bake_all, default_cache_dir, find_models, BakeOptions};
use shoal_asset::bc::Quality;

fn mb(b: u64) -> f64 {
    b as f64 / (1024.0 * 1024.0)
}

fn main() -> ExitCode {
    let mut inputs = Vec::new();
    let mut cache = default_cache_dir();
    let mut options = BakeOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--cache" => cache = PathBuf::from(args.next().expect("--cache DIR")),
            "--rgba8" => options.compress = false,
            "--quality" => {
                options.quality = match args.next().as_deref() {
                    Some("fast") => Quality::Fast,
                    Some("normal") => Quality::Normal,
                    Some("high") => Quality::High,
                    q => {
                        eprintln!("--quality fast|normal|high, not {q:?}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    if inputs.is_empty() {
        inputs.push(PathBuf::from("assets"));
    }
    let mut glbs = Vec::new();
    for i in &inputs {
        if i.is_dir() {
            glbs.extend(find_models(i));
        } else {
            glbs.push(i.clone());
        }
    }
    if glbs.is_empty() {
        eprintln!("no .glb/.gltf under {inputs:?}");
        return ExitCode::FAILURE;
    }
    println!(
        "baking {} models into {} ({options:?})",
        glbs.len(),
        cache.display()
    );
    let report = match bake_all(&glbs, &cache, options) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("bake failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut textures = report.textures.clone();
    textures.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));
    if !textures.is_empty() {
        println!("\ntextures baked: {}", textures.len());
        println!(
            "  {:>8}  {:>9}  {:>8}  {:<9}  source",
            "ms", "size", "MiB", "format"
        );
        for t in &textures {
            let src: Vec<String> = t
                .sources
                .iter()
                .map(|p| {
                    let parts: Vec<_> = p.components().rev().take(2).collect();
                    parts
                        .iter()
                        .rev()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .collect();
            println!(
                "  {:>8.0}  {:>9}  {:>8.2}  {:<9}  {} ({:?})",
                t.seconds * 1000.0,
                format!("{}x{}", t.width, t.height),
                mb(t.cache_bytes),
                format!("{:?}", t.format),
                src.join(" + "),
                t.role,
            );
        }
    }
    println!("\nmodels: {}", report.models.len());
    println!(
        "  {:>8}  {:>6}  {:>9}  {:>9}  {:>4}  {:>10}  {:>10}  model",
        "ms", "parts", "vertices", "tris", "tex", "src MiB", "cache MiB"
    );
    for m in &report.models {
        let name = m.source.file_name().unwrap_or_default().to_string_lossy();
        if m.up_to_date {
            println!(
                "  {:>8}  {:>6}  {:>9}  {:>9}  {:>4}  {:>10.2}  {:>10.2}  {name} (up to date)",
                "-",
                "",
                "",
                "",
                m.textures,
                mb(m.source_bytes),
                mb(m.cache_bytes)
            );
        } else {
            println!(
                "  {:>8.0}  {:>6}  {:>9}  {:>9}  {:>4}  {:>10.2}  {:>10.2}  {name}",
                m.seconds * 1000.0,
                m.parts,
                m.vertices,
                m.triangles,
                m.textures,
                mb(m.source_bytes),
                mb(m.cache_bytes)
            );
        }
    }
    let figures: Vec<_> = report
        .models
        .iter()
        .filter(|m| m.figure.joints > 0)
        .collect();
    if !figures.is_empty() {
        println!("\nfigures baked (skeleton, clips, skinned parts and morphs in the model file):");
        for m in figures {
            let f = m.figure;
            println!(
                "  {:<12} {:>3} joints  {:>3} clips  {:>3} skinned parts  {:>3} morph targets",
                m.source.file_name().unwrap_or_default().to_string_lossy(),
                f.joints,
                f.clips,
                f.skinned_parts,
                f.morph_targets
            );
        }
    }
    let tex_cpu: f64 = report.textures.iter().map(|t| t.seconds).sum::<f64>() + 0.0;
    println!(
        "\ntotal: {:.2} s wall ({:.1} s of texture work on {} threads); sources {:.1} MiB -> cache {:.1} MiB",
        report.seconds,
        tex_cpu,
        std::thread::available_parallelism().map_or(1, |n| n.get()),
        mb(report.source_bytes),
        mb(report.cache_bytes),
    );
    ExitCode::SUCCESS
}
