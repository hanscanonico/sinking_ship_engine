//! The language the game speaks (the Unity game's Language): English, as the code writes
//! it, or French or Spanish from the catalogues under `data/locale` — the Godot game's own
//! `fr.po` and `es.po`, and beside each the words only the ports have (`fr.unity.po`).
//!
//! The English text is the key: whatever the code composes asks [`Language::t`] for its
//! pattern and fills it in after ([`Language::f`], the [`f!`](crate::f) macro), and a msgid
//! no catalogue has stays English. Unity kept the language in a static; here it is a value
//! the client holds and hands to whatever words itself, so changing the language is making
//! a new one, and tests never share one.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::po_catalog::PoCatalog;

/// The language the code is written in: the one with no catalogue.
pub const SOURCE: &str = "en";

/// The context a noun is asked for under when a sentence needs its article with it: "the lifebuoy" is "la bouée".
pub const WITH_ARTICLE_CONTEXT: &str = "the";

/// The context a key's name is asked for under ("Space" is "Espace").
pub const KEY_CONTEXT: &str = "key";

/// The languages on offer, by code, each under its own name, in the order the settings list them.
pub const NAMES: [(&str, &str); 3] = [("en", "English"), ("fr", "Français"), ("es", "Español")];

/// The codes on offer, in the settings' order.
pub fn codes() -> Vec<&'static str> {
    NAMES.iter().map(|(code, _)| *code).collect()
}

/// Whether a code is one of the languages on offer.
pub fn offered(code: &str) -> bool {
    NAMES.iter().any(|(offered, _)| *offered == code)
}

/// The language on offer a code names — as a system or a player gives it, `fr_CA` or `es-MX` — else [`SOURCE`].
pub fn pick(wanted: &str) -> String {
    let replaced = wanted.replace('-', "_");
    let code = replaced
        .split('_')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if offered(&code) {
        code
    } else {
        SOURCE.to_string()
    }
}

/// The language a run speaks: the command line's when it named one, else the player's saved choice, else the system's.
pub fn chosen(run: &str, saved: &str, system: &str) -> String {
    if !run.is_empty() {
        return pick(run);
    }
    pick(if !saved.is_empty() { saved } else { system })
}

/// Where a language's catalogues lie under a data folder: the Godot game's, then the ports' own.
pub fn catalog_paths(data_root: &Path, code: &str) -> [PathBuf; 2] {
    let folder = data_root.join("locale");
    [
        folder.join(format!("{code}.po")),
        folder.join(format!("{code}.unity.po")),
    ]
}

/// A language's catalogue, read from a data folder: the Godot game's with the ports' words over it; empty for [`SOURCE`].
pub fn load_catalog(data_root: &Path, code: &str) -> PoCatalog {
    let mut catalog = PoCatalog::new();
    if code == SOURCE {
        return catalog;
    }
    for path in catalog_paths(data_root, code) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            catalog.merge(PoCatalog::parse(&text));
        }
    }
    catalog
}

/// One argument of a pattern ([`Language::format`]): Godot's `%s`, `%d` and `%.Nf` take any.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// Text, standing as it is whatever the placeholder.
    Text(String),
    /// A whole number.
    Whole(i64),
    /// A number: to so many places under `%.Nf` (with the language's mark), cut to a whole
    /// under `%d`, as it is under `%s`.
    Number(f64),
}

impl From<&str> for Arg {
    fn from(text: &str) -> Arg {
        Arg::Text(text.to_string())
    }
}

impl From<String> for Arg {
    fn from(text: String) -> Arg {
        Arg::Text(text)
    }
}

impl From<&String> for Arg {
    fn from(text: &String) -> Arg {
        Arg::Text(text.clone())
    }
}

impl From<i32> for Arg {
    fn from(whole: i32) -> Arg {
        Arg::Whole(whole as i64)
    }
}

impl From<i64> for Arg {
    fn from(whole: i64) -> Arg {
        Arg::Whole(whole)
    }
}

impl From<usize> for Arg {
    fn from(whole: usize) -> Arg {
        Arg::Whole(whole as i64)
    }
}

