//! Pictures baked by themselves (`load_or_bake_images`), on small pictures made here.

use std::path::{Path, PathBuf};

use shoal_asset::bake::{
    load_or_bake_images, texture_cache_path, BakeOptions, ImageSource, TexRole,
};
use shoal_asset::bc::{Quality, TexFormat};

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const RAW: BakeOptions = BakeOptions {
    compress: false,
    quality: Quality::Fast,
};

/// An 8x8 picture whose texel (x, y) is (32x, 32y, 200, 255).
fn picture(path: &Path, blue: u8) {
    let img = image::RgbImage::from_fn(8, 8, |x, y| {
        image::Rgb([(x * 32) as u8, (y * 32) as u8, blue])
    });
    img.save(path).unwrap();
}

#[test]
fn a_picture_bakes_once_and_loads_from_its_stamp() {
    let dir = scratch("images_once");
    let cache = dir.join("cache");
    let file = dir.join("orm.png");
    picture(&file, 200);
    let sources = [
        ImageSource::new(&file, TexRole::Orm),
        ImageSource::new(&file, TexRole::BaseColor),
    ];
    let first = load_or_bake_images(&sources, &cache, RAW).unwrap();
    assert_eq!(first.len(), 2);
    assert_ne!(first[0].key, first[1].key, "a role is part of the key");
    assert_eq!(first[0].format, TexFormat::Rgba8Unorm);
    assert_eq!(first[1].format, TexFormat::Rgba8Srgb);
    assert_eq!((first[0].width, first[0].height), (8, 8));
    assert_eq!(first[0].mip_count(), 4);
    let px = first[0].decode_rgba8(0);
    let at = |x: usize, y: usize| &px[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
    assert_eq!(at(3, 5), &[96, 160, 200, 255]);

    // Again: the same textures, not baked again.
    let made = std::fs::metadata(texture_cache_path(&cache, first[0].key))
        .unwrap()
        .modified()
        .unwrap();
    let again = load_or_bake_images(&sources, &cache, RAW).unwrap();
    assert_eq!(again[0].key, first[0].key);
    assert_eq!(again[1].key, first[1].key);
    let still = std::fs::metadata(texture_cache_path(&cache, first[0].key))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(made, still);

    // A changed picture is a new texture.
    picture(&file, 10);
    let changed = load_or_bake_images(&sources[..1], &cache, RAW).unwrap();
    assert_ne!(changed[0].key, first[0].key);
    assert_eq!(changed[0].decode_rgba8(0)[2], 10);
}

#[test]
fn a_remap_is_baked_into_the_picture_and_its_key() {
    let dir = scratch("images_remap");
    let cache = dir.join("cache");
    let file = dir.join("orm.png");
    picture(&file, 200);
    let plain = ImageSource::new(&file, TexRole::Orm);
    // HDRP's smoothness remapped to [0, 0.35]: roughness 1 - 0.35 (1 - g).
    let remap = [[0.0, 1.0], [0.65, 1.0], [0.0, 1.0]];
    let baked = load_or_bake_images(&[plain.clone(), plain.remapped(remap)], &cache, RAW).unwrap();
    assert_ne!(baked[0].key, baked[1].key);
    let px = baked[1].decode_rgba8(0);
    let at = |x: usize, y: usize| &px[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
    assert_eq!(at(0, 0), &[0, 166, 200, 255]);
    let g = (0.65 + 0.35 * 224.0 / 255.0) * 255.0;
    assert_eq!(at(7, 7)[1], (g as f32).round() as u8);
    assert_eq!(at(7, 7)[0], 224);
}
