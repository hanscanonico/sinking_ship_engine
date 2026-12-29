//! A browser's: std's there is behind one lock that spins, so threads keep pieces of their own.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::null_mut;
use std::sync::{Mutex, PoisonError};

/// Set as the `#[global_allocator]` of what a page runs.
pub struct Heap;

/// In bytes: anything larger is std's.
const LARGEST: usize = 32 << 10;
/// Whatever is asked: a baked file is read in place only so, and std's gives 8 there.
const ALIGN: usize = 16;
/// Four sizes to each doubling, so at most a fifth of a piece is wasted.
const SIZES: usize = 40;
/// In bytes.
const HANDFUL: usize = 32 << 10;
const MOST_IN_ONE: usize = 256;

/// Within a piece while no one has it.
struct Free {
    next: *mut Free,
    /// Of a handful's first piece: the next handful.
    others: *mut Free,
}

#[derive(Clone, Copy)]
struct Stock {
    first: *mut Free,
    count: usize,
}

impl Free {
    /// `piece` is no one's, and one of ours: as large as a `Free` and aligned for it.
    #[expect(clippy::cast_ptr_alignment, reason = "pieces are aligned to ALIGN")]
    fn within(piece: *mut u8, next: *mut Free) -> *mut Free {
        let free = piece.cast::<Free>();
        let others = null_mut();
        // SAFETY: as said above.
        unsafe { free.write(Free { next, others }) };
        free
    }

    /// `free` was written by [`Free::within`], and no one was given the piece since.
    fn of<'a>(free: *mut Free) -> &'a mut Free {
        // SAFETY: as said above; its thread, or the lock it is behind, lets no other reach it.
        unsafe { &mut *free }
    }
}

struct Handfuls(*mut Free);

// SAFETY: the pieces are no one's, reached only through the lock around them.
unsafe impl Send for Handfuls {}

static HANDFULS: [Mutex<Handfuls>; SIZES] = [const { Mutex::new(Handfuls(null_mut())) }; SIZES];

thread_local! {
    static STOCKS: UnsafeCell<[Stock; SIZES]> = const {
        UnsafeCell::new([Stock { first: null_mut(), count: 0 }; SIZES])
    };
}

/// Which size a piece is cut to; none for what is std's.
fn size_of(layout: Layout) -> Option<usize> {
    let size = layout.size();
    if size > LARGEST || layout.align() > ALIGN {
        return None;
    }
    if size <= 4 * ALIGN {
        return Some(size.saturating_sub(1) / ALIGN);
    }
    let doubling = (size - 1).ilog2() as usize;
    let quarter = ((size - 1) >> (doubling - 2)) & 3;
    Some(4 + (doubling - 6) * 4 + quarter)
}

fn bytes_of(size: usize) -> usize {
    if size < 4 {
        return (size + 1) * ALIGN;
    }
    let (doubling, quarter) = ((size - 4) / 4 + 6, (size - 4) % 4);
    (1 << doubling) + ((quarter + 1) << (doubling - 2))
}

/// What is asked of std for a large one.
fn wide(layout: Layout) -> Layout {
    layout.align_to(ALIGN).unwrap_or(layout)
}

fn in_a_handful(size: usize) -> usize {
    (HANDFUL / bytes_of(size)).clamp(1, MOST_IN_ONE)
}

/// This thread's own; none before it has any memory, as a worker's first allocations are.
fn stock(size: usize) -> Option<*mut Stock> {
    let stocks = STOCKS.try_with(UnsafeCell::get).ok()?;
    // Counted from 0 until then, where the first thread's stack lies.
    let without = cfg!(target_family = "wasm") && (stocks as usize) < 64 << 10;
    // SAFETY: `size` is under `SIZES`, and the pointer is to this thread's whole array.
    (!without).then(|| unsafe { stocks.cast::<Stock>().add(size) })
}

