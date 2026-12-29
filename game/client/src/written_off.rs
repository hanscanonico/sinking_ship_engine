//! Files packed and written off the frame, all of them whole before the game lets go.

use shoal_os::thread::JoinHandle;

#[derive(Default)]
pub struct WrittenOff(Vec<JoinHandle<()>>);

impl WrittenOff {
    pub fn start(&mut self, work: impl FnOnce() + Send + 'static) {
        self.0.retain(|writing| !writing.is_finished());
        self.0.push(shoal_os::thread::spawn(work));
    }

    pub fn join(&mut self) {
        for writing in self.0.drain(..) {
            let _ = writing.join();
        }
    }
}

impl Drop for WrittenOff {
    fn drop(&mut self) {
        self.join();
    }
}
