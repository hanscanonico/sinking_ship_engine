//! A bot's way over the floor to the portal its route goes through next (D10, #491), or to its
//! target in its own zone (#497). The walk graph routes as if a zone's floor were open from
//! portal to portal, and it is not always: a passage holds the solid side of the stair down
//! into it and, beside it, the hole of the stair on down; a staircase's room walls in its lift
//! well; a house stands on an open deck, and her gear on her forecastle and poop. While a body
//! could walk straight at the point its route gives — the next Look metres of that walk on a
//! floor, or the leg's own stair, clear of all that holds a body back — the bot walks straight
//! there; else round by the floor: the shortest way to the portal, or the target, over a grid
//! of Cell squares, each one a body could stand on, never a stair but its own — through
//! whatever zones the floor runs through, and over squares Finer of Cell across where none is
//! found over Cell's — then along that way as far as it could walk straight. To an end further
//! off than Narrow the search settles its Most squares long before it gets there: the way round
//! is then as much of one as the search found, to the square it settled nearest that end, kept
//! to the zone the bot stands in — a room nearer the end is no way to it — and from its end the
//! bot looks again. So it comes out of a pocket of the floor a walk straight at a far stair
//! runs into, as the Titanic's boat deck has between her officers' house and the winch beside
//! it; and where that walk would hold but leave its zone short of its portal — into a room
//! beside her C deck's promenade, whose route is back out by the door it came in by — it keeps
//! to its zone's floor instead (Leaves). A bot that makes no headway asks for a way round
//! whatever it found before (RoundAbout). It looks once a think, the bot's own think period,
//! and walks at what it found in between. Asked of the Surfaces of the frame it stands in;
//! nothing here rolls the bot's stream. The Godot game runs the search in its extension where
//! that is loaded, square for square (#410); this is its GDScript, the only path here.
//!
//! Ported from the C# `Ai/BotFloorWay.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot's way over the floor to the portal its route goes through next (D10, #491), or to its target in its own zone (#497). The walk graph routes as if a zone's floor were open from portal to portal, and it is not always: a passage holds the solid side of the stair down into it and, beside it, the hole of the stair on down; a staircase's room walls in its lift well; a house stands on an open deck, and her gear on her forecastle and poop. While a body could walk straight at the point its route gives — the next Look metres of that walk on a floor, or the leg's own stair, clear of all that holds a body back — the bot walks straight there; else round by the floor: the shortest way to the portal, or the target, over a grid of Cell squares, each one a body could stand on, never a stair but its own — through whatever zones the floor runs through, and over squares Finer of Cell across where none is found over Cell's — then along that way as far as it could walk straight. To an end further off than Narrow the search settles its Most squares long before it gets there: the way round is then as much of one as the search found, to the square it settled nearest that end, kept to the zone the bot stands in — a room nearer the end is no way to it — and from its end the bot looks again. So it comes out of a pocket of the floor a walk straight at a far stair runs into, as the Titanic's boat deck has between her officers' house and the winch beside it; and where that walk would hold but leave its zone short of its portal — into a room beside her C deck's promenade, whose route is back out by the door it came in by — it keeps to its zone's floor instead (Leaves). A bot that makes no headway asks for a way round whatever it found before (RoundAbout). It looks once a think, the bot's own think period, and walks at what it found in between. Asked of the Surfaces of the frame it stands in; nothing here rolls the bot's stream. The Godot game runs the search in its extension where that is loaded, square for square (#410); this is its GDScript, the only path here.
pub struct BotFloorWay {
    walk_graph: Shared<WalkGraph>,
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    /// What a square holds, and what a walk straight is looked along by (Snug, Lean).
    snug: f64,
    lean: f64,
    /// Ticks between its looks: the bot's think period.
    every: i32,
    /// Ticks to its next look, and where it walks till then: Vec3.Inf for the point its route gives.
    wait: i32,
    aim: Vec3,
    /// The way round it found last, its points from where it stood to the portal or the target, the leg it is for — null for its target in its own zone — and how many more it may look for along that leg; empty for none. Where that way was looked for to, and whether it stops short of there: as far toward it as the search got (Find).
    way: Vec<Vec3>,
    way_leg: Option<walk_graph::Portal>,
    finds: i32,
    way_to: Vec3,
    short: bool,
    /// Whether the bot, making no headway, has asked for a way round since its last search (RoundAbout): it looks for one though a walk straight holds.
    asked: bool,
    /// Whether a search over Cell's squares found no way round along this leg from further than Narrow off its end, where it does not look over Finer's: it looks again only once within Narrow of it (#567).
    beyond: bool,
    /// How many squares its last search settled.
    settled: i32,
    /// What a search keeps per square (Find), kept from search to search and grown to the most squares one has needed, so a search makes none of it: a square holds what this search put there only while its mark is the search's own (Fresh), and is read as unasked, unreached and unsettled till then. The squares still open, likewise.
    marks: Vec<i32>,
    stands: Vec<u8>,
    cost: Vec<f64>,
    came: Vec<i32>,
    done: Vec<u8>,
    off: Vec<f64>,
    search: i32,
    open: walk_graph::OpenSet,
}

