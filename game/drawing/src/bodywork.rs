//! A piece of her body worked out and not yet made a mesh (Unity's `Bodywork`,
//! ShipDrawing::body): its faces out of doors, and indoors in the builder's indoor builder.
//! Pure arithmetic over its layout, so the client works each piece's out on a worker of its
//! own; only the meshes are uploaded on the main thread. A large ship's body is shared out
//! further, in runs (BodyRun) that workers take one after another, the dearest first, each
//! drawn into builders of its own and appended in turn, as one builder would have drawn them.
//!
//! Ported against Unity's: no excluder builder (`Unsea`, ADR 0004); the workers are the
//! caller's, given as a spreader (`Fn(count, work)`, which runs `work(0..count)` however it
//! likes, `serial` or `threads` here, `shoal_jobs` in the client); and the load clock's parts
//! (`Took`) are left to the client, which times the call.

use crate::body_run::{self, BodyRun};
use crate::drawn_apart::DrawnApart;
use crate::mesh_builder::MeshBuilder;
use crate::ship_drawing::{self, BodyFrame, Sorting, PAINTS};
use sim::ship_layout::ShipLayout;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// What runs a count of works, each given its number, however it likes, and returns once all
/// are done: one after another, or on workers at once.
pub type Spread<'a> = &'a (dyn Fn(usize, &(dyn Fn(usize) + Sync)) + Sync);

/// Works run one after another on this thread.
pub fn serial(count: usize, work: &(dyn Fn(usize) + Sync)) {
    for index in 0..count {
        work(index);
    }
}

/// Works run on as many threads as the machine has, this one among them, each taking the next
/// as it is free.
pub fn threads(count: usize, work: &(dyn Fn(usize) + Sync)) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let width = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(count)
        .max(1);
    let take = || loop {
        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if at >= count {
            break;
        }
        work(at);
    };
    std::thread::scope(|scope| {
        for _ in 1..width {
            scope.spawn(take);
        }
        take();
    });
}

pub struct Bodywork {
    /// Her faces out of doors, and in its `indoor` builder those looking into her.
    pub open: MeshBuilder,

    /// How many sortings drew it (one a worker in Unity): one for a body drawn whole.
    pub runs: usize,

    /// Her shell, cells, rooms and seams it was worked out over (BodyFrame), or None for a ship
    /// with no cells: what is drawn apart of her is made over it too (StructureView.Make).
    pub frame: Option<Arc<BodyFrame>>,
}

impl Bodywork {
    /// A piece's body worked out, in the runs given or those BodyRun shares it out in: each
    /// worker takes the dearest run left (BodyRun.weight) as it is free, so the last to finish
    /// is short whatever else the machine is doing, and draws it sorted as a sorting set up
    /// once for a worker (Sorting) — here kept in a pool, one taken by each run as it starts
    /// and handed back as it ends.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        layout: &Arc<ShipLayout>,
        apart: Option<&DrawnApart>,
        stairs: bool,
        boats: bool,
        vents: bool,
        furnished: Option<&HashSet<usize>>,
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
                apart,
                stairs,
                boats,
                vents,
                furnished,
                None,
                Some(&runs[0]),
                frame.as_deref(),
                None,
            );
            made.open.indoor.get_or_insert_with(|| Box::new(fresh()));
            return made;
        }

        // The dearest first; of two as dear, the earlier in Body's order.
        let mut order: Vec<usize> = (0..runs.len()).collect();
        order.sort_by(|&one, &other| {
            runs[other]
                .weight
                .total_cmp(&runs[one].weight)
                .then(one.cmp(&other))
        });

        // Each run read off the same layout and frame, which nothing changes, into builders of
        // its own; each sorting a worker's at a time.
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
                apart,
                stairs,
                boats,
                vents,
                furnished,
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

        // Each run's builders let go as soon as they are appended, the joined ones given their
        // room at once.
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

    /// Its builder, its indoor builder in it, with nothing set to sort what is drawn into it
    /// after: what the client uploads.
    pub fn builder(self) -> MeshBuilder {
        let mut open = self.open;
        open.indoors = None;
        open.coat = None;
        open.dado = None;
        open.dado_rail = None;
        open.fit = None;
        open.seams = None;
        open
    }
}

fn fresh() -> MeshBuilder {
    MeshBuilder::new(PAINTS)
}
