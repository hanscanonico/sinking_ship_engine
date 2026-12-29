//! What the first frames ask for, made while the window and its renderer are.

use shoal_jobs::Task;
use std::sync::{Mutex, PoisonError};

/// Made by a thread begun before it is asked for, or by whoever asks where none was.
pub struct Ahead<T> {
    name: &'static str,
    make: fn() -> T,
    begun: Mutex<Option<Task<T>>>,
}

impl<T: Send + 'static> Ahead<T> {
    pub const fn new(name: &'static str, make: fn() -> T) -> Ahead<T> {
        Ahead {
            name,
            make,
            begun: Mutex::new(None),
        }
    }

    pub fn begin(&self) {
        let begun = Task::spawn(self.name, self.make);
        *self.begun.lock().unwrap_or_else(PoisonError::into_inner) = Some(begun);
    }

    /// Made anew for each who asks after the first.
    pub fn take(&self) -> T {
        let mut begun = self.begun.lock().unwrap_or_else(PoisonError::into_inner);
        let made = begun.take().map(Task::wait);
        drop(begun);
        match made {
            Some(Ok(made)) => made,
            Some(Err(why)) => {
                log::warn!("{} made again: {why}", self.name);
                (self.make)()
            }
            None => (self.make)(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn what_was_begun_is_taken_once_and_made_again_for_the_next() {
        static MADE: AtomicU32 = AtomicU32::new(0);
        static NUMBER: Ahead<u32> = Ahead::new("a number", || MADE.fetch_add(1, Ordering::SeqCst));
        assert_eq!(NUMBER.take(), 0, "with none begun");
        NUMBER.begin();
        assert_eq!(NUMBER.take(), 1);
        assert_eq!(MADE.load(Ordering::SeqCst), 2, "taken, not made again");
        assert_eq!(NUMBER.take(), 2);
    }
}
