//! The language spoken: a value, not a static, so tests never share one; English is the key.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::po_catalog::PoCatalog;

/// The one with no catalogue.
pub const SOURCE: &str = "en";

/// For a noun a sentence needs with its article: "the lifebuoy" is "la bouée".
const WITH_ARTICLE_CONTEXT: &str = "the";

/// "Space" is "Espace".
pub const KEY_CONTEXT: &str = "key";

/// Each under its own name, in the order the settings list them.
pub const NAMES: [(&str, &str); 5] = [
    ("en", "English"),
    ("fr", "Français"),
    ("es", "Español"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
];

pub fn codes() -> Vec<&'static str> {
    NAMES.iter().map(|(code, _)| *code).collect()
}

pub fn offered(code: &str) -> bool {
    NAMES.iter().any(|(offered, _)| *offered == code)
}

/// `fr_CA` or `es-MX` as a system gives it; else [`SOURCE`].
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

/// The command line's, else the player's saved choice, else the system's.
pub fn chosen(run: &str, saved: &str, system: &str) -> String {
    if !run.is_empty() {
        return pick(run);
    }
    pick(if !saved.is_empty() { saved } else { system })
}

/// The Godot game's, then the ports' own.
pub fn catalog_paths(data_root: &Path, code: &str) -> [PathBuf; 2] {
    let folder = data_root.join("locale");
    [
        folder.join(format!("{code}.po")),
        folder.join(format!("{code}.unity.po")),
    ]
}

/// The ports' words over the Godot game's; empty for [`SOURCE`].
pub fn load_catalog(data_root: &Path, code: &str) -> PoCatalog {
    let mut catalog = PoCatalog::new();
    if code == SOURCE {
        return catalog;
    }
    for path in catalog_paths(data_root, code) {
        if let Ok(text) = shoal_os::fs::read_to_string(&path) {
            catalog.merge(PoCatalog::parse(&text));
        }
    }
    catalog
}

/// Godot's `%s`, `%d` and `%.Nf` take any.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// Stands as it is whatever the placeholder.
    Text(String),
    Whole(i64),
    /// Cut to a whole under `%d`; under `%.Nf` with the language's decimal mark.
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

/// `f!(lang, "Seats left %d / %d", left, all)`.
#[macro_export]
macro_rules! f {
    ($lang:expr, $pattern:expr $(, $arg:expr)* $(,)?) => {
        $lang.f($pattern, &[$($crate::language::Arg::from($arg)),*])
    };
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Language {
    code: String,
    catalog: Option<PoCatalog>,
}

impl Language {
    pub fn english() -> Language {
        Language {
            code: SOURCE.to_string(),
            catalog: None,
        }
    }

    /// Unity's `Language.Use`.
    pub fn load(code: &str, data_root: &Path) -> Language {
        let picked = pick(code);
        let catalog = load_catalog(data_root, &picked);
        Language::with_catalog(&picked, catalog)
    }

    fn with_catalog(code: &str, catalog: PoCatalog) -> Language {
        let code = pick(code);
        let catalog = (code != SOURCE).then_some(catalog);
        Language { code, catalog }
    }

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

    /// Itself where no catalogue has it.
    pub fn t(&self, text: &str) -> String {
        self.t_in(text, "")
    }

    /// `context` tells two uses of one text apart.
    pub fn t_in(&self, text: &str, context: &str) -> String {
        self.found(text, context).unwrap_or(text).to_string()
    }

    /// Never the empty text, under which a catalogue keeps its header.
    fn found(&self, text: &str, context: &str) -> Option<&str> {
        let catalog = self.catalog.as_ref().filter(|_| !text.is_empty())?;
        catalog.find(text, context)
    }

    pub fn f(&self, pattern: &str, args: &[Arg]) -> String {
        self.format(&self.t(pattern), args)
    }

    /// Godot's: `%s` any, `%d` a whole, `%.Nf` N places (a text stands as it is), `%%` a percent.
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

    /// "Space", "Espace", "Espacio"; a letter as it is.
    pub fn key(&self, name: &str) -> String {
        self.t_in(name, KEY_CONTEXT)
    }

    /// [`small`], but German keeps a noun's capital: "F / Linksklick".
    pub fn small_noun(&self, noun: &str) -> String {
        if self.code() == "de" {
            noun.to_string()
        } else {
            small(noun)
        }
    }

    /// Between clauses: French puts a no-break space before it.
    pub fn semicolon(&self) -> &'static str {
        if self.code() == "fr" {
            "\u{a0}; "
        } else {
            "; "
        }
    }

    /// For "grab the %s": the catalogue's own, else the noun, English supplying "the".
    pub fn with_article(&self, noun: &str) -> String {
        self.t_in(noun, WITH_ARTICLE_CONTEXT)
    }

    /// 2.5 in English, 2,5 in the others.
    pub fn decimal(&self, value: f64, places: usize, signed: bool) -> String {
        let mut written = format!("{value:.places$}");
        if signed && value >= 0.0 && !written.starts_with('-') {
            written.insert(0, '+');
        }
        self.marked(&written)
    }

    /// The point replaced by the language's decimal mark.
    pub fn marked(&self, number: &str) -> String {
        if self.is_source() {
            number.to_string()
        } else {
            number.replace('.', ",")
        }
    }

    /// 1st, 2nd, 3rd; 1er, 2e; 1.º; 1. in German; 1º in Italian.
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
            "de" => return format!("{place}."),
            "it" => return format!("{place}º"),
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

    /// A data name as a heading: [`titled_english`], or translated with a capital first.
    pub fn titled(&self, words: &str) -> String {
        let spaced = words.replace('_', " ");
        let said = self.named(&spaced);
        if said == spaced || said.is_empty() {
            return titled_english(&spaced);
        }
        capital(&said)
    }

    /// Else from its parts between commas ("grand staircase, B deck"), English unless all known.
    pub fn named(&self, words: &str) -> String {
        if let Some(whole) = self.found(words, "") {
            return whole.to_string();
        }
        // Found, not changed: "bar" is as good French as English.
        let parts: Option<Vec<&str>> = words.split(", ").map(|part| self.found(part, "")).collect();
        parts.map_or_else(|| words.to_string(), |parts| parts.join(", "))
    }
}

pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// As a word inside a line: "Left click" in "F / left click shove".
pub fn small(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Kept small but as a heading's first: "Aft of O", not the Godot game's "Aft Of O".
const SMALL_WORDS: [&str; 13] = [
    "a", "an", "and", "at", "by", "for", "in", "of", "on", "or", "the", "to", "with",
];

/// Each word's first letter up but `SMALL_WORDS` after the first (Unity ResultsText.Titled).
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
