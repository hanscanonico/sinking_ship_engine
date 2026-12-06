//! A gettext catalog as read from a .po file (the Unity game's PoCatalog).

use indexmap::IndexMap;

/// Context and id apart by an EOT, as gettext keys them.
const SEPARATOR: char = '\u{4}';

fn key(context: &str, id: &str) -> String {
    let mut key = String::with_capacity(context.len() + id.len() + 1);
    key.push_str(context);
    key.push(SEPARATOR);
    key.push_str(id);
    key
}

/// Each msgstr by its msgid and its msgctxt, the English text being the key. It reads what
/// the Godot game's catalogs hold — comments, a header, msgctxt, strings run over several
/// quoted lines, the escapes `\n`, `\t`, `\"` and `\\` — and keeps only entries with a
/// translation: an empty msgstr, the header among them, is no entry, so the English stands.
/// A plural entry keeps its first form (`msgstr[0]`) under its singular.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoCatalog {
    entries: IndexMap<String, String>,
}

impl PoCatalog {
    /// An empty catalog: everything stays English.
    pub fn new() -> PoCatalog {
        PoCatalog::default()
    }

    /// How many entries have a translation.
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// The (context, msgid) of every entry with a translation, in the order read.
    pub fn keys(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.keys().map(|key| {
            let cut = key.find(SEPARATOR).unwrap_or(0);
            (&key[..cut], &key[cut + SEPARATOR.len_utf8()..])
        })
    }

    /// The translation of a msgid under a context ("" for none), or `None` where the catalog has none.
    pub fn find(&self, id: &str, context: &str) -> Option<&str> {
        self.entries.get(&key(context, id)).map(String::as_str)
    }

    /// Adds every entry of another catalog, over any of this one's under the same key.
    pub fn merge(&mut self, other: PoCatalog) {
        for (key, said) in other.entries {
            self.entries.insert(key, said);
        }
    }

    /// The catalog a .po file's text holds.
    pub fn parse(text: &str) -> PoCatalog {
        #[derive(Clone, Copy, PartialEq)]
        enum Running {
            Context,
            Id,
            Said,
            Plural,
            None,
        }
        struct Entry {
            context: String,
            id: String,
            said: String,
            has_id: bool,
            running: Running,
        }
        impl Entry {
            fn close(&mut self, catalog: &mut PoCatalog) {
                if self.has_id && !self.id.is_empty() && !self.said.is_empty() {
                    catalog
                        .entries
                        .insert(key(&self.context, &self.id), std::mem::take(&mut self.said));
                }
                self.context.clear();
                self.id.clear();
                self.said.clear();
                self.has_id = false;
                self.running = Running::None;
            }
        }

        let mut catalog = PoCatalog::new();
        let mut entry = Entry {
            context: String::new(),
            id: String::new(),
            said: String::new(),
            has_id: false,
            running: Running::None,
        };
        for raw in text.split('\n') {
            let line = raw.trim_matches(|c: char| c.is_whitespace());
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('"') {
                let more = unquoted(line);
                match entry.running {
                    Running::Context => entry.context.push_str(&more),
                    Running::Id => entry.id.push_str(&more),
                    Running::Said => entry.said.push_str(&more),
                    Running::Plural | Running::None => {}
                }
                continue;
            }
            let (word, value) = match line.find(' ') {
                Some(space) => (&line[..space], unquoted(line[space + 1..].trim())),
                None => (line, String::new()),
            };
            match word {
                "msgctxt" => {
                    entry.close(&mut catalog);
                    entry.context = value;
                    entry.running = Running::Context;
                }
                "msgid" => {
                    // A msgid after its msgctxt belongs to it; any other opens an entry of its own.
                    if entry.running != Running::Context {
                        entry.close(&mut catalog);
                    }
                    entry.id = value;
                    entry.has_id = true;
                    entry.running = Running::Id;
                }
                "msgid_plural" => entry.running = Running::Plural,
                "msgstr" | "msgstr[0]" => {
                    entry.said = value;
                    entry.running = Running::Said;
                }
                // msgstr[1] and on: the other plural forms, which no lookup asks for.
                _ => entry.running = Running::Plural,
            }
        }
        entry.close(&mut catalog);
        catalog
    }
}

/// A quoted string of a .po line, its escapes read.
fn unquoted(quoted: &str) -> String {
    let chars: Vec<char> = quoted.chars().collect();
    if chars.len() < 2 || chars[0] != '"' || chars[chars.len() - 1] != '"' {
        return String::new();
    }
    let inner = &chars[1..chars.len() - 1];
    let mut text = String::with_capacity(quoted.len());
    let mut at = 0;
    while at < inner.len() {
        let glyph = inner[at];
        if glyph != '\\' || at + 1 >= inner.len() {
            text.push(glyph);
            at += 1;
            continue;
        }
        at += 1;
        text.push(match inner[at] {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            escaped => escaped,
        });
        at += 1;
    }
    text
}