fn handfuls(size: usize) -> std::sync::MutexGuard<'static, Handfuls> {
    HANDFULS[size]
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// A handful another thread had too many of, or one newly cut; null when memory is out.
fn handful(size: usize) -> *mut Free {
    let mut spare = handfuls(size);
    let first = spare.0;
    if !first.is_null() {
        spare.0 = Free::of(first).others;
        return first;
    }
    drop(spare);
    let (bytes, count) = (bytes_of(size), in_a_handful(size));
    let Ok(layout) = Layout::from_size_align(bytes * count, ALIGN) else {
        return null_mut();
    };
    // SAFETY: the layout is not empty.
    let cut = unsafe { System.alloc(layout) };
    if cut.is_null() {
        return null_mut();
    }
    let mut next = null_mut();
    for at in (0..count).rev() {
        // SAFETY: within what was just allocated.
        let piece = unsafe { cut.add(at * bytes) };
        next = Free::within(piece, next);
    }
    next
}

/// Of two handfuls, the one last freed stays, still warm; the other is anyone's.
fn give(size: usize, stock: &mut Stock) {
    let count = in_a_handful(size);
    let mut last = Free::of(stock.first);
    for _ in 1..count {
        last = Free::of(last.next);
    }
    let other = std::mem::replace(&mut last.next, null_mut());
    stock.count = count;
    let mut spare = handfuls(size);
    Free::of(other).others = spare.0;
    spare.0 = other;
}

