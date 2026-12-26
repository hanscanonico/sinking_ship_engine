//! The GPU timed as the game does (ADR 0560); `SHOAL_LOW_POWER=1` for the integrated one.

use shoal_render::{pass_ms, GpuContext, GpuOptions};

fn main() {
    let times = std::env::args().nth(1).and_then(|s| s.parse().ok());
    let ctx = GpuContext::with_options(None, GpuOptions::from_env()).expect("a GPU");
    println!("{} ({})", ctx.info.name, ctx.info.backend);
    for _ in 0..times.unwrap_or(5) {
        let start = std::time::Instant::now();
        println!("{:?} ms, in {:.0?}", pass_ms(&ctx), start.elapsed());
    }
}
