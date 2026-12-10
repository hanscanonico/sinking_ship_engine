//! A mesh's second UVs (glTF's `TEXCOORD_1`, `Vertex::uv1`) through the direct loads and the
//! baked cache, on small models made here.

use std::path::{Path, PathBuf};

use shoal_asset::bake::{load_or_bake, load_or_bake_figures, BakeOptions};
use shoal_asset::bc::Quality;
use shoal_asset::figure::load_figure;
use shoal_asset::{load_gltf, load_gltf_meshes, Model};
use shoal_mesh::Vertex;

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

/// A triangle's corners, and its places on a baked picture: inside it, on its edges, and one
/// off it (a file may stray; it is kept within).
const POSITIONS: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
const SECOND: [[f32; 2]; 3] = [[0.25, 0.5], [1.0, 0.0], [1.5, -0.25]];
/// The same as a file may hold them, as `u16`s that stand for 0 to 1.
const SECOND_U16: [[u16; 2]; 3] = [[12345, 1], [65535, 0], [32768, 65534]];

/// A buffer being put together, with its views and accessors as glTF's JSON lists them.
#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
}

impl Buffer {
    /// An array added, 4-byte aligned; gives its accessor's index. `kind`: the component type,
    /// the type, whether it is normalized, and the rest of its accessor's JSON.
    fn add(&mut self, data: &[u8], count: usize, kind: (u32, &str, bool), more: &str) -> usize {
        while !self.bytes.len().is_multiple_of(4) {
            self.bytes.push(0);
        }
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{}}}"#,
            self.bytes.len(),
            data.len()
        ));
        self.bytes.extend_from_slice(data);
        let (component, ty, normalized) = kind;
        self.accessors.push(format!(
            r#"{{"bufferView":{},"componentType":{component},"count":{count},"type":"{ty}","normalized":{normalized}{more}}}"#,
            self.views.len() - 1
        ));
        self.accessors.len() - 1
    }

    fn floats<const N: usize>(&mut self, data: &[[f32; N]], more: &str) -> usize {
        let ty = ["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1];
        self.add(
            bytemuck::cast_slice(data),
            data.len(),
            (5126, ty, false),
            more,
        )
    }

    fn positions(&mut self) -> usize {
        self.floats(&POSITIONS, r#","min":[0,0,0],"max":[1,1,0]"#)
    }
}

/// A .glb of `json` (its buffer's length filled in here) and `buffer`.
fn glb(json: &str, buffer: &Buffer) -> Vec<u8> {
    let mut bin = buffer.bytes.clone();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],"accessors":[{}],{json}}}"#,
        bin.len(),
        buffer.views.join(","),
        buffer.accessors.join(",")
    )
    .into_bytes();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

/// Three triangles, a node each: `baked` with float second UVs, `packed` with `u16` ones,
/// `bare` with none.
fn model() -> Vec<u8> {
    let mut b = Buffer::default();
    let pos = b.positions();
    let uv = b.floats(&[[0.0f32, 0.0], [2.0, 0.0], [0.0, 3.0]], "");
    let floats = b.floats(&SECOND, "");
    let packed = b.add(
        bytemuck::cast_slice(&SECOND_U16),
        3,
        (5123, "VEC2", true),
        "",
    );
    let json = format!(
        r#""scene":0,"scenes":[{{"nodes":[0,1,2]}}],
        "nodes":[{{"name":"baked","mesh":0}},{{"name":"packed","mesh":1}},{{"name":"bare","mesh":2}}],
        "meshes":[
          {{"primitives":[{{"attributes":{{"POSITION":{pos},"TEXCOORD_0":{uv},"TEXCOORD_1":{floats}}}}}]}},
          {{"primitives":[{{"attributes":{{"POSITION":{pos},"TEXCOORD_0":{uv},"TEXCOORD_1":{packed}}}}}]}},
          {{"primitives":[{{"attributes":{{"POSITION":{pos},"TEXCOORD_0":{uv}}}}}]}}]"#
    );
    glb(&json, &b)
}

