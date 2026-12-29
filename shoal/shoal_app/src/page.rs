//! What the game asks of its page (`page/worker.js` answers).

use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_namespace = shoal)]
extern "C" {
    /// The browser takes the pointer at the player's next click where it will not now.
    pub fn grab(on: bool);
    pub fn fullscreen(on: bool);
    pub fn rumble(strong: f32, weak: f32);
    #[wasm_bindgen(js_name = screenOn)]
    pub fn screen_on(on: bool);
    /// What the player's keyboard prints on a key, where the browser says.
    #[wasm_bindgen(js_name = keyMark)]
    pub fn key_mark(code: &str) -> Option<String>;
    pub fn language() -> String;
    /// The frame being drawn is the player's to keep, as a download of that name.
    pub fn photo(name: &str);
    /// The first frame is drawn: the page takes its cover away.
    pub fn shown();
    /// The run is over; "" for the player's own leaving.
    pub fn over(why: &str);
}