// SAFETY: a piece is given to one asker at a time, is as large and as aligned as was asked, and
// goes back to the size its layout names, which is the one it was cut to.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(size) = size_of(layout) else {
            // SAFETY: as the caller vouches.
            return unsafe { System.alloc(wide(layout)) };
        };
        let Some(stock) = stock(size) else {
            // Cut to its size all the same: it may be freed into a stock.
            return Layout::from_size_align(bytes_of(size), ALIGN).map_or(null_mut(), |cut| {
                // SAFETY: the layout is not empty.
                unsafe { System.alloc(cut) }
            });
        };
        // SAFETY: this thread's own, and nothing below allocates by this heap.
        let stock = unsafe { &mut *stock };
        if stock.first.is_null() {
            stock.first = handful(size);
            if stock.first.is_null() {
                return null_mut();
            }
            stock.count = in_a_handful(size);
        }
        let piece = stock.first;
        stock.first = Free::of(piece).next;
        stock.count -= 1;
        piece.cast()
    }

    unsafe fn dealloc(&self, piece: *mut u8, layout: Layout) {
        let Some(size) = size_of(layout) else {
            // SAFETY: as the caller vouches: std's, since its size is none of ours.
            return unsafe { System.dealloc(piece, wide(layout)) };
        };
        // Lost by a thread that is ending, as none of a page's does.
        let Some(stock) = stock(size) else {
            return;
        };
        // SAFETY: this thread's own, and nothing below allocates by this heap.
        let stock = unsafe { &mut *stock };
        stock.first = Free::within(piece, stock.first);
        stock.count += 1;
        if stock.count == 2 * in_a_handful(size) {
            give(size, stock);
        }
    }

    unsafe fn realloc(&self, piece: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        // SAFETY: as the caller vouches, of `realloc`.
        let wanted = unsafe { Layout::from_size_align_unchecked(bytes, layout.align()) };
        if size_of(layout).is_some_and(|had| size_of(wanted) == Some(had)) {
            return piece;
        }
        // std's own would copy it with its lock held.
        // SAFETY: the caller vouches that `bytes` is not 0.
        let moved = unsafe { self.alloc(wanted) };
        if !moved.is_null() {
            // SAFETY: two pieces apart, each as long as what is copied.
            unsafe { piece.copy_to_nonoverlapping(moved, layout.size().min(bytes)) };
            // SAFETY: the caller has no more use of it.
            unsafe { self.dealloc(piece, layout) };
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn asked(bytes: usize) -> Layout {
        Layout::from_size_align(bytes, 8).expect("a layout")
    }

    #[test]
    fn a_piece_is_as_large_as_asked_and_wastes_little() {
        for bytes in 0..=LARGEST {
            let size = size_of(asked(bytes)).expect("small");
            let cut = bytes_of(size);
            assert!(
                size < SIZES && cut >= bytes && cut.is_multiple_of(ALIGN),
                "{bytes}"
            );
            assert!(
                size == 0 || bytes_of(size - 1) < bytes,
                "{bytes}: the least that holds it"
            );
            assert!(bytes <= 64 || cut * 4 <= bytes * 5, "{bytes} in {cut}");
        }
        assert_eq!(size_of(asked(LARGEST)), Some(SIZES - 1));
        assert_eq!(size_of(asked(LARGEST + 1)), None);
        let wide = Layout::from_size_align(64, 32).expect("a layout");
        assert_eq!(size_of(wide), None);
    }

    /// Every byte `with`, so two pieces that overlap are seen.
    fn filled(bytes: usize, with: u8) -> (usize, Layout, u8) {
        let layout = asked(bytes);
        // SAFETY: the layout is not empty.
        let piece = unsafe { Heap.alloc(layout) };
        assert!(!piece.is_null() && (piece as usize).is_multiple_of(ALIGN));
        // SAFETY: as long as it was asked.
        unsafe { piece.write_bytes(with, bytes) };
        (piece as usize, layout, with)
    }

    fn holds(piece: *const u8, bytes: usize, with: u8) -> bool {
        // SAFETY: called with a piece `filled` wrote, and no more than it wrote.
        let held = unsafe { std::slice::from_raw_parts(piece, bytes) };
        held.iter().all(|&byte| byte == with)
    }

    fn checked_and_freed((piece, layout, with): (usize, Layout, u8)) {
        let piece = piece as *mut u8;
        assert!(holds(piece, layout.size(), with));
        // SAFETY: allocated so, and freed once.
        unsafe { Heap.dealloc(piece, layout) };
    }

    #[test]
    fn pieces_freed_by_another_thread_keep_apart() {
        std::thread::scope(|scope| {
            for thread in 0..6_usize {
                let (to, from) = mpsc::channel();
                scope.spawn(move || {
                    for turn in 0..6000 {
                        let bytes = 1 + (turn * 131 + thread * 977) % 3000;
                        to.send(filled(bytes, (turn + thread) as u8)).expect("sent");
                    }
                });
                scope.spawn(move || from.into_iter().for_each(checked_and_freed));
            }
        });
    }

    #[test]
    fn what_one_thread_frees_another_is_given() {
        let bytes = 20_000;
        let size = size_of(asked(bytes)).expect("small");
        let made: Vec<_> = (0..8).map(|turn| filled(bytes, turn)).collect();
        let places: Vec<usize> = made.iter().map(|made| made.0).collect();
        std::thread::spawn(move || made.into_iter().for_each(checked_and_freed))
            .join()
            .expect("freed");
        assert_eq!(in_a_handful(size), 1);
        let again = filled(bytes, 9);
        assert!(places.contains(&again.0), "one of them, not a new one");
        checked_and_freed(again);
    }

    #[test]
    fn a_piece_grown_or_shrunk_keeps_what_it_held() {
        let (piece, mut layout, with) = filled(10, 7);
        let mut piece = piece as *mut u8;
        for bytes in [16, 17, 900, 33_000, 90_000, 40_000, 300, 10] {
            // SAFETY: `layout` is the piece's own each time.
            piece = unsafe { Heap.realloc(piece, layout, bytes) };
            assert!(holds(piece, bytes.min(10), with), "{bytes}");
            layout = asked(bytes);
        }
        // SAFETY: as above, and freed once.
        unsafe { Heap.dealloc(piece, layout) };
    }
}
