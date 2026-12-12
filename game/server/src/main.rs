//! `last_one_dry_server` (the Unity port's `Program`): rooms served until `--matches` have
//! finished, Ctrl+C or SIGTERM, a frame at a time at headless_fps, each as long as it was.
//! ```text
//! last_one_dry_server --data=data --port=47923 --bind=0.0.0.0
//! ```

use server::{ServerArgs, ServerLoop, USAGE};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a stopped server waits for its closes to go out before the process ends.
const DRAIN: Duration = Duration::from_millis(300);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = ServerArgs::parse(&args);
    if parsed.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    let started = ServerLoop::start(
        &parsed,
        Box::new(std::io::stdout()),
        &mut std::io::stderr(),
        None,
    );
    let Some(mut served) = started else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    if let Err(error) = ctrlc::set_handler(move || asked.store(true, Ordering::Release)) {
        eprintln!("server: no Ctrl+C or SIGTERM handler ({error}): stop it by killing it");
    }

    let frame = 1.0 / f64::from(served.rules.headless_fps.max(1));
    let clock = Instant::now();
    let mut last = 0.0;
    while !served.served() && !stop.load(Ordering::Acquire) {
        let now = clock.elapsed().as_secs_f64();
        served.frame(now - last);
        last = now;
        let rest = frame - (clock.elapsed().as_secs_f64() - now);
        if rest > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(rest));
        }
    }

    served.stop();
    std::thread::sleep(DRAIN);
    ExitCode::SUCCESS
}
