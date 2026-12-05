//! A mutable object several parts of one owner refer to, as C# references do
//! (docs/sim-architecture.md, "Shared mutable objects"). Not a C# file of its own: the
//! handle the port holds C#'s aliased references with.
//!
//! The C# sim hands one `Surfaces`, one `WalkGraph`, one `SinkAir` to several objects that
//! each keep it and change it (a match's `Movement` and `Hazards` both honour the deck's
//! `Surfaces`; a bot's `BotFooting`, `BotStair` and `BotTargeting` all walk its
//! `WalkGraph`). `Shared<T>` is that reference: cloning it is another reference to the same
//! object, `ptr_eq` is C#'s `ReferenceEquals`. Borrowing works like `RefCell` — any number
//! of `borrow()`s or one `borrow_mut()` at a time, a conflict a panic, never a wait — but it
//! is `Send + Sync`, so a bot's whole world can move to a worker thread to think. The sim
//! never shares one across threads at the same time: whatever owns the graph of objects a
//! `Shared` belongs to is on one thread at a time, so no borrow ever waits on another
//! thread (the C# sim takes no locks; neither does this, in effect).

use std::fmt;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};

/// A reference to a mutable object that several others keep (C#'s object reference).
pub struct Shared<T>(Arc<RwLock<T>>);

impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        Shared(Arc::new(RwLock::new(value)))
    }

    /// Reads it; panics where it is being changed (a borrow conflict, as `RefCell`'s).
    pub fn borrow(&self) -> RwLockReadGuard<'_, T> {
        match self.0.try_read() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => panic!("Shared: read while borrowed mutably"),
        }
    }

    /// Changes it; panics where it is being read or changed elsewhere.
    pub fn borrow_mut(&self) -> RwLockWriteGuard<'_, T> {
        match self.0.try_write() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => panic!("Shared: changed while borrowed"),
        }
    }

    /// Whether two references are to the same object (C#'s `ReferenceEquals`).
    pub fn ptr_eq(a: &Shared<T>, b: &Shared<T>) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }
}

impl<T> Clone for Shared<T> {
    /// Another reference to the same object, never a copy of it.
    fn clone(&self) -> Self {
        Shared(Arc::clone(&self.0))
    }
}

impl<T: fmt::Debug> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.try_read() {
            Ok(value) => f.debug_tuple("Shared").field(&*value).finish(),
            Err(_) => f.write_str("Shared(<borrowed>)"),
        }
    }
}

/// A test's override of a C# virtual method, kept as a narrow function the overridden
/// method calls (docs/sim-architecture.md, "Virtual methods"): shared, so the object holding
/// it stays `Clone`, and `Send + Sync` where `F` is.
pub struct Hook<F: ?Sized>(pub Arc<F>);

impl<F: ?Sized> Hook<F> {
    pub fn new(function: Arc<F>) -> Self {
        Hook(function)
    }
}

impl<F: ?Sized> Clone for Hook<F> {
    fn clone(&self) -> Self {
        Hook(Arc::clone(&self.0))
    }
}

impl<F: ?Sized> fmt::Debug for Hook<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Hook")
    }
}

#[cfg(test)]
mod tests {
    use super::Shared;

    #[test]
    fn a_clone_is_the_same_object() {
        let a = Shared::new(vec![1, 2]);
        let b = a.clone();
        b.borrow_mut().push(3);
        assert_eq!(*a.borrow(), vec![1, 2, 3]);
        assert!(Shared::ptr_eq(&a, &b));
        assert!(!Shared::ptr_eq(&a, &Shared::new(vec![1, 2, 3])));
    }

    #[test]
    #[should_panic(expected = "changed while borrowed")]
    fn a_conflicting_borrow_panics() {
        let a = Shared::new(1);
        let _read = a.borrow();
        let _write = a.borrow_mut();
    }

    #[test]
    fn it_is_send_and_sync() {
        fn both<T: Send + Sync>() {}
        both::<Shared<Vec<f64>>>();
    }
}
