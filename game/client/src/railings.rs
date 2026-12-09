//! Her railings (Unity's `ShowRailings` over `ShipDrawing.Railings`): every span standing a
//! top rail and two under it on stanchions; a span the match has broken, or her sinking has
//! failed, what it leaves (`railing_remains`); a span on a deck that has collapsed, nothing.
//!
//! Her spans are binned by where their middles lie along her, BIN metres to a bin, each bin its
//! own meshes in her space: a bin is drawn on the piece of her its middle stands on (as her
//! fittings are, `far`), and only the bins where a span has changed are built again. The faces
//! looking into her (a rail round a hole in a deck) are sorted indoors as her body's are.

use crate::body;
use drawing::mesh_builder::IndoorsFn;
use drawing::{railing_remains, ship_drawing, MeshBuilder};
use glam::Mat4;
use shoal_render::{DrawItem, MaterialHandle, Renderer};
use sim::match_state::MatchState;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// How long a bin of her railings is along her, in metres.
const BIN: f32 = 4.0;

/// How a span is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    Standing,
    /// Gone: what it leaves, with the ends still held on a post (`railing_remains::held`).
    Remains(i32),
    /// On a deck that has collapsed.
    Off,
}

struct Bin {
    /// Its middle along her (the sim's x).
    x: f32,
    spans: Vec<usize>,
    items: Vec<DrawItem>,
}

/// Her railings on the GPU, as a pose and the match's hits have them.
pub struct Railings {
    layout: Arc<ShipLayout>,
    height: f64,
    filed: railing_remains::Filed,
    indoors: Option<IndoorsFn>,
    bins: Vec<Bin>,
    bin_of: Vec<usize>,
    drawn: Vec<Span>,
    /// What `drawn` was made from: her spans gone, and her platforms collapsed, by index.
    gone: Vec<usize>,
    collapsed: Vec<usize>,
}

impl Railings {
    /// Her railings, every span standing, uploaded in `paints` (`paints::ship_materials`).
    pub fn new(
        r: &mut Renderer,
        layout: &Arc<ShipLayout>,
        height: f64,
        paints: &[MaterialHandle],
    ) -> Railings {
        let mut binned: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        for (index, railing) in layout.railings.iter().enumerate() {
            let middle = ((railing.from.x + railing.to.x) * 0.5) as f32;
            binned
                .entry((middle / BIN).floor() as i32)
                .or_default()
                .push(index);
        }
        let mut bin_of = vec![0; layout.railings.len()];
        let bins: Vec<Bin> = binned
            .into_iter()
            .enumerate()
            .map(|(at, (key, spans))| {
                for &span in &spans {
                    bin_of[span] = at;
                }
                Bin {
                    x: (key as f32 + 0.5) * BIN,
                    spans,
                    items: Vec::new(),
                }
            })
            .collect();
        let mut railings = Railings {
            layout: Arc::clone(layout),
            height,
            filed: railing_remains::filed(layout),
            indoors: ship_drawing::indoors(layout),
            bins,
            bin_of,
            drawn: vec![Span::Standing; layout.railings.len()],
            gone: Vec::new(),
            collapsed: Vec::new(),
        };
        for bin in 0..railings.bins.len() {
            railings.build(r, bin, paints);
        }
        railings
    }

    /// How many spans she has.
    pub fn count(&self) -> usize {
        self.drawn.len()
    }

    /// Her spans as `pose` and a snapshot's railings' hits (`railing_hp`) have them; None for
    /// her at rest, before any match. The bins where a span is drawn otherwise are built again.
    pub fn show(
        &mut self,
        r: &mut Renderer,
        seen: Option<(&ShipPose, &[f64])>,
        paints: &[MaterialHandle],
    ) {
        let (mut gone, mut collapsed) = (Vec::new(), Vec::new());
        if let Some((pose, hp)) = seen {
            let spans = self.layout.railings.len();
            gone.extend(
                pose.broken_railings
                    .iter()
                    .filter_map(|&i| usize::try_from(i).ok()),
            );
            gone.extend(
                MatchState::broken_in(hp)
                    .into_iter()
                    .filter_map(|i| usize::try_from(i).ok()),
            );
            gone.retain(|&i| i < spans);
            gone.sort_unstable();
            gone.dedup();
            collapsed.extend(
                self.layout
                    .platforms
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| pose.collapsed.contains(&p.name))
                    .map(|(i, _)| i),
            );
        }
        if gone == self.gone && collapsed == self.collapsed {
            return;
        }
        let set: HashSet<usize> = gone.iter().copied().collect();
        let mut due = HashSet::new();
        for (index, railing) in self.layout.railings.iter().enumerate() {
            let span = if collapsed.contains(&(railing.platform as usize)) {
                Span::Off
            } else if set.contains(&index) {
                Span::Remains(railing_remains::held_in(
                    &self.layout,
                    &self.filed,
                    index,
                    &set,
                ))
            } else {
                Span::Standing
            };
            if self.drawn[index] != span {
                self.drawn[index] = span;
                due.insert(self.bin_of[index]);
            }
        }
        self.gone = gone;
        self.collapsed = collapsed;
        let mut due: Vec<usize> = due.into_iter().collect();
        due.sort_unstable();
        for bin in due {
            self.build(r, bin, paints);
        }
    }

    /// A bin's spans built again as `drawn` has them, its last meshes freed.
    fn build(&mut self, r: &mut Renderer, bin: usize, paints: &[MaterialHandle]) {
        for item in self.bins[bin].items.drain(..) {
            r.remove_mesh(item.mesh);
        }
        let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
        if let Some(indoors) = &self.indoors {
            mesh.indoors = Some(Arc::clone(indoors));
            mesh.indoor = Some(Box::new(MeshBuilder::new(ship_drawing::PAINTS)));
        }
        for &index in &self.bins[bin].spans {
            match self.drawn[index] {
                Span::Standing => {
                    ship_drawing::railing(&mut mesh, &self.layout, index, self.height)
                }
                Span::Remains(held) => {
                    railing_remains::draw(&mut mesh, &self.layout, index, held, self.height)
                }
                Span::Off => {}
            }
        }
        self.bins[bin].items = body::upload_painted(r, &mesh, Mat4::IDENTITY, paints);
    }

    /// Every bin's items, each placed by `piece` of its middle along her.
    pub fn drawn(&self, piece: impl Fn(f32) -> Mat4, out: &mut Vec<DrawItem>) {
        for bin in &self.bins {
            if bin.items.is_empty() {
                continue;
            }
            let at = piece(bin.x);
            out.extend(bin.items.iter().map(|item| DrawItem {
                transform: at,
                wet: crate::sinking::water::sea_wet(item.layers),
                ..*item
            }));
        }
    }

    /// Frees every mesh it put on the GPU (ADR 0016).
    pub fn free(mut self, r: &mut Renderer) {
        for bin in &mut self.bins {
            for item in bin.items.drain(..) {
                r.remove_mesh(item.mesh);
            }
        }
    }
}
