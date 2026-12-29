use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_namespace = shoal)]
extern "C" {
    pub fn say(line: &str);

    /// One more worker, which calls [`super::thread::serve`] once it is up.
    #[wasm_bindgen(js_name = moreWorkers)]
    pub fn more_workers();

    /// Waited for; None where the host does not give it.
    pub fn read(url: &str) -> Option<js_sys::Uint8Array>;

    /// For the next visit.
    pub fn keep(path: &str, bytes: &[u8]);
    pub fn forget(path: &str);
}
