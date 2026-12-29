//! Hosts the must-sink rule's bakes side by side; the rule starts no thread itself (ADR 0088).

use sim::match_config::MatchConfig;
use sim::sinking::must_sink::Bake;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// Steps a bake takes between looks at whether it is still wanted.
const SLICE: i64 = 8;

const LOOK: Duration = Duration::from_millis(20);

/// One host at a time, or two hosts of one rule would bake its hits twice.
static HOST: Mutex<()> = Mutex::new(());

/// False where a thread could not be had: the next to ask bakes the rest in turn.
pub fn sinking_beside(config: &MatchConfig, width: usize) -> bool {
    sinking_beside_until(config, width, &AtomicBool::new(false))
}

/// A rule given up on `stop` is finished in turn by whoever asks its sinking next.
pub fn sinking_beside_until(config: &MatchConfig, width: usize, stop: &AtomicBool) -> bool {
    let Some(choosing) = config.choosing() else {
        return true;
    };
    let _host = HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    shoal_os::thread::scope(|scope| {
        let (ended, back) = mpsc::channel::<(usize, Bake)>();
        let mut running: Vec<(usize, Arc<AtomicBool>)> = Vec::new();
        let mut keys = 0;
        'baking: while !choosing.borrow().is_done() && !stop.load(Ordering::Acquire) {
            while running.len() < width.max(1) {
                let next = choosing.borrow_mut().next();
                let Some(mut bake) = next else {
                    break;
                };
                let key = keys;
                keys += 1;
                let wanted = Arc::new(AtomicBool::new(true));
                let (still, ended) = (Arc::clone(&wanted), ended.clone());
                let spawned = shoal_os::thread::Builder::new()
                    .name("her sinking".into())
                    .spawn_scoped(scope, move || {
                        while still.load(Ordering::Acquire) {
                            if bake.run(SLICE) {
                                let _ = ended.send((key, bake));
                                return;
                            }
                        }
                    });
                if spawned.is_err() {
                    // The bake handed out stays the rule's to run, in turn (`Choosing::work`).
                    break 'baking;
                }
                running.push((key, wanted));
            }
            if running.is_empty() {
                break;
            }
            let first = match shoal_os::received_within(&back, LOOK) {
                Ok(first) => Some(first),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            for (key, bake) in first.into_iter().chain(back.try_iter()) {
                running.retain(|(running_key, _)| *running_key != key);
                choosing.borrow_mut().baked(bake);
            }
        }
        // Bakes no longer wanted end at their next slice: the scope waits for them.
        for (_, wanted) in &running {
            wanted.store(false, Ordering::Release);
        }
        choosing.borrow().is_done()
    })
}
