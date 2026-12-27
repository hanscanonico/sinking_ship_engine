//! Her body worked out in runs on the caller's workers (ADR 0004); only uploads are main-thread.

use crate::body_run::{self, BodyRun};
use crate::mesh_builder::MeshBuilder;
use crate::ship_drawing::{self, BodyScope, PAINTS};
use crate::sorting::{BodyFrame, Sorting};
use sim::ship_layout::ShipLayout;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Runs a count of works, each given its number, and returns once all are done.
pub type Spread<'a> = &'a (dyn Fn(usize, &(dyn Fn(usize) + Sync)) + Sync);

pub fn threads(count: usize, work: &(dyn Fn(usize) + Sync)) {
    spread_over(cores(), count, work);
}

/// Half the threads: a match and its bots run on the rest.
pub fn half_threads(count: usize, work: &(dyn Fn(usize) + Sync)) {
    spread_over(cores() / 2, count, work);
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

fn spread_over(width: usize, count: usize, work: &(dyn Fn(usize) + Sync)) {
    let next = AtomicUsize::new(0);
    let take = || loop {
        let at = next.fetch_add(1, Ordering::Relaxed);
        if at >= count {
            break;
        }
        work(at);
    };
    std::thread::scope(|scope| {
        for _ in 1..width.min(count) {
            scope.spawn(take);
        }
        take();
    });
}

pub struct Bodywork {
    /// Its `indoor` builder holds the faces looking into her.
    pub open: MeshBuilder,

    /// How many sortings drew it (one a worker in Unity).
    pub runs: usize,

    /// None for a ship with no cells; what is drawn apart of her is made over it too.
    pub frame: Option<Arc<BodyFrame>>,
}

impl Bodywork {
    /// The dearest run left goes to each free worker, so the last to finish is short.
    pub fn of(
        layout: &Arc<ShipLayout>,
        scope: BodyScope,
        runs: Option<Vec<BodyRun>>,
        spread: Spread,
    ) -> Bodywork {
        let runs = runs.unwrap_or_else(|| body_run::of(layout, body_run::SHARES, body_run::ALONE));
        let frame = BodyFrame::of(layout).map(Arc::new);
        let mut made = Bodywork {
            open: fresh(),
            runs: 1,
            frame: frame.clone(),
        };
        if runs.len() == 1 {
            ship_drawing::body(
                layout,
                &mut made.open,
                scope,
                None,
                Some(&runs[0]),
                frame.as_deref(),
                None,
            );
            made.open.indoor.get_or_insert_with(|| Box::new(fresh()));
            return made;
        }

        // Of two as dear, the earlier in Body's order.
        let mut order: Vec<usize> = (0..runs.len()).collect();
        order.sort_by(|&one, &other| {
            runs[other]
                .weight
                .total_cmp(&runs[one].weight)
                .then(one.cmp(&other))
        });

        let drawn: Vec<Mutex<Option<MeshBuilder>>> =
            runs.iter().map(|_| Mutex::new(None)).collect();
        let sortings: Mutex<Vec<Sorting>> = Mutex::new(Vec::new());
        let made_sortings = std::sync::atomic::AtomicUsize::new(0);
        spread(order.len(), &|at: usize| {
            let run = order[at];
            let taken = sortings.lock().expect("sortings").pop();
            let mut sorting = taken.or_else(|| {
                made_sortings.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                frame
                    .as_deref()
                    .and_then(|frame| Sorting::of(layout, frame))
            });
            let mut part = fresh();
            ship_drawing::body(
                layout,
                &mut part,
                scope,
                None,
                Some(&runs[run]),
                frame.as_deref(),
                sorting.as_mut(),
            );
            if let Some(sorting) = sorting {
                sortings.lock().expect("sortings").push(sorting);
            }
            *drawn[run].lock().expect("drawn") = Some(part);
        });

        let mut parts: Vec<MeshBuilder> = drawn
            .into_iter()
            .map(|part| part.into_inner().expect("drawn").expect("every run drawn"))
            .collect();
        let mut indoors: Vec<MeshBuilder> = parts
            .iter_mut()
            .map(|part| part.indoor.take().map_or_else(fresh, |indoor| *indoor))
            .collect();
        let mut indoor = fresh();
        made.open.reserve(&parts.iter().collect::<Vec<_>>());
        indoor.reserve(&indoors.iter().collect::<Vec<_>>());
        for (part, inside) in parts.drain(..).zip(indoors.drain(..)) {
            made.open.append(&part);
            indoor.append(&inside);
        }
        made.open.indoor = Some(Box::new(indoor));
        made.runs = made_sortings.into_inner().max(1);
        made
    }

    /// With nothing set to sort what is drawn into it after: what the client uploads.
    pub fn builder(self) -> MeshBuilder {
        let mut open = self.open;
        open.clear_modes();
        open
    }
}

fn fresh() -> MeshBuilder {
    MeshBuilder::new(PAINTS)
}
