//! On the real figures in `assets/figures`, skipped when the LFS files are absent.

use shoal_asset::baked::TexRole;
use std::path::{Path, PathBuf};

use glam::Vec3;
use shoal_asset::bake::{bake_all, find_models, load_figures, load_or_bake_figures, BakeOptions};
use shoal_asset::bc::Quality;
use shoal_asset::figure::{load_figure, Clip, Figure};
use shoal_asset::AssetError;
use shoal_mesh::SkinnedVertex;

fn assets() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let probe = std::fs::read(root.join("figures/woman.glb")).ok()?;
    // A Git LFS pointer is text; the real file starts with the glb magic.
    (probe.starts_with(b"glTF")).then_some(root)
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Textures do not matter here: plain mips bake fastest.
const RGBA8: BakeOptions = BakeOptions {
    compress: false,
    quality: Quality::Fast,
};

/// Nine features, eighteen a film's face moves (ADR 0369, 0558).
const FACES: [&str; 27] = [
    "JawWide",
    "JawNarrow",
    "ChinOut",
    "NoseLong",
    "NoseBroad",
    "NoseSmall",
    "CheekBones",
    "Gaunt",
    "Jowls",
    "MouthOpen",
    "MouthWide",
    "MouthRound",
    "LipsPressed",
    "MouthDown",
    "Smile",
    "Grimace",
    "Screams",
    "EyesWide",
    "EyesShut",
    "EyesSlit",
    "BrowsUp",
    "BrowsGrieved",
    "BrowsDown",
    "LookLeft",
    "LookRight",
    "LookUp",
    "LookDown",
];

/// The film's lead has a face of his own, beside those every figure has.
const SCULPTED: (&str, &str) = ("person", "Sculpted");

fn assert_same_figure(name: &str, baked: &Figure, gltf: &Figure) {
    assert_eq!(baked.skeleton, gltf.skeleton, "{name}: skeleton");
    assert_eq!(baked.parts.len(), gltf.parts.len(), "{name}: parts");
    for (b, g) in baked.parts.iter().zip(&gltf.parts) {
        assert_eq!(b.name, g.name);
        assert_eq!(b.material, g.material, "{name} {}", g.name);
        let (bv, gv): (&[u8], &[u8]) = (
            bytemuck::cast_slice(&b.vertices),
            bytemuck::cast_slice(&g.vertices),
        );
        assert!(bv == gv, "{name} {}: vertices differ", g.name);
        assert_eq!(b.indices, g.indices, "{name} {}", g.name);
        assert_eq!(b.morphs, g.morphs, "{name} {}: morphs", g.name);
    }
    assert_eq!(baked.clips, gltf.clips, "{name}: clips");

    // Sampled poses agree too, between keys and past the ends.
    let mut a = baked.skeleton.rest_pose();
    let mut b = gltf.skeleton.rest_pose();
    for (cb, cg) in baked.clips.iter().zip(&gltf.clips) {
        for k in [0.0, 0.013, 0.25, 0.5, 0.618, 0.97, 1.0, 1.4] {
            let t = k * cg.duration;
            cb.sample(t, true, &mut a);
            cg.sample(t, true, &mut b);
            for (x, y) in a.iter().zip(&b) {
                assert!(x.t.abs_diff_eq(y.t, 1e-5), "{name} {} at {t}", cg.name);
                assert!(x.s.abs_diff_eq(y.s, 1e-5), "{name} {} at {t}", cg.name);
                assert!(x.r.dot(y.r).abs() > 1.0 - 1e-5, "{name} {} at {t}", cg.name);
            }
        }
    }

    assert_eq!(baked.materials.len(), gltf.materials.len());
    for (b, g) in baked.materials.iter().zip(&gltf.materials) {
        assert_eq!(b.name, g.name);
        assert_eq!(format!("{:?}", b.desc), format!("{:?}", g.desc));
        assert_eq!(b.look, g.look, "{name} {}", g.name);
        assert_eq!(b.base_color.is_some(), g.base_color.is_some());
        assert_eq!(b.normal.is_some(), g.normal.is_some());
        assert_eq!(b.orm.is_some(), g.orm.is_some());
    }
    assert!(baked.images.is_empty());
}

/// Bit-exact vertices, the same skeleton, clips, morph targets and material hooks.
#[test]
fn baked_figures_match_load_figure() {
    let Some(root) = assets() else { return };
    let glbs = find_models(&root.join("figures"));
    assert_eq!(glbs.len(), 7, "{glbs:?}");
    let cache = scratch("figures_round_trip");
    let report = bake_all(&glbs, &cache, RGBA8).unwrap();
    for m in &report.models {
        assert!(m.figure.joints > 0 && m.figure.clips == 76, "{m:?}");
        assert!(m.figure.morph_targets >= FACES.len(), "{m:?}");
    }
    let lib = load_figures(&glbs, &cache).unwrap();
    assert_eq!(lib.figures.len(), glbs.len());

    for (glb, baked) in glbs.iter().zip(&lib.figures) {
        let name = glb.file_stem().unwrap().to_string_lossy().into_owned();
        let gltf = load_figure(glb).unwrap();
        let fig = &baked.figure;
        assert_same_figure(&name, fig, &gltf);

        // Texture indices point at baked files of the right role.
        for m in &fig.materials {
            for (i, role) in [
                (m.base_color, TexRole::BaseColor),
                (m.normal, TexRole::Normal),
                (m.orm, TexRole::Orm),
            ] {
                let Some(i) = i else { continue };
                let t = baked.textures[i];
                assert_eq!(t.role, role);
                assert!(lib.textures.contains_key(&t.key));
            }
        }

        // The faces are on the body, and the tint and skin hooks came through.
        let (who, own) = SCULPTED;
        let mut faces = fig.morph_names();
        let all = faces.len();
        assert_eq!(faces.contains(&own), name == who, "{name}");
        faces.retain(|face| *face != own);
        assert_eq!(faces, FACES, "{name}");
        let body = fig.parts.iter().find(|p| p.name == "Body").unwrap();
        assert_eq!(body.morphs.len(), all, "{name}");
        assert!(body.morphs.iter().all(|m| !m.vertices.is_empty()
            && m.normals.len() == m.vertices.len()
            && m.vertices.len() < body.vertices.len()));
        let skin = fig.materials.iter().find(|m| m.name == "Skin").unwrap();
        assert_eq!(skin.look.tint_slot, None);
        assert_eq!(skin.look.skins.len(), 6);
        let leather = fig
            .materials
            .iter()
            .find(|m| m.name == "Boots.Leather")
            .unwrap();
        assert_eq!(leather.look.tint_slot.as_deref(), Some("Boots.Leather"));
    }
}

