//! What every reader of one match's ship builds of her the same way, built once and handed to
//! every later asker (#563): each piece's layout cut from hers (Pieces), the solids its Faces
//! frame (Faces), and per piece and frame the Surfaces built over its layout — a prototype no
//! one honours, which each asker's own Surfaces shares (Surfaces' like). The match's sim, its
//! HUD and its bots each stand on a Surfaces of their own; without the stock each builds the
//! same piece's, or the same frame's, in the one frame she breaks or turns onto her side —
//! seconds of tens of thousands of plates, three times over. Whoever asks first builds it, so a
//! stocked shape is the very one a reader would have built itself (D4). The Godot game's stock
//! is safe across threads, behind a Mutex: a ShapeWarmer fills it ahead of the match on a
//! worker thread. The sim takes no locks and starts no threads, so this one is asked from one
//! thread at a time; what warms it ahead comes with what first reads it from another. What
//! warms it while the match is played warms a stock set aside (Aside), which the match's takes
//! in between its steps (TakeIn). A key there is an array — a name, a piece, a frame, how far
//! each door is shut — and here the text Key() makes of the same parts.
//!
//! Ported from the C# `ShapeStock.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::byte_cursor::Variant;
use crate::index_rules::IndexRules;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use indexmap::IndexSet;
use std::sync::Arc;

/// What every reader of one match's ship builds of her the same way, built once and handed to every later asker (#563): each piece's layout cut from hers (Pieces), the solids its Faces frame (Faces), and per piece and frame the Surfaces built over its layout — a prototype no one honours, which each asker's own Surfaces shares (Surfaces' like). The match's sim, its HUD and its bots each stand on a Surfaces of their own; without the stock each builds the same piece's, or the same frame's, in the one frame she breaks or turns onto her side — seconds of tens of thousands of plates, three times over. Whoever asks first builds it, so a stocked shape is the very one a reader would have built itself (D4). The Godot game's stock is safe across threads, behind a Mutex: a ShapeWarmer fills it ahead of the match on a worker thread. The sim takes no locks and starts no threads, so this one is asked from one thread at a time; what warms it ahead comes with what first reads it from another. What warms it while the match is played warms a stock set aside (Aside), which the match's takes in between its steps (TakeIn). A key there is an array — a name, a piece, a frame, how far each door is shut — and here the text Key() makes of the same parts.
#[derive(Clone, Debug)]
pub struct ShapeStock {
    made: Arc<Snapshot>,
    /// Set aside (Aside), the keys it held then: a shape a reader may have claimed since, never kept again (TakeIn). Null for a match's own stock.
    held: Option<IndexSet<String>>,
    /// Taken in (TakeIn), the stock that took it in, which every later ask of this one is asked of: what was built over it — the faces the bots take as theirs (BotFloors) — asks for the frames it stands on there, as if built over that one.
    into: Option<Arc<ShapeStock>>,
}

impl ShapeStock {
    pub fn new() -> Self {
        todo!()
    }

    /// The key of a name's shape of a piece.
    pub fn key(name: &str, piece: i32) -> String {
        todo!()
    }

    /// The key of a name's shape of a piece's frame with each door so far shut.
    pub fn key_up(name: &str, piece: i32, up: i32, shut: &[f64]) -> String {
        todo!()
    }

    /// The shape kept under a key, made by make and kept the first time it is asked for.
    pub fn take<T: 'static>(&mut self, key: &str, make: &dyn Fn() -> T) -> T {
        todo!()
    }

    /// Builds a Surfaces as another, built over a layout and never honoured since, builds itself: sharing what nothing changes once it is built — its numbering, areas, grids and floors — and with its own of what a pose or a crate does (Surfaces.Honour) as the other's stood when it was built.
    pub fn share(into: &mut Surfaces, like: &Surfaces, layout: &Arc<ShipLayout>) {
        todo!()
    }

    /// The Surfaces of a ship's decks kept in a stock for the whole ship, piece 0, to share (Surfaces' like), built on a grid's rules.
    pub fn deck_of(
        stock: &Arc<ShapeStock>,
        ship: &Arc<ShipLayout>,
        grid: &Arc<IndexRules>,
    ) -> Shared<Surfaces> {
        todo!()
    }

    /// Keeps shapes under a key for one reader to claim, unless something is kept there: what a ShapeWarmer builds a reader of its own (BotFloors) ahead.
    pub fn offer(&mut self, key: &str, shapes: Variant) {
        todo!()
    }

    /// What was offered under a key, no longer kept; null when nothing was.
    pub fn claim(&mut self, key: &str) -> Option<Variant> {
        todo!()
    }

    /// Whether a shape is kept under a key.
    pub fn has(&self, key: &str) -> bool {
        todo!()
    }

    /// A stock of its own holding every shape this one holds, for a warmer to build into on another thread while this one is asked on its own (ShapeWarmer.Rest): this one takes in what it builds there afterwards (TakeIn). Set aside on the thread asking this one.
    pub fn aside(&self) -> Arc<ShapeStock> {
        todo!()
    }

    /// Keeps each shape a stock set aside (Aside) built that this one lacks: the very one a reader would have built (D4) — a shape a reader built here first stays, and a shape it held when set aside is never kept again, as a reader may have claimed it since. From then on that stock asks this one whatever it is asked. Asked on the thread asking this one, with nothing building in the other. Returns how many it kept.
    pub fn take_in(&mut self, aside: &Arc<ShapeStock>) -> i32 {
        todo!()
    }

    /// Every key a shape is kept under, in ordinal order: what a test holds two stocks to.
    pub fn keys(&self) -> Vec<String> {
        todo!()
    }
}