/// One skinned triangle on one joint, with second UVs.
fn figure() -> Vec<u8> {
    let mut b = Buffer::default();
    let pos = b.positions();
    let second = b.floats(&SECOND, "");
    let joints = b.add(&[0u8; 12], 3, (5121, "VEC4", false), "");
    let weights = b.floats(&[[1.0f32, 0.0, 0.0, 0.0]; 3], "");
    let json = format!(
        r#""scene":0,"scenes":[{{"nodes":[0,1]}}],
        "nodes":[{{"name":"Hips"}},{{"name":"Body","mesh":0,"skin":0}}],
        "skins":[{{"joints":[0]}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{pos},"TEXCOORD_1":{second},"JOINTS_0":{joints},"WEIGHTS_0":{weights}}}}}]}}]"#
    );
    glb(&json, &b)
}

/// A node's corners' second UVs, as the vertices hold them.
fn second_of(model: &Model, node: &str) -> Vec<[u16; 2]> {
    let part = model
        .parts
        .iter()
        .find(|p| p.node_name == node)
        .unwrap_or_else(|| panic!("no part {node}"));
    part.mesh.vertices.iter().map(|v| v.uv1).collect()
}

/// Second UVs come through both direct loads and the baked cache as the same `u16`s: a
/// float's rounded and kept within the picture, a file's own `u16`s to the bit, none as (0, 0).
#[test]
fn second_uvs_come_through_the_loads_and_the_cache() {
    let dir = scratch("second_uv");
    let file = dir.join("worn.glb");
    std::fs::write(&file, model()).unwrap();
    let full = load_gltf(&file).expect("the full load");
    let bare = load_gltf_meshes(&file).expect("the meshes alone");
    for model in [&full, &bare] {
        assert_eq!(model.parts.len(), 3);
        assert_eq!(
            second_of(model, "baked"),
            [[16384, 32768], [65535, 0], [65535, 0]]
        );
        assert_eq!(second_of(model, "baked"), SECOND.map(Vertex::uv1_from));
        assert_eq!(second_of(model, "packed"), SECOND_U16);
        assert_eq!(second_of(model, "bare"), [[0, 0]; 3]);
        // The first UVs are untouched by the second.
        let part = &model.parts[0];
        assert_eq!(part.mesh.vertices[1].uv, [2.0, 0.0], "{}", part.node_name);
    }

    // Baked, then read again from the cache: the vertices `load_gltf` gives, to the byte.
    let cache = dir.join("cache");
    let files = [file];
    for pass in ["baked", "cached"] {
        let (library, report) = load_or_bake(&files, &cache, RAW).expect(pass);
        assert_eq!(report.is_some(), pass == "baked");
        let baked = &library.models[0];
        assert_eq!(baked.parts.len(), full.parts.len());
        for (b, m) in baked.parts.iter().zip(&full.parts) {
            assert_eq!(b.node_name, m.node_name);
            let (bv, mv): (&[u8], &[u8]) = (
                bytemuck::cast_slice(baked.vertices(b)),
                bytemuck::cast_slice(&m.mesh.vertices),
            );
            assert_eq!(bv, mv, "{pass} {}", m.node_name);
            let second: Vec<[u16; 2]> = baked.vertices(b).iter().map(|v| v.uv1).collect();
            assert_eq!(second, second_of(&full, &m.node_name), "{pass}");
        }
    }
}

/// A figure's skinned corners carry their second UVs too, from the glTF and from the cache.
#[test]
fn a_figures_second_uvs_come_through_too() {
    let dir = scratch("second_uv_figure");
    let file = dir.join("figure.glb");
    std::fs::write(&file, figure()).unwrap();
    let read = load_figure(&file).expect("the figure");
    let second = |vertices: &[shoal_mesh::SkinnedVertex]| -> Vec<_> {
        vertices.iter().map(|v| v.base.uv1).collect()
    };
    assert_eq!(read.parts.len(), 1);
    assert_eq!(
        second(&read.parts[0].vertices),
        SECOND.map(Vertex::uv1_from)
    );
    assert_eq!(read.parts[0].vertices[0].weights, [1.0, 0.0, 0.0, 0.0]);
    let (library, _) = load_or_bake_figures(&[file], &dir.join("cache"), RAW).expect("baked");
    let baked = &library.figures[0].figure;
    assert_eq!(
        second(&baked.parts[0].vertices),
        second(&read.parts[0].vertices)
    );
}
