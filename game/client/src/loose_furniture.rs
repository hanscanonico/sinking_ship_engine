//! Her loose furniture drawn where the match has it (ADR 0255); outside a match, where it stood.

use crate::her_frame::Placed;
use crate::match_loop::Seen;
use drawing::{far_cull, struck_hand};
use glam::{Mat4, Vec3};
use shoal_render::DrawItem;
use sim::ship_layout::ShipLayout;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::ops::Range;
use std::sync::Arc;

struct Rested {
    entry: Arc<Snapshot>,
    x: f32,
    moved: Mat4,
}

struct Piece {
    prop: usize,
    items: Range<usize>,
    rested: Option<Rested>,
}

pub struct LooseFurniture {
    layout: Arc<ShipLayout>,
    items: Vec<DrawItem>,
    pieces: Vec<Piece>,
    hands: struck_hand::Hands,
}

fn props(seen: &Seen) -> Option<Arc<Vec<Arc<Snapshot>>>> {
    match seen.snapshot.get("props") {
        Some(SnapValue::Records(entries)) => Some(Arc::clone(entries)),
        _ => None,
    }
}

impl LooseFurniture {
    /// Each item with the prop its piece is in a match.
    pub fn new(layout: &Arc<ShipLayout>, mut loose: Vec<(u32, DrawItem)>) -> LooseFurniture {
        loose.sort_by_key(|&(prop, _)| prop);
        let mut pieces = Vec::new();
        let mut from = 0;
        while from < loose.len() {
            let prop = loose[from].0;
            let to = from + loose[from..].partition_point(|&(other, _)| other == prop);
            if (prop as usize) < layout.props.len() {
                pieces.push(Piece {
                    prop: prop as usize,
                    items: from..to,
                    rested: None,
                });
            }
            from = to;
        }
        LooseFurniture {
            layout: Arc::clone(layout),
            items: loose.into_iter().map(|(_, item)| item).collect(),
            pieces,
            hands: struck_hand::Hands::default(),
        }
    }

    pub fn counts(&self) -> (usize, usize) {
        (self.pieces.len(), self.items.len())
    }

    /// `eye` in the world; each piece under the piece of her it stands on.
    pub fn drawn(&mut self, at: &Placed, eye: Vec3, out: &mut Vec<DrawItem>) {
        let eye = at.aboard(eye).inverse().transform_point3(eye);
        let entries = at
            .game
            .and_then(|game| Some((props(game.then)?, props(game.now)?, game.alpha)));
        let time = at.game.map_or(0.0, |game| {
            drawing::loose_view::time_of(&game.then.snapshot, &game.now.snapshot, game.alpha)
        });
        let seats = (at.game).map_or(&[][..], |game| struck_hand::seats(&game.then.snapshot));
        let hands = &mut self.hands;
        for piece in &mut self.pieces {
            let prop = &self.layout.props[piece.prop];
            let home = drawing::axes::point(prop.pos);
            let (x, moved) = match &entries {
                None => (home.x, Mat4::IDENTITY),
                Some((were, are, alpha)) => {
                    let Some(is) = are.get(piece.prop) else {
                        continue;
                    };
                    let was = were.get(piece.prop).unwrap_or(is);
                    let still = Arc::ptr_eq(was, is) && drawing::loose_view::settled(is, time);
                    let rested = (piece.rested.as_ref())
                        .filter(|rested| still && Arc::ptr_eq(&rested.entry, is));
                    match rested {
                        Some(rested) => (rested.x, rested.moved),
                        None => {
                            piece.rested = None;
                            let else_hand = struck_hand::by_index(piece.prop);
                            let hand = hands.of(piece.prop, prop.pos, (was, is), seats, else_hand);
                            let stood = drawing::loose_view::furniture_moved(
                                prop, hand, was, is, *alpha, time,
                            );
                            let Some((pos, moved)) = stood else {
                                continue;
                            };
                            let x = pos.x as f32;
                            if still {
                                piece.rested = Some(Rested {
                                    entry: Arc::clone(is),
                                    x,
                                    moved,
                                });
                            }
                            (x, moved)
                        }
                    }
                }
            };
            if moved.transform_point3(home).distance(eye) > far_cull::METRES {
                continue;
            }
            let ship = at.piece(x) * moved;
            out.extend(self.items[piece.items.clone()].iter().map(|item| DrawItem {
                transform: ship * item.transform,
                ..*item
            }));
        }
    }
}