impl From<f64> for Arg {
    fn from(number: f64) -> Arg {
        Arg::Number(number)
    }
}

/// A pattern in a language, filled in: `f!(lang, "Seats left %d / %d", left, all)`.
#[macro_export]
macro_rules! f {
    ($lang:expr, $pattern:expr $(, $arg:expr)* $(,)?) => {
        $lang.f($pattern, &[$($crate::language::Arg::from($arg)),*])
    };
}

/// A language in use: its code and its catalogue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Language {
    code: String,
    catalog: Option<PoCatalog>,
}

impl Language {
    /// English, as the code writes it: nothing looked up.
    pub fn english() -> Language {
        Language {
            code: SOURCE.to_string(),
            catalog: None,
        }
    }

    /// A language as [`pick`] reads its code, its catalogue read from a data folder (Unity's `Language.Use`).
    pub fn load(code: &str, data_root: &Path) -> Language {
        let picked = pick(code);
        let catalog = load_catalog(data_root, &picked);
        Language::with_catalog(&picked, catalog)
    }

    /// A language from a catalogue given (a test's).
    pub fn with_catalog(code: &str, catalog: PoCatalog) -> Language {
        let code = pick(code);
        let catalog = (code != SOURCE).then_some(catalog);
        Language { code, catalog }
    }

    /// The code of the language: "en", "fr" or "es".
    pub fn code(&self) -> &str {
        if self.code.is_empty() {
            SOURCE
        } else {
            &self.code
        }
    }

    fn is_source(&self) -> bool {
        self.code() == SOURCE
    }

    /// A text in the language; itself where no catalogue has it.
    pub fn t(&self, text: &str) -> String {
        self.t_in(text, "")
    }

    /// A text in the language under a context where the catalogues tell two uses of it apart; itself where no catalogue has it.
    pub fn t_in(&self, text: &str, context: &str) -> String {
        match &self.catalog {
            Some(catalog) if !text.is_empty() => {
                catalog.find(text, context).unwrap_or(text).to_string()
            }
            _ => text.to_string(),
        }
    }

    /// A pattern in the language, filled in ([`Language::format`]).
    pub fn f(&self, pattern: &str, args: &[Arg]) -> String {
        self.format(&self.t(pattern), args)
    }

