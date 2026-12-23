//! Her railings in bins along her, each on the piece its middle is on; only changed bins rebuilt.

use crate::body;
use drawing::mesh_builder::IndoorsFn;
use drawing::rails::Rails;
use drawing::{railing_remains, ship_drawing, MeshBuilder};
use glam::Mat4;
use shoal_render::{DrawItem, MaterialHandle, Renderer};
use sim::match_state::MatchState;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// Metres.
const BIN: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    Standing,
    /// The ends still held on a post (`railing_remains::held`).
    Remains(i32),
    /// On a collapsed deck.
    Off,
}

struct Bin {
    /// The sim's x of its middle.
    x: f32,
    spans: Vec<usize>,
    items: Vec<DrawItem>,
}

pub struct Railings {
    layout: Arc<ShipLayout>,
    height: f64,
    filed: railing_remains::Filed,
    rails: Rails,
    indoors: Option<IndoorsFn>,
    bins: Vec<Bin>,
    bin_of: Vec<usize>,
    drawn: Vec<Span>,
    /// What `drawn` was made from, by index.
    gone: Vec<usize>,
    collapsed: Vec<usize>,
}

impl Railings {
    /// `paints` from `paints::ship_materials`.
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
            rails: Rails::of(layout),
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

    pub fn stands(&self, span: usize) -> bool {
        self.drawn.get(span) == Some(&Span::Standing)
    }

    pub fn count(&self) -> usize {
        self.drawn.len()
    }

    /// `seen` holds the pose and a snapshot's `railing_hp`; None for her at rest before a match.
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
                    self.rails
                        .standing(&mut mesh, &self.layout, index, self.height);
                }
                Span::Remains(held) => {
                    self.rails
                        .remains(&mut mesh, &self.layout, index, held, self.height);
                }
                Span::Off => {}
            }
        }
        self.bins[bin].items = body::upload_painted(r, &mesh, Mat4::IDENTITY, paints);
    }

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

    /// ADR 0016.
    pub fn free(mut self, r: &mut Renderer) {
        for bin in &mut self.bins {
            for item in bin.items.drain(..) {
                r.remove_mesh(item.mesh);
            }
        }
    }
}
