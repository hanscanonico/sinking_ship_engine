//! What every reader of one match's ship builds of her the same way, built once and handed to
//! every later asker (#563): each piece's layout cut from hers (Pieces), the solids its Faces
//! frame (Faces), and per piece and frame the Surfaces built over its layout — a prototype no
//! one honours, which each asker's own Surfaces shares (Surfaces' like). The match's sim, its
//! HUD and its bots each stand on a Surfaces of their own; without the stock each builds the
//! same piece's, or the same frame's, in the one frame she breaks or turns onto her side —
//! seconds of tens of thousands of plates, three times over. Whoever asks first builds it, so a
//! stocked shape is the very one a reader would have built itself (D4). What warms it while
//! the match is played warms a stock set aside (Aside), which the match's takes in between
//! its steps (TakeIn). A key there is an array — a name, a piece, a frame, how far each door
//! is shut — and here the text Key() makes of the same parts.
//!
//! The C# stock is asked from one thread at a time. Here bots think on worker threads and
//! reach the stock through their `Arc<MatchConfig>`, so it is behind a `Mutex`, and what it
//! keeps is immutable and shared whole: `Arc<dyn Any + Send + Sync>`, C#'s `object`
//! (docs/sim-architecture.md, "Caches"). A shape is made with the lock released — making one
//! may ask the stock for another — and the first one kept under a key is the one every asker
//! gets, as C#'s `Take` keeps the first.
//!
//! Ported from the C# `ShapeStock.cs`.

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard};

use indexmap::{IndexMap, IndexSet};

use crate::index_rules::IndexRules;
use crate::ship_layout::ShipLayout;
use crate::surfaces::Surfaces;

/// A shape kept in a stock, of whatever type its key's maker made (C#'s `object`).
pub type Stocked = Arc<dyn Any + Send + Sync>;

/// What every reader of one match's ship builds of her the same way, built once and handed to every later asker (#563).
#[derive(Debug, Default)]
pub struct ShapeStock {
    inner: Mutex<Stock>,
}

#[derive(Default)]
struct Stock {
    made: IndexMap<String, Stocked>,
    /// Set aside (Aside), the keys it held then: a shape a reader may have claimed since, never kept again (TakeIn). None for a match's own stock.
    held: Option<IndexSet<String>>,
    /// Taken in (TakeIn), the stock that took it in, which every later ask of this one is asked of.
    into: Option<Arc<ShapeStock>>,
}

impl std::fmt::Debug for Stock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stock")
            .field("made", &self.made.keys().collect::<Vec<_>>())
            .field("held", &self.held)
            .field("into", &self.into.is_some())
            .finish()
    }
}

impl ShapeStock {
    pub fn new() -> Self {
        ShapeStock::default()
    }

    fn stock(&self) -> MutexGuard<'_, Stock> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The stock every ask of this one goes to: this, or the one it was taken in by.
    fn taken_in_by(&self) -> Option<Arc<ShapeStock>> {
        self.stock().into.clone()
    }

    /// The key of a name's shape of a piece.
    pub fn key(name: &str, piece: i32) -> String {
        format!("{name}/{piece}")
    }

    /// The key of a name's shape of a piece's frame with each door so far shut.
    pub fn key_up(name: &str, piece: i32, up: i32, shut: &[f64]) -> String {
        let mut key = format!("{name}/{piece}/{up}");
        for share in shut {
            key.push_str(&format!("/{:016x}", share.to_bits()));
        }

        key
    }

    /// The shape kept under a key, made by make and kept the first time it is asked for.
    /// Panics where the key holds a shape of another type (C#'s failed cast).
    pub fn take<T: Any + Send + Sync>(&self, key: &str, make: impl FnOnce() -> T) -> Arc<T> {
        if let Some(into) = self.taken_in_by() {
            return into.take(key, make);
        }

        if let Some(kept) = self.stock().made.get(key).cloned() {
            return downcast(kept, key);
        }

        let made: Stocked = Arc::new(make());
        let kept = self
            .stock()
            .made
            .entry(key.to_string())
            .or_insert(made)
            .clone();
        downcast(kept, key)
    }

    /// Builds a Surfaces as another, built over a layout and never honoured since, builds itself: sharing what nothing changes once it is built — its numbering, areas, grids and floors — and with its own of what a pose or a crate does (Surfaces.Honour) as the other's stood when it was built.
    pub fn share(into: &mut Surfaces, like: &Surfaces, layout: &Arc<ShipLayout>) {
        *into = Surfaces::shared_like(like, Arc::clone(layout));
    }

    /// The Surfaces of a ship's decks kept in a stock for the whole ship, piece 0, to share (Surfaces' like), built on a grid's rules.
    pub fn deck_of(
        stock: &ShapeStock,
        ship: &Arc<ShipLayout>,
        grid: &Arc<IndexRules>,
    ) -> Arc<Surfaces> {
        stock.take(&Self::key("deck", 0), || {
            Surfaces::new(Arc::clone(ship), Some(Arc::clone(grid)), None)
        })
    }

