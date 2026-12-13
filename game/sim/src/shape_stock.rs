//! Her shapes, built once by the first asker and shared; made unlocked, the first kept wins.

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard};

use indexmap::{IndexMap, IndexSet};

use crate::index_rules::IndexRules;
use crate::ship_layout::ShipLayout;
use crate::surfaces::Surfaces;

pub type Stocked = Arc<dyn Any + Send + Sync>;

/// Behind a `Mutex`: bots think on worker threads.
#[derive(Debug, Default)]
pub struct ShapeStock {
    inner: Mutex<Stock>,
}

#[derive(Default)]
struct Stock {
    made: IndexMap<String, Stocked>,
    /// Keys held when set aside: a reader may have claimed them since, so never kept again.
    held: Option<IndexSet<String>>,
    /// Once taken in, every ask goes to the stock that took it.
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

    fn taken_in_by(&self) -> Option<Arc<ShapeStock>> {
        self.stock().into.clone()
    }

    pub fn key(name: &str, piece: i32) -> String {
        format!("{name}/{piece}")
    }

    /// A piece's frame, with each door's share shut so far.
    pub fn key_up(name: &str, piece: i32, up: i32, shut: &[f64]) -> String {
        let mut key = format!("{name}/{piece}/{up}");
        for share in shut {
            key.push_str(&format!("/{:016x}", share.to_bits()));
        }

        key
    }

    /// Panics where the key holds a shape of another type.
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

    /// Shares what never changes once built; `like` must not have been honoured since.
    pub fn share(into: &mut Surfaces, like: &Surfaces, layout: &Arc<ShipLayout>) {
        *into = Surfaces::shared_like(like, Arc::clone(layout));
    }

    /// Piece 0's, for others to share.
    pub fn deck_of(
        stock: &ShapeStock,
        ship: &Arc<ShipLayout>,
        grid: &Arc<IndexRules>,
    ) -> Arc<Surfaces> {
        stock.take(&Self::key("deck", 0), || {
            Surfaces::new(Arc::clone(ship), Some(Arc::clone(grid)), None)
        })
    }

    /// For one reader to claim, as a ShapeWarmer builds BotFloors ahead.
    pub fn offer(&self, key: &str, shapes: Stocked) {
        if let Some(into) = self.taken_in_by() {
            return into.offer(key, shapes);
        }

        self.stock().made.entry(key.to_string()).or_insert(shapes);
    }

    pub fn claim(&self, key: &str) -> Option<Stocked> {
        if let Some(into) = self.taken_in_by() {
            return into.claim(key);
        }

        self.stock().made.shift_remove(key)
    }

    pub fn has(&self, key: &str) -> bool {
        if let Some(into) = self.taken_in_by() {
            return into.has(key);
        }

        self.stock().made.contains_key(key)
    }

    pub fn kept(&self, key: &str) -> Option<Stocked> {
        if let Some(into) = self.taken_in_by() {
            return into.kept(key);
        }

        self.stock().made.get(key).cloned()
    }

    /// A copy for a warmer to build into on another thread, taken in afterwards (`take_in`).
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

    /// How many new shapes it kept; never one held when set aside (a reader may have claimed it).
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

    /// An unclaimed kit's faces hold their stock: without this the two would keep each other.
    pub fn let_go(&self) {
        let held = std::mem::take(&mut self.stock().made);
        drop(held);
    }

    /// Sorted.
    pub fn keys(&self) -> Vec<String> {
        if let Some(into) = self.taken_in_by() {
            return into.keys();
        }

        let mut keys: Vec<String> = self.stock().made.keys().cloned().collect();
        keys.sort();
        keys
    }
}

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
