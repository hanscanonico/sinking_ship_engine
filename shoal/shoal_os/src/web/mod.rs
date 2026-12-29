//! What a page gives: `page/worker.js` holds the other end of `js`.

pub mod fs;
pub(crate) mod js;
pub mod thread;

use std::sync::atomic::Ordering;

/// First of all: the files shipped, those kept from earlier visits, the cores, the workers coming.
pub fn begin(
    shipped: &str,
    kept: impl IntoIterator<Item = (String, Vec<u8>)>,
    cores: usize,
    workers: usize,
) {
    thread::CORES.store(cores.max(1), Ordering::Relaxed);
    thread::expect(workers);
    grown_ahead();
    fs::begin(shipped, kept);
}

/// To 2 GB at once: grown as it is needed, by 64 KB, each time stops every worker.
fn grown_ahead() {
    let halves = [(); 2].map(|()| Vec::<u8>::with_capacity(1 << 30));
    std::hint::black_box(&halves);
}