    /// Keeps shapes under a key for one reader to claim, unless something is kept there: what a ShapeWarmer builds a reader of its own (BotFloors) ahead.
    pub fn offer(&self, key: &str, shapes: Stocked) {
        if let Some(into) = self.taken_in_by() {
            return into.offer(key, shapes);
        }

        self.stock().made.entry(key.to_string()).or_insert(shapes);
    }

    /// What was offered under a key, no longer kept; `None` when nothing was.
    pub fn claim(&self, key: &str) -> Option<Stocked> {
        if let Some(into) = self.taken_in_by() {
            return into.claim(key);
        }

        self.stock().made.shift_remove(key)
    }

    /// Whether a shape is kept under a key.
    pub fn has(&self, key: &str) -> bool {
        if let Some(into) = self.taken_in_by() {
            return into.has(key);
        }

        self.stock().made.contains_key(key)
    }

    /// The shape kept under a key as it is kept, still kept; `None` when none is: C#'s
    /// `Take<object>`, which hands back a shape of any type (what a test reads).
    pub fn kept(&self, key: &str) -> Option<Stocked> {
        if let Some(into) = self.taken_in_by() {
            return into.kept(key);
        }

        self.stock().made.get(key).cloned()
    }

    /// A stock of its own holding every shape this one holds, for a warmer to build into on another thread while this one is asked on its own (ShapeWarmer.Rest): this one takes in what it builds there afterwards (TakeIn).
    pub fn aside(&self) -> Arc<ShapeStock> {
        if let Some(into) = self.taken_in_by() {
            return into.aside();
        }

        let stock = self.stock();
        Arc::new(ShapeStock {
            inner: Mutex::new(Stock {
                made: stock.made.clone(),
                held: Some(stock.made.keys().cloned().collect()),
                into: None,
            }),
        })
    }

    /// Keeps each shape a stock set aside (Aside) built that this one lacks: the very one a reader would have built (D4) — a shape a reader built here first stays, and a shape it held when set aside is never kept again, as a reader may have claimed it since. From then on that stock asks this one whatever it is asked. Returns how many it kept.
    pub fn take_in(self: &Arc<Self>, aside: &Arc<ShapeStock>) -> i32 {
        if let Some(into) = self.taken_in_by() {
            return into.take_in(aside);
        }

        let mut set_aside = aside.stock();
        if set_aside.into.is_some() {
            return 0;
        }

        let mut kept = 0;
        let mut stock = self.stock();
        let made = std::mem::take(&mut set_aside.made);
        for (key, shape) in made {
            let held = set_aside
                .held
                .as_ref()
                .is_some_and(|held| held.contains(&key));
            if !held && !stock.made.contains_key(&key) {
                stock.made.insert(key, shape);
                kept += 1;
            }
        }

        set_aside.into = Some(Arc::clone(self));
        kept
    }

    /// Every key a shape is kept under, in ordinal order: what a test holds two stocks to.
    pub fn keys(&self) -> Vec<String> {
        if let Some(into) = self.taken_in_by() {
            return into.keys();
        }

        let mut keys: Vec<String> = self.stock().made.keys().cloned().collect();
        keys.sort();
        keys
    }
}

/// A kept shape as the type its key's maker made.
fn downcast<T: Any + Send + Sync>(kept: Stocked, key: &str) -> Arc<T> {
    kept.downcast::<T>()
        .unwrap_or_else(|_| panic!("ShapeStock: {key} holds a shape of another type"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_made_once_and_shared() {
        let stock = ShapeStock::new();
        let first = stock.take("deck/0", || vec![1, 2, 3]);
        let again = stock.take("deck/0", || -> Vec<i32> { panic!("made twice") });
        assert!(Arc::ptr_eq(&first, &again));
        assert!(stock.has("deck/0"));
        assert_eq!(stock.keys(), ["deck/0"]);
    }

    #[test]
    fn a_stock_set_aside_is_taken_in_but_for_what_it_held() {
        let stock = Arc::new(ShapeStock::new());
        stock.take("a/0", || 1_i32);
        let aside = stock.aside();
        aside.take("b/0", || 2_i32);
        stock.claim("a/0");
        assert_eq!(
            stock.take_in(&aside),
            1,
            "b, not a: a reader claimed it since"
        );
        assert_eq!(stock.keys(), ["b/0"]);
        assert_eq!(
            *aside.take("b/0", || 3_i32),
            2,
            "asked of the stock that took it in"
        );
        assert_eq!(
            ShapeStock::key_up("faces", 1, 2, &[1.0]),
            "faces/1/2/3ff0000000000000"
        );
    }
}
