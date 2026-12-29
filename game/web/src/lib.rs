//! What `page/worker.js` calls of the game besides the page's own events (`shoal_app::web`).
#![cfg(target_family = "wasm")]

use js_sys::{Array, Uint8Array};
use shoal_render::{GpuContext, GpuOptions};
use wasm_bindgen::prelude::*;

#[global_allocator]
static HEAP: shoal_os::heap::Heap = shoal_os::heap::Heap;

/// A worker's whole life, for each the game asks for.
#[wasm_bindgen]
pub fn serve() {
    shoal_os::web::thread::serve();
}

/// `shipped`, the packer's list; `kept`, a path and its bytes by turns, from earlier visits.
#[wasm_bindgen]
pub fn begin(shipped: &str, kept: Array, cores: usize, workers: usize) {
    let kept: Vec<(String, Vec<u8>)> = kept
        .to_vec()
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|[path, bytes]| {
            let bytes = bytes.dyn_ref::<Uint8Array>()?;
            Some((path.as_string()?, bytes.to_vec()))
        })
        .collect();
    shoal_os::web::begin(shipped, kept, cores, workers);
}

/// `given`, the arguments of a command line, a line each; the page asks for the frames after.
#[wasm_bindgen]
pub async fn play(
    canvas: web_sys::OffscreenCanvas,
    width: u32,
    height: u32,
    gpu_name: String,
    given: String,
) -> Result<(), String> {
    let on = wgpu::SurfaceTarget::OffscreenCanvas(canvas);
    let gpu = GpuContext::open(Some(on), GpuOptions::default()).await;
    let mut gpu = gpu.map_err(|why| why.to_string())?;
    // wgpu is told none, and the speed found is kept by it.
    gpu.info.name = gpu_name;
    shoal_render::time_passes(&gpu).await;
    let given: Vec<String> = given.lines().map(str::to_string).collect();
    last_one_dry::run_on_page(gpu, (width, height), &given);
    Ok(())
}
