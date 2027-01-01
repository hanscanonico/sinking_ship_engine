//! The baked cache against the real art in `assets/` (skipped when the LFS files are absent).

use shoal_asset::baked::TexRole;
use std::path::{Path, PathBuf};

use shoal_asset::bake::{
    bake, bake_all, load_all, load_baked, load_or_bake, load_texture, model_cache_path,
    texture_cache_path, BakeOptions,
};
use shoal_asset::bc::{self, psnr, Quality, TexFormat};
use shoal_asset::{load_gltf, AssetError, Image};

fn assets() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let probe = std::fs::read(root.join("models/anchors.glb")).ok()?;
    // A Git LFS pointer is text; the real file starts with the glb magic.
    (probe.starts_with(b"glTF")).then_some(root)
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const FAST: BakeOptions = BakeOptions {
    compress: true,
    quality: Quality::Fast,
};

fn rgba(path: &Path) -> Image {
    let img = image::open(path).unwrap().to_rgba8();
    Image {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

#[test]
fn bake_round_trips_what_load_gltf_reads() {
    let Some(root) = assets() else { return };
    let cache = scratch("round_trip");
    let glbs = vec![
        root.join("models/furniture.glb"),
        root.join("models/machinery.glb"),
        root.join("figures/woman.glb"),
    ];
    let report = bake_all(&glbs, &cache, FAST).unwrap();
    assert!(report.models.iter().all(|m| !m.up_to_date));
    let lib = load_all(&glbs, &cache).unwrap();

    for (glb, baked) in glbs.iter().zip(&lib.models) {
        let model = load_gltf(glb).unwrap();
        let name = glb.display();
        assert_eq!(baked.parts.len(), model.parts.len(), "{name}");
        assert_eq!(baked.bounds_min, model.bounds_min);
        assert_eq!(baked.bounds_max, model.bounds_max);
        for (b, m) in baked.parts.iter().zip(&model.parts) {
            assert_eq!(b.root_name, m.root_name);
            assert_eq!(b.node_name, m.node_name);
            assert_eq!(b.material, m.material);
            assert_eq!(b.transform, m.transform);
            let bv: &[u8] = bytemuck::cast_slice(baked.vertices(b));
            let mv: &[u8] = bytemuck::cast_slice(&m.mesh.vertices);
            assert!(bv == mv, "{name} {}: vertices differ", m.node_name);
            assert_eq!(baked.indices(b), m.mesh.indices.as_slice());
        }
        assert_eq!(baked.materials.len(), model.materials.len());
        for (b, m) in baked.materials.iter().zip(&model.materials) {
            assert_eq!(b.name, m.name);
            assert_eq!(format!("{:?}", b.desc), format!("{:?}", m.desc));
            assert_eq!(b.base_color.is_some(), m.base_color.is_some());
            assert_eq!(b.normal.is_some(), m.normal.is_some());
            assert_eq!(b.orm.is_some(), m.orm.is_some());
            let role = |i: Option<usize>| i.map(|i| baked.textures[i].role);
            assert_eq!(
                role(b.base_color).unwrap_or(TexRole::BaseColor),
                TexRole::BaseColor
            );
            assert_eq!(role(b.normal).unwrap_or(TexRole::Normal), TexRole::Normal);
            assert_eq!(role(b.orm).unwrap_or(TexRole::Orm), TexRole::Orm);
            // Level 0 of each texture is the image load_gltf made, within BC error.
            for (bi, mi, channels) in [(b.base_color, m.base_color, 4), (b.orm, m.orm, 3)] {
                let (Some(bi), Some(mi)) = (bi, mi) else {
                    continue;
                };
                let tex = &lib.textures[&baked.textures[bi].key];
                let src = &model.images[mi];
                assert_eq!((tex.width, tex.height), (src.width, src.height));
                let p = psnr(&src.rgba, &tex.decode_rgba8(0), channels);
                assert!(p > 32.0, "{name} {}: {p:.1} dB", m.name);
            }
        }
    }
}

#[test]
fn block_compression_keeps_real_textures_close() {
    let Some(root) = assets() else { return };
    let tex = root.join("textures");
    let cases = [
        // Measured 49.9-52.1, 50.4-50.5, 43.6-47.4, 43.7 and 57.5 dB.
        ("deck_planks/base_color.jpg", TexFormat::Bc7Srgb, 4, 46.0),
        ("figure_hair/base_color.png", TexFormat::Bc7Srgb, 4, 46.0),
        ("hold_planks/orm.png", TexFormat::Bc7Unorm, 3, 40.0),
        ("carpet/normal.jpg", TexFormat::Bc5Unorm, 2, 40.0),
        ("figure_suit/normal.png", TexFormat::Bc5Unorm, 2, 50.0),
    ];
    for (file, format, channels, floor) in cases {
        let img = rgba(&tex.join(file));
        for q in [Quality::Fast, Quality::Normal] {
            let enc = bc::encode(format, &img, q, 8);
            assert_eq!(enc.len(), format.level_bytes(img.width, img.height));
            let dec = bc::decode(format, img.width, img.height, &enc);
            let p = psnr(&img.rgba, &dec, channels);
            println!("{file} {format:?} {q:?}: {p:.2} dB");
            assert!(p > floor, "{file} {format:?} {q:?}: {p:.2} dB < {floor}");
        }
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

/// As a shipped game unpacked anywhere: sources are named by their path from the cache.
#[test]
fn a_cache_moved_with_its_sources_still_loads() {
    let Some(root) = assets() else { return };
    let work = scratch("moved");
    let packed = work.join("packed");
    let glb = packed.join("assets/models/anchors.glb");
    copy(&root.join("models/anchors.glb"), &glb);
    for f in ["base_color.jpg", "orm.png", "normal.jpg"] {
        copy(
            &root.join("textures/painted_iron").join(f),
            &packed.join("assets/textures/painted_iron").join(f),
        );
    }
    bake(&glb, &packed.join("asset-cache"), FAST).unwrap();

    let unpacked = work.join("somewhere/else");
    std::fs::create_dir_all(unpacked.parent().unwrap()).unwrap();
    std::fs::rename(&packed, &unpacked).unwrap();
    let glb = unpacked.join("assets/models/anchors.glb");
    let (lib, report) = load_or_bake(
        std::slice::from_ref(&glb),
        &unpacked.join("asset-cache"),
        FAST,
    )
    .unwrap();
    assert!(report.is_none(), "the moved cache was baked again");
    assert_eq!(lib.models.len(), 1);
}

#[test]
fn a_changed_source_invalidates_the_cache() {
    let Some(root) = assets() else { return };
    let work = scratch("invalidation");
    let cache = work.join("cache");
    // anchors.glb refers to ../textures/painted_iron/*.
    let glb = work.join("models/anchors.glb");
    copy(&root.join("models/anchors.glb"), &glb);
    for f in ["base_color.jpg", "orm.png", "normal.jpg"] {
        copy(
            &root.join("textures/painted_iron").join(f),
            &work.join("textures/painted_iron").join(f),
        );
    }

    assert!(matches!(
        load_baked(&glb, &cache),
        Err(AssetError::Stale(_))
    ));
    let first = bake(&glb, &cache, FAST).unwrap();
    assert_eq!(first.textures.len(), 3);
    let before = load_baked(&glb, &cache).unwrap();

    // Same bytes, new mtime: still valid (the hash is checked when the stamp differs).
    let orm = work.join("textures/painted_iron/orm.png");
    let bytes = std::fs::read(&orm).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&orm, &bytes).unwrap();
    load_baked(&glb, &cache).unwrap();
    // A rebake then refreshes the stamp without redoing any texture.
    let again = bake(&glb, &cache, FAST).unwrap();
    assert!(again.textures.is_empty());
    assert!(!again.models[0].up_to_date);
    assert!(bake(&glb, &cache, FAST).unwrap().models[0].up_to_date);

    // Different pixels: stale until rebaked, and only that texture is redone.
    let mut img = image::open(&orm).unwrap().to_rgba8();
    img.get_pixel_mut(0, 0).0 = [1, 2, 3, 255];
    img.save(&orm).unwrap();
    assert!(matches!(
        load_baked(&glb, &cache),
        Err(AssetError::Stale(_))
    ));
    let rebaked = bake(&glb, &cache, FAST).unwrap();
    assert_eq!(rebaked.textures.len(), 1);
    assert_eq!(rebaked.textures[0].role, TexRole::Orm);
    let after = load_baked(&glb, &cache).unwrap();
    assert_ne!(before.key, after.key);
    let orm_key = |m: &shoal_asset::baked::BakedModel| {
        m.textures
            .iter()
            .find(|t| t.role == TexRole::Orm)
            .unwrap()
            .key
    };
    assert_ne!(orm_key(&before), orm_key(&after));
    load_texture(&cache, orm_key(&after)).unwrap();

    // Other options are another recipe: everything is redone.
    let rgba8 = BakeOptions {
        compress: false,
        ..FAST
    };
    let r = bake(&glb, &cache, rgba8).unwrap();
    assert_eq!(r.textures.len(), 3);
    let m = load_baked(&glb, &cache).unwrap();
    let t = load_texture(&cache, m.textures[0].key).unwrap();
    assert!(!t.format.is_bc());
    assert_eq!(t.mip_count(), 11); // 1024 down to 1

    // A damaged file is caught and load_or_bake recovers.
    let path = model_cache_path(&cache, &glb);
    let len = std::fs::metadata(&path).unwrap().len();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.truncate(len as usize / 2);
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        load_baked(&glb, &cache),
        Err(AssetError::Corrupt(_))
    ));
    let (lib, report) = load_or_bake(std::slice::from_ref(&glb), &cache, rgba8).unwrap();
    assert!(report.is_some());
    assert_eq!(lib.models.len(), 1);

    // So is a damaged texture, which the game could start no more with.
    let orm = orm_key(&lib.models[0]);
    let texture = texture_cache_path(&cache, orm);
    let bytes = std::fs::read(&texture).unwrap();
    std::fs::write(&texture, &bytes[..bytes.len() / 2]).unwrap();
    assert!(load_texture(&cache, orm).is_err());
    let (lib, report) = load_or_bake(std::slice::from_ref(&glb), &cache, rgba8).unwrap();
    assert_eq!(report.unwrap().textures.len(), 1, "that one alone");
    assert_eq!(lib.textures.len(), 3);

    // So is a file made with other vertex layouts (the header's hash of them at byte 40).
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[40] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        load_baked(&glb, &cache),
        Err(AssetError::Stale(_))
    ));
    let (_, report) = load_or_bake(std::slice::from_ref(&glb), &cache, rgba8).unwrap();
    assert!(!report.unwrap().models[0].up_to_date);
    load_baked(&glb, &cache).unwrap();
}