    /// A pattern of Godot's filled in, its arguments in order: `%s` any (a number written as
    /// the language writes it), `%d` a whole number, `%.Nf` a number to N places (a text
    /// given for one stands as it is), `%%` a percent sign.
    pub fn format(&self, pattern: &str, args: &[Arg]) -> String {
        let chars: Vec<char> = pattern.chars().collect();
        let mut text = String::with_capacity(pattern.len() + 16);
        let mut next = 0;
        let mut at = 0;
        while at < chars.len() {
            let glyph = chars[at];
            if glyph != '%' || at + 1 >= chars.len() {
                text.push(glyph);
                at += 1;
                continue;
            }
            let mut kind = chars[at + 1];
            if kind == '%' {
                text.push('%');
                at += 2;
                continue;
            }
            let mut places: i32 = -1;
            let mut end = at + 1;
            if kind == '.' {
                let mut digits = end + 1;
                while digits < chars.len() && chars[digits].is_ascii_digit() {
                    digits += 1;
                }
                if digits >= chars.len() || chars[digits] != 'f' || digits == end + 1 {
                    text.push(glyph);
                    at += 1;
                    continue;
                }
                places = chars[end + 1..digits]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0);
                end = digits;
                kind = 'f';
            } else if kind != 's' && kind != 'd' {
                text.push(glyph);
                at += 1;
                continue;
            }
            if let Some(arg) = args.get(next) {
                self.written(&mut text, arg, kind, places);
            }
            next += 1;
            at = end + 1;
        }
        text
    }

    fn written(&self, text: &mut String, arg: &Arg, kind: char, places: i32) {
        match arg {
            Arg::Text(said) => text.push_str(said),
            Arg::Whole(whole) => {
                let _ = write!(text, "{whole}");
            }
            Arg::Number(number) if kind == 'f' => {
                let fixed = format!("{:.*}", places.max(0) as usize, number);
                text.push_str(&self.marked(&fixed));
            }
            Arg::Number(number) if kind == 'd' => {
                let _ = write!(text, "{}", *number as i64);
            }
            Arg::Number(number) => {
                let _ = write!(text, "{number}");
            }
        }
    }

    /// A key's name as the language says it: "Space", "Espace", "Espacio"; a letter as it is.
    pub fn key(&self, name: &str) -> String {
        self.t_in(name, KEY_CONTEXT)
    }

    /// A noun with its article, for a sentence that takes one ("grab the %s"): the catalogue's own, else the noun, English supplying "the".
    pub fn with_article(&self, noun: &str) -> String {
        self.t_in(noun, WITH_ARTICLE_CONTEXT)
    }

    /// A number to so many places, with its sign when signed, as the language writes it: 2.5 in English, 2,5 in French and Spanish.
    pub fn decimal(&self, value: f64, places: usize, signed: bool) -> String {
        let mut written = format!("{value:.places$}");
        if signed && value >= 0.0 && !written.starts_with('-') {
            written.insert(0, '+');
        }
        self.marked(&written)
    }

    /// A number written with a point, with the language's decimal mark instead.
    pub fn marked(&self, number: &str) -> String {
        if self.is_source() {
            number.to_string()
        } else {
            number.replace('.', ",")
        }
    }

    /// A place as a ranking says it: 1st, 2nd, 3rd; 1er, 2e; 1.º, 2.º.
    pub fn ordinal(&self, place: i32) -> String {
        match self.code() {
            "fr" => {
                return if place == 1 {
                    "1er".to_string()
                } else {
                    format!("{place}e")
                }
            }
            "es" => return format!("{place}.º"),
            _ => {}
        }
        let tens = place % 100;
        let suffix = if (11..=13).contains(&tens) {
            "th"
        } else {
            match place % 10 {
                1 => "st",
                2 => "nd",
                3 => "rd",
                _ => "th",
            }
        };
        format!("{place}{suffix}")
    }

    /// A name out of the data — a ship, a room, a deck, a tier — as a heading: in English
    /// each word's first letter up ([`titled_english`]); in another language its
    /// translation, the first letter a capital. Underscores are spaces.
    pub fn titled(&self, words: &str) -> String {
        let spaced = words.replace('_', " ");
        let said = self.named(&spaced);
        if said == spaced || said.is_empty() {
            return titled_english(&spaced);
        }
        capital(&said)
    }

    /// A name out of the data in the words of the language, its letters as they stand: the
    /// catalogue's whole, else put together from its parts between commas ("grand
    /// staircase, B deck"), and English unless every part is known.
    pub fn named(&self, words: &str) -> String {
        let whole = self.t(words);
        if whole != words || !words.contains(", ") {
            return whole;
        }
        let mut parts = Vec::new();
        for part in words.split(", ") {
            let said = self.t(part);
            if said == part {
                return words.to_string();
            }
            parts.push(said);
        }
        parts.join(", ")
    }
}

/// A text with its first letter a capital, as a line of its own starts.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A text with its first letter small, as a word inside a line: "Left click" in "F / left click shove".
pub fn small(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The small words a heading keeps small but as its first: "Aft of O", not the Godot game's "Aft Of O".
pub const SMALL_WORDS: [&str; 13] = [
    "a", "an", "and", "at", "by", "for", "in", "of", "on", "or", "the", "to", "with",
];

/// A name as a heading in English (the Unity game's ResultsText.Titled): each word's first
/// letter up (the Godot game's `String.capitalize`), but a small word's ([`SMALL_WORDS`])
/// after the first.
pub fn titled_english(name: &str) -> String {
    let spaced = name.replace('_', " ");
    spaced
        .split(' ')
        .enumerate()
        .map(|(at, word)| {
            if !word.is_empty() && (at == 0 || !SMALL_WORDS.contains(&word)) {
                capital(word)
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
