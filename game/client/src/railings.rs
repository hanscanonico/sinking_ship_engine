//! Her railings in bins along her, each on the piece its middle is on; only changed bins rebuilt.

use crate::body;
use crate::fitted::BayPiece;
use crate::kit::ModelKit;
use drawing::far_cull;
use drawing::grand_stair::{self, Grand};
use drawing::mesh_builder::IndoorsFn;
use drawing::rails::Rails;
use drawing::torn_end::Cut;
use drawing::{railing_remains, ship_drawing, MeshBuilder};
use glam::{Mat4, Vec3};
use shoal_render::{DrawItem, MaterialHandle, Renderer, Vertex};
use sim::match_state::MatchState;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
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
    /// Each with an x of the piece it is on.
    items: Vec<(f32, DrawItem)>,
}

/// A stretch of a gallery's balustrade as the kit has it, its broken spans cut out (ADR 0404).
struct Bay {
    of: grand_stair::Bay,
    pieces: Vec<BayPiece>,
    /// What its broken spans leave of `pieces`, in meshes of its own; None while all stand.
    left: Option<Vec<DrawItem>>,
}

pub struct Railings {
    layout: Arc<ShipLayout>,
    height: f64,
    filed: railing_remains::Filed,
    rails: Rails,
    indoors: Option<IndoorsFn>,
    bins: Vec<Bin>,
    bin_of: Vec<usize>,
    kit: Arc<ModelKit>,
    bays: Vec<Bay>,
    /// Which bays a span is part of.
    bays_of: BTreeMap<usize, Vec<usize>>,
    drawn: Vec<Span>,
    /// What `drawn` was made from, by index.
    gone: Vec<usize>,
    collapsed: Vec<usize>,
    /// Of the pieces standing.
    cuts: Vec<Cut>,
}

impl Railings {
    /// `paints` from `paints::ship_materials`; `modelled` by `Grand::bays`' numbers.
    pub fn new(
        r: &mut Renderer,
        layout: &Arc<ShipLayout>,
        height: f64,
        paints: &[MaterialHandle],
        kit: Arc<ModelKit>,
        modelled: Vec<BayPiece>,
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
        // A kit without the staircases leaves their spans to be drawn plain.
        let of = match modelled.is_empty() {
            true => Vec::new(),
            false => Grand::of(layout).bays,
        };
        let mut bays_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (number, bay) in of.iter().enumerate() {
            for &span in &bay.spans {
                bays_of.entry(span).or_default().push(number);
            }
        }
        let bay = |of| Bay {
            of,
            pieces: Vec::new(),
            left: None,
        };
        let mut bays: Vec<Bay> = of.into_iter().map(bay).collect();
        for piece in modelled {
            bays[piece.bay as usize].pieces.push(piece);
        }
        let mut railings = Railings {
            layout: Arc::clone(layout),
            height,
            filed: railing_remains::filed(layout),
            rails: Rails::of(layout),
            indoors: ship_drawing::indoors(layout),
            bins,
            bin_of,
            kit,
            bays,
            bays_of,
            drawn: vec![Span::Standing; layout.railings.len()],
            gone: Vec::new(),
            collapsed: Vec::new(),
            cuts: Vec::new(),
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
        cuts: Vec<Cut>,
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
        if gone == self.gone && collapsed == self.collapsed && cuts == self.cuts {
            return;
        }
        let set: HashSet<usize> = gone.iter().copied().collect();
        let mut due = HashSet::new();
        if cuts != self.cuts {
            let mut through = |railings: &Railings| {
                let bins = 0..railings.bins.len();
                due.extend(bins.filter(|&bin| !railings.cuts_through(bin).is_empty()));
            };
            through(self);
            self.cuts = cuts;
            through(self);
        }
        let mut cut = BTreeSet::new();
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
                cut.extend(self.bays_of.get(&index).into_iter().flatten().copied());
            }
        }
        self.gone = gone;
        self.collapsed = collapsed;
        let mut due: Vec<usize> = due.into_iter().collect();
        due.sort_unstable();
        for bin in due {
            self.build(r, bin, paints);
        }
        for bay in cut {
            self.cut(r, bay);
        }
    }

    fn build(&mut self, r: &mut Renderer, bin: usize, paints: &[MaterialHandle]) {
        for (_, item) in self.bins[bin].items.drain(..) {
            r.remove_mesh(item.mesh);
        }
        let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
        if let Some(indoors) = &self.indoors {
            mesh.indoors = Some(Arc::clone(indoors));
            mesh.indoor = Some(Box::new(MeshBuilder::new(ship_drawing::PAINTS)));
        }
        for &index in &self.bins[bin].spans {
            let modelled = self.bays_of.contains_key(&index);
            match self.drawn[index] {
                Span::Standing if modelled => {}
                Span::Standing => {
                    self.rails
                        .standing(&mut mesh, &self.layout, index, self.height);
                }
                Span::Remains(held) => {
                    // A bay's handrail ends in its own model.
                    let held = if modelled { 0 } else { held };
                    self.rails
                        .remains(&mut mesh, &self.layout, index, held, self.height);
                }
                Span::Off => {}
            }
        }
        let x = self.bins[bin].x;
        let halves = match self.cuts_through(bin) {
            cuts if cuts.is_empty() => vec![(x, mesh)],
            cuts => cuts.iter().map(|cut| torn_off(&mesh, cut)).collect(),
        };
        for (x, half) in halves {
            let items = body::upload_painted(r, &half, Mat4::IDENTITY, paints);
            let items = items.into_iter().map(|item| (x, item));
            self.bins[bin].items.extend(items);
        }
    }

    /// The cuts any of a bin's spans reaches, or ends just short of.
    fn cuts_through(&self, bin: usize) -> Vec<Cut> {
        let reached = |cut: &&Cut| {
            self.bins[bin].spans.iter().any(|&span| {
                let railing = &self.layout.railings[span];
                let ends = [railing.from.x as f32, railing.to.x as f32];
                let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
                (low - cut.tear..=high + cut.tear).contains(&cut.at)
            })
        };
        self.cuts.iter().filter(reached).copied().collect()
    }

    fn cut(&mut self, r: &mut Renderer, number: usize) {
        for item in self.bays[number].left.take().into_iter().flatten() {
            r.remove_mesh(item.mesh);
        }
        let bay = &self.bays[number];
        if bay.of.spans.iter().all(|&span| self.stands(span)) {
            return;
        }
        let mut left = Vec::new();
        for BayPiece { key, item, .. } in &bay.pieces {
            let (vertices, indices) = self.kit.piece_mesh(*key);
            let broken = |at: Vec3| {
                let at = item.transform.transform_point3(at);
                let span = bay.of.span_at(&self.layout, at);
                span.is_some_and(|span| !self.stands(span))
            };
            let (vertices, indices) = broken_out(&vertices, &indices, broken);
            if !indices.is_empty() {
                let mesh = r.add_mesh_slices(&vertices, &indices);
                left.push(DrawItem { mesh, ..*item });
            }
        }
        self.bays[number].left = Some(left);
    }

    /// `eye` in her ship space.
    pub fn drawn(&self, piece: impl Fn(f32) -> Mat4, eye: Vec3, out: &mut Vec<DrawItem>) {
        for bin in &self.bins {
            let mut last = None;
            out.extend(bin.items.iter().map(|(x, item)| DrawItem {
                transform: match last {
                    Some((of, at)) if of == *x => at,
                    _ => last.insert((*x, piece(*x))).1,
                },
                wet: crate::sinking::water::sea_wet(item.layers),
                ..*item
            }));
        }
        for bay in &self.bays {
            let middle = bay.of.place.w_axis.truncate();
            if middle.distance(eye) > far_cull::METRES {
                continue;
            }
            let at = piece(middle.x);
            let whole = bay.pieces.iter().map(|piece| &piece.item);
            let whole = whole.filter(|_| bay.left.is_none());
            let items = whole.chain(bay.left.iter().flatten());
            out.extend(items.map(|item| DrawItem {
                transform: at * item.transform,
                wet: crate::sinking::water::sea_wet(item.layers),
                ..*item
            }));
        }
    }

    /// ADR 0016; a whole bay's meshes are the kit's, freed with her fittings.
    pub fn free(mut self, r: &mut Renderer) {
        let bins = self.bins.iter_mut().flat_map(|bin| bin.items.drain(..));
        let bins = bins.map(|(_, item)| item);
        let cut = self.bays.iter_mut().filter_map(|bay| bay.left.take());
        for item in bins.chain(cut.flatten()) {
            r.remove_mesh(item.mesh);
        }
    }
}

