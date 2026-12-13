//! The credits as plain lines, from `assets/SOURCES.md` (the Unity game's CreditsText).

use crate::language::Language;

pub const NAME: &str = "Last One Dry";

pub const PREFACE: &str = "A brawl aboard a sinking steamer, made with Shoal, an engine written for it in Rust. Every texture, model, figure, sound and typeface in it, and where it came from:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Paragraph,
    /// Drawn after a bullet.
    Item,
    /// Its cells apart by " · ".
    Row,
}

pub fn lines(lang: &Language, register: &str) -> Vec<(Kind, String)> {
    let mut lines = vec![
        (Kind::Heading, NAME.to_string()),
        (Kind::Paragraph, lang.t(PREFACE)),
    ];
    lines.extend(from(register));
    lines
}

/// The tables' rows without their headers and rules.
pub fn from(markdown: &str) -> Vec<(Kind, String)> {
    let mut lines = Vec::new();
    let mut paragraph = String::new();
    let mut running = Kind::Paragraph;
    let mut header = false;
    let close = |lines: &mut Vec<(Kind, String)>, paragraph: &mut String, running: &mut Kind| {
        if !paragraph.is_empty() {
            lines.push((*running, plain(paragraph)));
            paragraph.clear();
        }
        *running = Kind::Paragraph;
    };
    for raw in markdown.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            close(&mut lines, &mut paragraph, &mut running);
            header = false;
        } else if line.starts_with('#') {
            close(&mut lines, &mut paragraph, &mut running);
            lines.push((Kind::Heading, plain(line.trim_start_matches('#').trim())));
        } else if line.starts_with('|') {
            close(&mut lines, &mut paragraph, &mut running);
            let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
            if !header {
                // A table's first row is its header, and its second its rule.
                header = true;
                continue;
            }
            if cells
                .first()
                .is_some_and(|cell| cell.trim().starts_with("---"))
            {
                continue;
            }
            let kept: Vec<String> = cells
                .iter()
                .map(|cell| cell.trim())
                .filter(|cell| !cell.is_empty())
                .map(plain)
                .collect();
            lines.push((Kind::Row, kept.join(" · ")));
        } else if let Some(item) = line.strip_prefix("- ") {
            close(&mut lines, &mut paragraph, &mut running);
            running = Kind::Item;
            paragraph.push_str(item);
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(line);
        }
    }
    close(&mut lines, &mut paragraph, &mut running);
    lines
}

/// A link as its words and its address (the address alone where they are one); no ticks, no bold.
pub fn plain(text: &str) -> String {
    let mut linked = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after.find(']').and_then(|close| {
            let words = &after[..close];
            let tail = &after[close + 1..];
            if words.contains('[') || !tail.starts_with('(') {
                return None;
            }
            let end = tail.find(')')?;
            Some((words, &tail[1..end], open + 1 + close + 1 + end + 1))
        });
        match link {
            Some((words, address, used)) => {
                linked.push_str(&rest[..open]);
                if words == address {
                    linked.push_str(address);
                } else {
                    linked.push_str(&format!("{words} ({address})"));
                }
                rest = &rest[used..];
            }
            None => {
                linked.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    linked.push_str(rest);
    linked.replace('`', "").replace("**", "")
}