/// Acts once laid down over the one before had their first keys metres under the deck.
#[test]
fn no_move_has_its_hips_through_the_floor() {
    let Some(root) = assets() else { return };
    for glb in find_models(&root.join("figures")) {
        let figure = load_figure(&glb).unwrap();
        let mut pose = figure.skeleton.rest_pose();
        let afloat = |clip: &&Clip| !matches!(clip.name.as_str(), "Swim" | "Tread");
        for clip in figure.clips.iter().filter(afloat) {
            for share in [0.0, 0.05, 0.3, 0.6, 1.0] {
                clip.sample(share * clip.duration, false, &mut pose);
                let hips = figure.skeleton.global_of(&pose, "pelvis").unwrap();
                let high = hips.w_axis.y;
                let named = format!("{} {} at {share}", glb.display(), clip.name);
                assert!((0.05..1.6).contains(&high), "{named}: {high} m");
            }
        }
    }
}

/// Skin sunk under a man's clothes once went on past his wrists, and his fingers were inside out.
#[test]
fn no_hand_is_turned_inside_out() {
    const OF_A_HAND: [&str; 6] = ["hand_", "thumb_", "index_", "middle_", "ring_", "pinky_"];
    let Some(root) = assets() else { return };
    for glb in find_models(&root.join("figures")) {
        let Figure {
            skeleton, parts, ..
        } = load_figure(&glb).unwrap();
        let body = parts.iter().find(|part| part.name == "Body").unwrap();
        let on_a_hand = |corner: &SkinnedVertex| {
            let most = (0..4).max_by(|&a, &b| corner.weights[a].total_cmp(&corner.weights[b]));
            let joint = corner.joints[most.unwrap()] as usize;
            let bone = &skeleton.names[skeleton.joint_nodes[joint]];
            OF_A_HAND.iter().any(|of| bone.starts_with(of))
        };
        let (mut faces, mut turned) = (0, 0);
        for face in body.indices.as_chunks::<3>().0 {
            let [a, b, c] = face.map(|corner| &body.vertices[corner as usize]);
            if ![a, b, c].into_iter().all(on_a_hand) {
                continue;
            }
            let [p, q, r] = [a, b, c].map(|corner| Vec3::from(corner.base.pos));
            let out: Vec3 = [a, b, c].map(|v| Vec3::from(v.base.normal)).iter().sum();
            faces += 1;
            turned += usize::from((q - p).cross(r - p).dot(out) < 0.0);
        }
        assert!(faces > 5000, "{}: {faces} faces", glb.display());
        assert_eq!(turned, 0, "{}: of {faces} faces", glb.display());
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

#[test]
fn a_changed_figure_invalidates_the_cache() {
    let Some(root) = assets() else { return };
    let work = scratch("figure_invalidation");
    let cache = work.join("cache");
    let glb = work.join("figures/woman.glb");
    copy(&root.join("figures/woman.glb"), &glb);
    let doc = gltf::Gltf::open(&glb).unwrap();
    for img in doc.images() {
        if let gltf::image::Source::Uri { uri, .. } = img.source() {
            copy(
                &root.join("figures").join(uri),
                &work.join("figures").join(uri),
            );
        }
    }
    let glbs = vec![glb.clone()];

    assert!(matches!(
        load_figures(&glbs, &cache),
        Err(AssetError::Stale(_))
    ));
    let (lib, report) = load_or_bake_figures(&glbs, &cache, RGBA8).unwrap();
    assert!(report.is_some());
    assert!(lib.figures[0].figure.clip("Walk").is_some());
    let (_, report) = load_or_bake_figures(&glbs, &cache, RGBA8).unwrap();
    assert!(report.is_none(), "an unchanged figure loads straight away");

    // Rename the walk in the glTF's JSON (same length, so the file stays valid).
    let mut bytes = std::fs::read(&glb).unwrap();
    let at = bytes
        .windows(6)
        .position(|w| w == b"\"Walk\"")
        .expect("a clip named Walk");
    bytes[at + 2] = b'o';
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&glb, &bytes).unwrap();
    assert!(matches!(
        load_figures(&glbs, &cache),
        Err(AssetError::Stale(_))
    ));
    let (lib, report) = load_or_bake_figures(&glbs, &cache, RGBA8).unwrap();
    let report = report.expect("rebaked");
    assert!(report.textures.is_empty(), "the textures did not change");
    let fig = &lib.figures[0].figure;
    assert!(fig.clip("Walk").is_none() && fig.clip("Wolk").is_some());
    assert_same_figure("woman (changed)", fig, &load_figure(&glb).unwrap());
}