impl BotFloorWay {
    /// The side of a square of the floor a way round is found over, in metres.
    pub const CELL: f64 = 0.25;

    /// How far along a walk straight at its point the bot looks before it trusts it, in metres.
    pub const LOOK: f64 = 2.0;

    /// How far round the box of the bot and the portal a way round is looked for, in metres.
    pub const MARGIN: f64 = 6.0;

    /// The most squares a search for a way round settles before it gives up.
    pub const MOST: i32 = 4096;

    /// The side of a square, as a part of Cell, a way round none was found for over Cell's squares is looked for again over, as far round: a doorway the #360 rule's 0.9 m clear leaves a body's middle a lane narrower than Cell, which no square's middle need fall in.
    pub const FINER: f64 = 0.5;

    /// How near its end a way none was found to over Cell's squares must be for it to look again over Finer's: a doorway's clear width is what keeps a near end from a body, and a search over a far one's floor finer still settles too many squares to find it.
    pub const NARROW: f64 = Self::MARGIN;

    /// How near the way round it found the bot keeps to it: further off, it looks again — and how far its target may move off the end of a way round to it before that way is for where the target stood.
    pub const NEAR: f64 = 1.0;

    /// A body's radius by this is what a square holds: a doorway a body's width wide still lets one through.
    pub const SNUG: f64 = 0.95;

    /// A body's radius by this is what a walk straight is looked along by, a step of twice it at a time: the jamb of a doorway it lines up on (WalkGraph.Toward) stands in no walk's way, a stair's side or a wall does.
    pub const LEAN: f64 = 0.5;

    /// The most ways round it looks for along one leg — or one walk at its target in its own zone — once off the last it found.
    pub const FINDS: i32 = 4;

    /// How many squares either side of the goal's Ends looks over: more than the square and a half it asks of, for the rounding.
    const AROUND: i32 = 3;

    /// The squares ahead along the way that it tries to walk straight to, furthest first.
    pub const AHEAD: &'static [i32] = &[12, 8, 4, 2, 1];

    pub fn new(walk_graph: Shared<WalkGraph>, rules: Arc<BrawlRules>, think_period: i32) -> Self {
        todo!()
    }

    /// How many squares its last search settled.
    pub fn settled(&self) -> i32 {
        todo!()
    }

    /// Where a body at a point on a surface walks to go on along a leg toward to — the walk graph's point for it (WalkGraph.Toward) — or, with no leg, to to in its own zone, where its target stands: to itself while a walk straight at it holds, or the bot is off its feet; else the furthest point along the way round to the leg's entry, or to to, that it could walk straight to — to once that is the way's end, or with no way round found. Between its looks, the same. On the leg's own stair, as it reckons, to: the way round ends at the stair's near end, and it is through it (#550). A railing beside the stair holds its reckoned body off the stair as it holds its body (BotReckoning.BySteps, #557).
    pub fn toward(
        &mut self,
        from: Vec3,
        surface: i32,
        leg: Option<&walk_graph::Portal>,
        to: Vec3,
    ) -> Vec3 {
        todo!()
    }

    /// The bot makes no headway (BotBrain): at its next look it looks for a way round afresh, whatever it found or did not find before along this leg, and though a walk straight holds as far as it looks.
    pub fn round_about(&mut self) {
        todo!()
    }

    /// Whether a body at a point is on the way round it holds for a leg, within Near of a point of it: through whatever zones that way takes it, it is still on its leg.
    pub fn holds(&self, leg: Option<&walk_graph::Portal>, from: Vec3) -> bool {
        todo!()
    }

    /// The shortest way round by the floor from a point to an end — a leg's entry, or the bot's target — over the squares of a grid round the two, Margin past their box, that a body could stand on with its feet at the point's height (Stands, keep), eight ways — never across a corner — as points from the middle of its first square on to the end; empty when the search settles Most squares, or all it can reach, before it comes within a square and a half of the end — and with no shortBy, at once when no square that near stands (Ends): the search could only settle all it can reach. Fine, over squares Finer of Cell across, as many more of them as cover as much floor. With shortBy over 0, a search that ends so gives the way to the square it settled nearest the end — the first such — when that is at least shortBy metres nearer it than the point: that way ends at the square's middle, not at the end. Of two ways as long the one whose cost comes out a hair less is taken, and where the way then turns says what a bot walks at: the grid, the squares' middles and every distance summed are worked as Godot's 32-bit vectors work them (Held, Apart, Diagonal), or the ways are as long and not the same squares (BotFloorWayGoldenTests).
    /// C# defaults: fine = false, shortBy = 0.0.
    pub fn find(
        &mut self,
        from: Vec3,
        end: Vec3,
        keep: &[i32],
        fine: bool,
        short_by: f64,
    ) -> Vec<Vec3> {
        todo!()
    }
}
