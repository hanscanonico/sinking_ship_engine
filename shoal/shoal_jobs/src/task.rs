//! Detached work that runs across frames: a [`Task`] is begun on a thread of its own and
//! read when done, the frame loop never waiting on it unless it asks to. For what takes
//! longer than a frame — a ship's meshes worked out while the menu shows, a match's sinking
//! baked — where the pool's fork-join is for work done within a frame.

use std::sync::{Arc, Condvar, Mutex};
use std::thread;

enum State<T> {
    Running,
    Done(T),
    Failed(String),
    Taken,
}

struct Shared<T> {
    state: Mutex<State<T>>,
    done: Condvar,
}

/// Work begun on a thread of its own, its result read once it is done.
pub struct Task<T> {
    shared: Arc<Shared<T>>,
}

impl<T: Send + 'static> Task<T> {
    /// Begins `work` on a thread named `name`. A panic in it is caught and kept as the task's
    /// failure, read by [`Task::take`] or [`Task::wait`].
    pub fn spawn<F>(name: &str, work: F) -> Self
    where
        F: FnOnce() -> T + Send + 'static,
    {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::Running),
            done: Condvar::new(),
        });
        let theirs = shared.clone();
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
                let mut state = theirs.state.lock().unwrap_or_else(|e| e.into_inner());
                *state = match outcome {
                    Ok(value) => State::Done(value),
                    Err(panic) => State::Failed(panic_text(&panic)),
                };
                theirs.done.notify_all();
            })
            .expect("a thread for a task");
        Self { shared }
    }

    /// A task already done, holding `value`.
    pub fn ready(value: T) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State::Done(value)),
                done: Condvar::new(),
            }),
        }
    }

    /// Whether it has finished, well or not (or been taken).
    pub fn is_done(&self) -> bool {
        !matches!(*self.lock(), State::Running)
    }

    /// Its result if it is done, taken out of it; `None` while it runs or once taken. A
    /// failure comes back as `Some(Err(what the panic said))`.
    pub fn take(&self) -> Option<Result<T, String>> {
        let mut state = self.lock();
        match std::mem::replace(&mut *state, State::Taken) {
            State::Running => {
                *state = State::Running;
                None
            }
            State::Done(value) => Some(Ok(value)),
            State::Failed(why) => Some(Err(why)),
            State::Taken => None,
        }
    }

    /// Waits for it to finish and takes its result. Panics if it was taken already.
    pub fn wait(self) -> Result<T, String> {
        let mut state = self.lock();
        while matches!(*state, State::Running) {
            state = self
                .shared
                .done
                .wait(state)
                .unwrap_or_else(|e| e.into_inner());
        }
        match std::mem::replace(&mut *state, State::Taken) {
            State::Done(value) => Ok(value),
            State::Failed(why) => Err(why),
            _ => panic!("task taken already"),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State<T>> {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn panic_text(panic: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = panic.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_task_runs_apart_and_is_read_when_done() {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let task = Task::spawn("test", move || {
            rx.recv().unwrap();
            41 + 1
        });
        assert!(!task.is_done());
        assert!(task.take().is_none());
        tx.send(()).unwrap();
        assert_eq!(task.wait(), Ok(42));
    }

    #[test]
    fn a_panic_is_its_failure() {
        let task: Task<u32> = Task::spawn("test", || panic!("no hull"));
        while !task.is_done() {
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(task.take(), Some(Err("no hull".to_owned())));
        assert_eq!(task.take(), None);
    }

    #[test]
    fn a_ready_task_is_done() {
        assert_eq!(Task::ready(7).wait(), Ok(7));
    }
}
