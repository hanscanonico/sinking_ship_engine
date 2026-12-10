//! What the drawing makes of every ship on the CPU, held to `tests/drawn/NAME.txt`: counts, and
//! digests of places rounded to the millimetre (axes to a thousandth), the same on every OS.
//! `REWRITE_OURS=1 cargo test -p drawing --test all -- drawn::` writes them anew from the drawing.

use crate::common;

use drawing::deck_light_places;
use drawing::fittings::{EveryPart, Fittings, Placement};
use drawing::lamp_places;
use drawing::livery::{Lettered, Row, ShipLivery, Srgb};
use drawing::room_furniture;
use drawing::room_kinds;
use drawing::room_lining;
use drawing::ship_drawing;
use drawing::ship_fittings;
use sim::brawl_rules::BrawlRules;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use std::collections::BTreeMap;
use std::fmt::Write;

/// FNV-1a over 64 bits, of integers and text only.
struct Digest(u64);

impl Digest {
    fn new() -> Digest {
        Digest(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn int(&mut self, value: i64) {
        self.bytes(&value.to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
        self.bytes(&[0xFF]);
    }

    /// A length in thousandths (millimetres for metres); NaN and the infinities each their own.
    fn milli(&mut self, value: f64) {
        self.int(milli(value));
    }

    fn millis(&mut self, values: &[f32]) {
        values.iter().for_each(|&v| self.milli(v as f64));
    }

    fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
}

fn milli(value: f64) -> i64 {
    if value.is_nan() {
        i64::MIN
    } else if value.is_infinite() {
        i64::MAX * value.signum() as i64
    } else {
        (value * 1000.0).round() as i64
    }
}

/// The match's rules her rigging keeps a body clear by.
fn rules() -> &'static BrawlRules {
    static RULES: std::sync::OnceLock<BrawlRules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| BrawlRules::load_default(&common::data_root()).expect("the rules"))
}

fn placement(digest: &mut Digest, placement: &Placement) {
    digest.text(&placement.part);
    digest.millis(&placement.place.to_cols_array());
    for flag in [
        placement.inside,
        placement.casts,
        placement.wire,
        placement.fit_to_shell,
    ] {
        digest.int(flag as i64);
    }
    let coats = &placement.coats;
    for finish in [
        coats.but,
        coats.painted,
        coats.covered,
        coats.glazed,
        coats.only,
    ] {
        digest.int(finish.map_or(-1, |f| f as i64));
    }
    for (from, to) in &coats.recoated {
        digest.int(*from as i64);
        digest.int(*to as i64);
    }
    digest.millis(&[placement.cut_under, placement.cut_over]);
    digest.millis(&placement.probe.to_array());
    if let Some(hinge) = &placement.hinge {
        digest.millis(&hinge.pin.to_array());
        digest.millis(&hinge.axis.to_array());
        digest.millis(&hinge.arm.to_array());
        digest.millis(&[hinge.gyration, hinge.low, hinge.high]);
    }
}

/// Per family (an apart's prefixed with its name): placements, quads, signs and daylit panes.
#[derive(Default)]
struct Family {
    placements: usize,
    quads: usize,
    signs: usize,
    panes: usize,
    digest: Option<Digest>,
}

impl Family {
    fn digest(&mut self) -> &mut Digest {
        self.digest.get_or_insert_with(Digest::new)
    }
}

fn gather(fittings: &Fittings<'_>, apart: &str, into: &mut BTreeMap<String, Family>) {
    let key = |family: &str| format!("{apart}{}", if family.is_empty() { "-" } else { family });
    for found in &fittings.placements {
        let family = into.entry(key(found.family)).or_default();
        family.placements += 1;
        placement(family.digest(), found);
    }
    for quad in &fittings.quads {
        let family = into.entry(key(quad.family)).or_default();
        family.quads += 1;
        let digest = family.digest();
        quad.corners
            .iter()
            .for_each(|c| digest.millis(&c.to_array()));
        quad.places
            .iter()
            .for_each(|p| digest.millis(&p.to_array()));
        digest.millis(&quad.normal.to_array());
        digest.int(quad.inside as i64);
        digest.int(quad.finish as i64);
    }
    for sign in &fittings.signs {
        let family = into.entry(key(sign.family)).or_default();
        family.signs += 1;
        let digest = family.digest();
        digest.text(&sign.words);
        for at in [sign.centre, sign.across, sign.normal] {
            digest.millis(&at.to_array());
        }
        digest.millis(&[sign.em]);
        digest.int(sign.inside as i64);
        digest.int(sign.finish as i64);
    }
    if !fittings.daylit.is_empty() {
        let family = into.entry(format!("{apart}panes")).or_default();
        for pane in &fittings.daylit {
            family.panes += 1;
            let digest = family.digest();
            digest.millis(&pane.at.to_array());
            digest.millis(&pane.inward.to_array());
            digest.millis(&[pane.wide, pane.high]);
        }
    }
    for (name, inner) in fittings.aparts() {
        gather(inner, &format!("{apart}{name}/"), into);
    }
}

fn colour(colour: Option<Srgb>) -> String {
    colour.map_or("-".to_owned(), |c| {
        let [r, g, b] = c.map(|v| milli(v as f64));
        format!("{r},{g},{b}")
    })
}

fn row(digest: &mut Digest, row: &Row) {
    digest.millis(&[row.v, row.from, row.to, row.pitch]);
    digest.int(row.near as i64);
    digest.int(row.side as i64);
}

fn lettered(lettered: &Option<Lettered>) -> String {
    lettered.as_ref().map_or("-".to_owned(), |l| {
        format!(
            "{:?} at {} foot {} high {}",
            l.words,
            milli(l.at as f64),
            milli(l.foot as f64),
            milli(l.height as f64)
        )
    })
}

/// Her livery: her scheme written out, where it is laid digested.
fn livery(name: &str, out: &mut String) {
    let layout = common::load_ship(name);
    let livery = ShipLivery::of(&layout);
    let s = &livery.scheme;
    let _ = writeln!(
        out,
        "livery scheme hull {} bottom {} house {} funnel {} funnel_top {} age {}",
        colour(s.hull),
        colour(s.bottom),
        colour(s.house),
        colour(s.funnel),
        colour(s.funnel_top),
        milli(s.age as f64)
    );
    let _ = writeln!(
        out,
        "livery lines sheer {} boot {} upper {}",
        s.sheer_line
            .map_or("-".to_owned(), |(c, wide, under)| format!(
                "{} {} {}",
                colour(Some(c)),
                milli(wide as f64),
                milli(under as f64)
            )),
        s.boot_top.map_or("-".to_owned(), |(c, up)| format!(
            "{} {}",
            colour(Some(c)),
            milli(up as f64)
        )),
        s.upper.map_or("-".to_owned(), |(c, over)| format!(
            "{} {}",
            colour(Some(c)),
            milli(over as f64)
        )),
    );
    let _ = writeln!(
        out,
        "livery names {:?} {:?} {:?} in {}",
        s.bow,
        s.stern,
        s.port_of,
        colour(Some(s.lettering))
    );
    let _ = writeln!(out, "livery bow {}", lettered(&livery.bow));
    let _ = writeln!(out, "livery stern {}", lettered(&livery.stern));
    let _ = writeln!(out, "livery port_of {}", lettered(&livery.port_of));
    let mut laid = Digest::new();
    for band in &livery.bands {
        laid.millis(&[band.from, band.to]);
        laid.millis(&band.colour);
    }
    livery.ports.iter().for_each(|r| row(&mut laid, r));
    laid.millis(&[livery.port_radius, livery.port_rim]);
    if let Some(hawse) = livery.hawse {
        laid.millis(&hawse);
    }
    if let Some(scuppers) = &livery.scuppers {
        row(&mut laid, scuppers);
    }
    if let Some(draft) = &livery.draft {
        laid.millis(&[draft.fore, draft.aft, draft.keel, draft.top]);
    }
    let _ = writeln!(
        out,
        "livery laid {} bands {} port rows {}",
        livery.bands.len(),
        livery.ports.len(),
        laid.hex()
    );
}

/// Her rooms: each one's kind and its lining in every kind of cell, her lamps and her furniture.
fn rooms(name: &str, out: &mut String) {
    let layout = common::load_ship(name);
    let kinds = room_kinds::of(&layout, None);
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    let mut linings = Digest::new();
    for (room, kind) in layout.rooms.iter().zip(&kinds) {
        *by_kind.entry(format!("{kind:?}")).or_default() += 1;
        linings.text(&format!("{kind:?}"));
        for cell in 0..CellKind::COUNT {
            let cell = CellKind::from_i32(cell).expect("a cell kind");
            let lining = room_lining::for_room(*kind, &room.name, cell);
            linings.text(&format!("{lining:?}"));
        }
    }
    let kinds_told: Vec<String> = by_kind.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let _ = writeln!(out, "rooms {} {}", layout.rooms.len(), kinds_told.join(" "));
    let _ = writeln!(out, "rooms linings {}", linings.hex());

    let cells = layout.structure.clone().map(CellMap::new);
    let mut lamps = Digest::new();
    let mut hung = 0;
    for (room, kind) in layout.rooms.iter().zip(&kinds) {
        for lamp in lamp_places::all_of_kind(&layout, room, cells.as_ref(), *kind, None) {
            hung += 1;
            for at in [lamp.light, lamp.mount, lamp.out] {
                lamps.milli(at.x);
                lamps.milli(at.y);
                lamps.milli(at.z);
            }
            lamps.int(lamp.globe as i64);
            lamps.int(lamp.fitted as i64);
            lamps.int(lamp.bulbs as i64);
            lamps.milli(lamp.reach);
        }
    }
    let _ = writeln!(out, "lamps {hung} {}", lamps.hex());

    let lights = deck_light_places::all(&layout, rules().railing_height);
    let mut deck = Digest::new();
    for light in &lights {
        deck.text(&format!("{:?}", light.kind));
        for at in [light.mount, light.out, light.glass, light.behind] {
            deck.milli(at.x);
            deck.milli(at.y);
            deck.milli(at.z);
        }
    }
    let _ = writeln!(out, "deck lights {} {}", lights.len(), deck.hex());

    let mut furniture: BTreeMap<String, usize> = BTreeMap::new();
    let mut pieces = Digest::new();
    for piece in room_furniture::of(&layout) {
        *furniture.entry(format!("{:?}", piece.kind)).or_default() += 1;
        pieces.int(piece.index as i64);
        pieces.int(piece.room_index as i64);
        pieces.text(&format!("{:?}", piece.kind));
    }
    let told: Vec<String> = furniture.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let _ = writeln!(out, "furniture {} {}", told.join(" "), pieces.hex());
}

/// Her fittings with a kit that has every model, family by family.
fn fittings(name: &str, out: &mut String) {
    let layout = common::ship(name);
    let kit = EveryPart;
    let mut fittings =
        Fittings::new(&kit, &layout, ship_drawing::indoors(&layout)).with_rules(rules());
    ship_fittings::dress(&mut fittings);
    let mut families = BTreeMap::new();
    gather(&fittings, "", &mut families);
    for (name, family) in &mut families {
        let digest = family.digest().hex();
        let _ = writeln!(
            out,
            "fittings {name} placements {} quads {} signs {} panes {} {digest}",
            family.placements, family.quads, family.signs, family.panes
        );
    }
}

fn drawn(name: &str) -> String {
    let mut out = String::new();
    livery(name, &mut out);
    rooms(name, &mut out);
    fittings(name, &mut out);
    out.lines()
        .map(|line| {
            format!(
                "{}
",
                line.trim_end()
            )
        })
        .collect()
}

/// Every ship of her data drawn as her snapshot has her; rewritten under REWRITE_OURS=1.
#[test]
fn every_ship_is_drawn_as_her_snapshot_has_her() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/drawn");
    let rewrite = std::env::var_os("REWRITE_OURS").is_some_and(|v| v == "1");
    let mut parted = Vec::new();
    for name in common::FLEET {
        let text = drawn(name);
        let path = folder.join(format!("{name}.txt"));
        if rewrite {
            std::fs::create_dir_all(&folder).expect("the snapshots' folder");
            std::fs::write(&path, &text).expect("a snapshot written");
            continue;
        }
        let recorded = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e} (REWRITE_OURS=1 writes it)", path.display()))
            .replace("\r\n", "\n");
        let first = text
            .lines()
            .zip(recorded.lines())
            .position(|(a, b)| a != b)
            .or_else(|| (text.lines().count() != recorded.lines().count()).then_some(usize::MAX));
        if let Some(line) = first {
            let ours = text.lines().nth(line).unwrap_or("(more lines)");
            let theirs = recorded.lines().nth(line).unwrap_or("(more lines)");
            parted.push(format!(
                "{name}: line {}\n  drawn:    {ours}\n  recorded: {theirs}",
                line.wrapping_add(1)
            ));
        }
    }
    assert!(
        parted.is_empty(),
        "drawn otherwise than recorded (REWRITE_OURS=1 to accept):\n{}",
        parted.join("\n")
    );
}