/// What a piece keeps of a bin, ending where the rules end its rails, and an x that is on it.
fn torn_off(mesh: &MeshBuilder, cut: &Cut) -> (f32, MeshBuilder) {
    let at = cut.at - cut.toward * cut.tear;
    let mut half = mesh.cut_off(at, cut.toward);
    let end = Cut {
        at,
        tear: 0.0,
        ..*cut
    };
    end.tear(&mut half);
    (at, half)
}

/// A mesh without its triangles whose middles are `broken`, nor the corners only they had.
fn broken_out(
    vertices: &[Vertex],
    indices: &[u32],
    broken: impl Fn(Vec3) -> bool,
) -> (Vec<Vertex>, Vec<u32>) {
    let (mut corners, mut left) = (Vec::new(), Vec::new());
    let mut kept: HashMap<u32, u32> = HashMap::new();
    for face in indices.as_chunks::<3>().0 {
        let at = |corner: &u32| Vec3::from(vertices[*corner as usize].pos);
        if broken(face.iter().map(at).sum::<Vec3>() / 3.0) {
            continue;
        }
        for &corner in face {
            left.push(*kept.entry(corner).or_insert_with(|| {
                corners.push(vertices[corner as usize]);
                corners.len() as u32 - 1
            }));
        }
    }
    (corners, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mesh_broken_in_the_middle_keeps_its_ends() {
        let corner = |x: f32, y: f32| Vertex {
            pos: [x, y, 0.0],
            ..bytemuck::Zeroable::zeroed()
        };
        let vertices: Vec<Vertex> = (0..4)
            .flat_map(|x| [corner(x as f32, 0.0), corner(x as f32, 1.0)])
            .collect();
        let indices: Vec<u32> = (0..3)
            .flat_map(|x| [0, 1, 2, 2, 1, 3].map(|corner| corner + 2 * x))
            .collect();
        let middle = |at: Vec3| at.x > 1.0 && at.x < 2.0;
        let (corners, left) = broken_out(&vertices, &indices, middle);
        assert_eq!(left.len(), 12, "two squares of three");
        assert_eq!(corners.len(), 8);
        for face in left.as_chunks::<3>().0 {
            let xs = face.iter().map(|&i| corners[i as usize].pos[0]);
            assert!(!middle(Vec3::X * xs.sum::<f32>() / 3.0));
        }
        let (corners, left) = broken_out(&vertices, &indices, |_| true);
        assert!(corners.is_empty() && left.is_empty());
    }
}
