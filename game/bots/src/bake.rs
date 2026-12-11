//! Her sinking chosen with the must-sink rule's bakes side by side (ADR 0088): a host of the
//! rule's (`sim::sinking::must_sink::Choosing`), which starts no thread of its own.

use sim::match_config::MatchConfig;
use sim::sinking::must_sink::Bake;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// How many steps a bake takes between looks at whether it is still wanted.
const SLICE: i64 = 8;

/// How long the host waits on its bakes between looks at whether it is to stop.
const LOOK: Duration = Duration::from_millis(20);

/// One host bakes at a time: a match whose sinking is being baked ahead waits for that host
/// to end, then finds it chosen, where two hosts of one rule would bake its hits twice.
static HOST: Mutex<()> = Mutex::new(());

/// A match's sinking chosen as `MatchConfig::sinking` chooses it in turn, to the bit, up to
/// `width` of the rule's bakes at once on threads of their own; one past the chosen is let
/// go part way. False where a thread could not be had: the next to ask bakes the rest in turn.
pub fn sinking_beside(config: &MatchConfig, width: usize) -> bool {
    sinking_beside_until(config, width, &AtomicBool::new(false))
}

/// [`sinking_beside`] given up once `stop` is set, its bakes let go part way: false then. A
/// rule left so is finished in turn by whoever asks its sinking, from its hits' first steps.
pub fn sinking_beside_until(config: &MatchConfig, width: usize, stop: &AtomicBool) -> bool {
    let Some(choosing) = config.choosing() else {
        return true;
    };
    let _host = HOST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    std::thread::scope(|scope| {
        let (ended, back) = mpsc::channel::<(usize, Bake)>();
        // Each running bake's key and whether it is still wanted.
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
                let spawned = std::thread::Builder::new()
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
            let first = match back.recv_timeout(LOOK) {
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
