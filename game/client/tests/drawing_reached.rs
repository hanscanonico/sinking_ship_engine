//! Every `pub` function of `game/drawing`, `game/shell` and `game/sound` is reached by the
//! game, not only by tests. Each crate has its list of those left unreached, beside this file.
//!
//! The railings were ported into `drawing`, unit-tested, and never called by the client: every
//! ship sailed without them for days, and nothing said so, because rustc's dead-code lint is
//! silent about the `pub` items of a library. This test says so. It reads the workspace's
//! sources as text (no compiler, well under a second) and fails on a `pub fn` of
//! `game/drawing/src` that no non-test code of the game names: not the client, the shell, the
//! sound, the bots, nor drawing itself.
//!
//! "Reached", as read here, after comments, doc comments, string and char literals,
//! `#[cfg(test)]` / `#[test]` items and `tests/` folders are gone:
//! - a free function `m::f` is named as `m::f` / `drawing::m::f` / `crate::m::f` (through any
//!   `use … as` alias of `m`), or unqualified as `f` in its own file, or in a file that imports
//!   it (`use drawing::m::f`, `use drawing::m::{f as g}`, `use drawing::m::*`), or through a
//!   `pub use` re-export of it;
//! - a method `T::f` is named as `T::f` (or `Self::f` inside an `impl T`), or, when it takes
//!   `self`, called as `.f(` / `.f::<` on anything (types are not resolved: any `.f(` counts);
//! - the function's own body naming it (recursion) does not count, nor does a `use` line.
//!
//! Functions in `impl Trait for T` are reached through the trait and are not checked, nor are
//! `pub(crate)` ones (the dead-code lint covers them). A function reached by nothing but tests
//! is listed with its reason in `drawing_reached.txt`, beside this file; the list is held to
//! the code both ways, so it cannot rot.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A crate held to being reached: its name, its sources, and its list of the unreached.
struct Held {
    name: &'static str,
    exceptions: &'static str,
}

const DRAWING: Held = Held {
    name: "drawing",
    exceptions: "game/client/tests/drawing_reached.txt",
};

/// The game's crates that may reach another's functions.
const GAME: [&str; 5] = ["client", "drawing", "shell", "sound", "bots"];

/// Every `pub fn` of `held` reached by the other crates of the game, or listed.
fn held_reached(held: &Held) {
    let started = Instant::now();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = scan_crate(&root, &format!("game/{}/src", held.name), true);
    let mut consumers = Vec::new();
    for name in GAME.iter().filter(|name| **name != held.name) {
        consumers.extend(scan_crate(&root, &format!("game/{name}/src"), false));
    }
    let unreached = unreached(held.name, &target, &consumers);
    let listed = std::fs::read_to_string(root.join(held.exceptions))
        .unwrap_or_else(|e| panic!("{}: {e}", held.exceptions));
    let problems = held_to_list(held, &unreached, &defined(&target), &listed);
    let took = started.elapsed();
    assert!(
        problems.is_empty(),
        "\n{}\n\n(game/client/tests/drawing_reached.rs; scanned in {took:?})\n",
        problems.join("\n")
    );
}

#[test]
fn every_pub_fn_of_drawing_is_reached_by_the_game() {
    held_reached(&DRAWING);
}

#[test]
fn every_pub_fn_of_shell_is_reached_by_the_game() {
    held_reached(&Held {
        name: "shell",
        exceptions: "game/client/tests/shell_reached.txt",
    });
}

#[test]
fn every_pub_fn_of_sound_is_reached_by_the_game() {
    held_reached(&Held {
        name: "sound",
        exceptions: "game/client/tests/sound_reached.txt",
    });
}

/// What is wrong between the unreached functions and the list, each with what to do about it.
fn held_to_list(
    held: &Held,
    unreached: &BTreeMap<String, String>,
    defined: &HashSet<String>,
    listed: &str,
) -> Vec<String> {
    let (krate, exceptions) = (held.name, held.exceptions);
    let mut problems = Vec::new();
    let mut seen = HashSet::new();
    for (number, line) in listed.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = format!("{exceptions}:{}", number + 1);
        let Some((path, reason)) = line.split_once(" — ") else {
            problems.push(format!(
                "{at}: `{line}` is not `module::name — reason` (an em dash between spaces)"
            ));
            continue;
        };
        let (path, reason) = (path.trim(), reason.trim());
        if reason.is_empty() {
            problems.push(format!("{at}: `{path}` has no reason"));
        }
        if !seen.insert(path.to_string()) {
            problems.push(format!("{at}: `{path}` is listed twice"));
        } else if !defined.contains(path) {
            problems.push(format!(
                "{at}: `{path}` is no longer a pub fn of game/{krate}: remove its line"
            ));
        } else if !unreached.contains_key(path) {
            problems.push(format!(
                "{at}: `{path}` is reached by the game now: remove its line"
            ));
        }
    }
    for (path, place) in unreached {
        if !seen.contains(path) {
            problems.push(format!(
                "`{krate}::{path}` ({place}) is pub but reached by nothing but tests. Wire it \
                 into the client (game/client/src), or delete it, or add the line \
                 `{path} — <why it stays unreached>` to {exceptions}"
            ));
        }
    }
    problems
}

// ---------------------------------------------------------------------------------------------
// Tokens

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Ident,
    Punct,
    /// A string, char or number literal: its text is dropped.
    Lit,
    Lifetime,
}

#[derive(Clone, Debug)]
struct Tok {
    kind: Kind,
    text: String,
    line: u32,
}

impl Tok {
    fn is(&self, text: &str) -> bool {
        self.kind != Kind::Lit && self.text == text
    }
    fn ident(&self) -> Option<&str> {
        (self.kind == Kind::Ident).then_some(self.text.as_str())
    }
}

/// The source's tokens without its comments and with its literals emptied.
fn lex(src: &str) -> Vec<Tok> {
    let c: Vec<char> = src.chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let ident_start = |ch: char| ch.is_alphabetic() || ch == '_';
    let ident_char = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut toks = Vec::new();
    let (mut i, mut line) = (0usize, 1u32);
    let push = |toks: &mut Vec<Tok>, kind, text: String, line| toks.push(Tok { kind, text, line });
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() {
            i += 1;
        } else if ch == '/' && at(i + 1) == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            while i < c.len() {
                if c[i] == '/' && at(i + 1) == '*' {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && at(i + 1) == '/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    line += (c[i] == '\n') as u32;
                    i += 1;
                }
            }
        } else if (ch == 'r' || (ch == 'b' && at(i + 1) == 'r'))
            && matches!(at(i + 1 + (ch == 'b') as usize), '"' | '#')
            && {
                // A raw string, unless `r#ident`.
                let mut j = i + 1 + (ch == 'b') as usize;
                while at(j) == '#' {
                    j += 1;
                }
                at(j) == '"'
            }
        {
            let mut j = i + 1 + (ch == 'b') as usize;
            let mut hashes = 0;
            while at(j) == '#' {
                hashes += 1;
                j += 1;
            }
            j += 1;
            'raw: while j < c.len() {
                if c[j] == '"' && (1..=hashes).all(|h| at(j + h) == '#') {
                    j += 1 + hashes;
                    break 'raw;
                }
                line += (c[j] == '\n') as u32;
                j += 1;
            }
            push(&mut toks, Kind::Lit, String::new(), line);
            i = j;
        } else if ch == '"' || (ch == 'b' && at(i + 1) == '"') {
            let mut j = i + 1 + (ch == 'b') as usize;
            while j < c.len() && c[j] != '"' {
                if c[j] == '\\' {
                    j += 1;
                }
                line += (at(j) == '\n') as u32;
                j += 1;
            }
            push(&mut toks, Kind::Lit, String::new(), line);
            i = j + 1;
        } else if ch == '\'' || (ch == 'b' && at(i + 1) == '\'') {
            let j = i + (ch == 'b') as usize;
            if at(j + 1) == '\\' {
                let mut k = j + 2;
                while k < c.len() && c[k] != '\'' {
                    k += 1;
                }
                push(&mut toks, Kind::Lit, String::new(), line);
                i = k + 1;
            } else if at(j + 2) == '\'' {
                push(&mut toks, Kind::Lit, String::new(), line);
                i = j + 3;
            } else {
                let mut k = j + 1;
                while k < c.len() && ident_char(c[k]) {
                    k += 1;
                }
                push(&mut toks, Kind::Lifetime, c[j..k].iter().collect(), line);
                i = k;
            }
        } else if ident_start(ch) {
            let mut j = i;
            if ch == 'r' && at(i + 1) == '#' && ident_start(at(i + 2)) {
                j += 2;
            }
            let start = j;
            while j < c.len() && ident_char(c[j]) {
                j += 1;
            }
            push(&mut toks, Kind::Ident, c[start..j].iter().collect(), line);
            i = j;
        } else if ch.is_ascii_digit() {
            let mut j = i;
            while j < c.len() && (ident_char(c[j]) || (c[j] == '.' && at(j + 1).is_ascii_digit())) {
                j += 1;
            }
            push(&mut toks, Kind::Lit, String::new(), line);
            i = j;
        } else {
            let two: String = [ch, at(i + 1)].iter().collect();
            let text = if matches!(two.as_str(), "::" | "->" | "=>") {
                two
            } else {
                ch.to_string()
            };
            i += text.len();
            push(&mut toks, Kind::Punct, text, line);
        }
    }
    toks
}

/// The tokens without the items under `#[cfg(test)]` or `#[test]`, and the names of the
/// test-only module files they declare (`#[cfg(test)] mod tests;`). `None` if the whole file is
/// test-only (`#![cfg(test)]`).
fn without_tests(toks: Vec<Tok>) -> Option<(Vec<Tok>, Vec<String>)> {
    let attr_end = |from: usize| -> Option<usize> {
        // `from` is at `#`; returns the index past the attribute's `]`.
        let mut i = from + 1;
        if toks.get(i)?.is("!") {
            i += 1;
        }
        if !toks.get(i)?.is("[") {
            return None;
        }
        let mut depth = 0;
        while i < toks.len() {
            if toks[i].is("[") {
                depth += 1;
            } else if toks[i].is("]") {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            i += 1;
        }
        None
    };
    let words =
        |a: usize, b: usize| -> Vec<&str> { toks[a..b].iter().map(|t| t.text.as_str()).collect() };
    let is_test_attr = |a: usize, b: usize| {
        let w = words(a, b);
        w == ["#", "[", "cfg", "(", "test", ")", "]"] || w == ["#", "[", "test", "]"]
    };
    let mut kept = Vec::with_capacity(toks.len());
    let mut test_mods = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if toks[i].is("#") {
            if let Some(end) = attr_end(i) {
                if words(i, end) == ["#", "!", "[", "cfg", "(", "test", ")", "]"] {
                    return None;
                }
                if is_test_attr(i, end) {
                    // Skip further attributes, then the item: to its `;` or its closing `}`.
                    let mut j = end;
                    while toks.get(j).is_some_and(|t| t.is("#")) {
                        j = attr_end(j).unwrap_or(j + 1);
                    }
                    if toks.get(j).is_some_and(|t| t.is("mod"))
                        && toks.get(j + 2).is_some_and(|t| t.is(";"))
                    {
                        test_mods.push(toks[j + 1].text.clone());
                    }
                    let mut depth = 0i32;
                    while j < toks.len() {
                        let t = &toks[j];
                        j += 1;
                        if t.kind != Kind::Punct {
                            continue;
                        }
                        match t.text.as_str() {
                            "(" | "[" | "{" => depth += 1,
                            ")" | "]" => depth -= 1,
                            "}" => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            ";" if depth == 0 => break,
                            _ => {}
                        }
                    }
                    i = j;
                    continue;
                }
            }
        }
        kept.push(toks[i].clone());
        i += 1;
    }
    Some((kept, test_mods))
}

// ---------------------------------------------------------------------------------------------
// Files

/// One source file read: its module in `drawing` ("" for the crate root), its tokens, and
/// where its `use` items are.
struct Source {
    path: String,
    module: String,
    toks: Vec<Tok>,
    /// For each token, whether it is inside a `use` item.
    in_use: Vec<bool>,
    uses: Vec<UseItem>,
}

struct UseItem {
    public: bool,
    leaves: Vec<Leaf>,
}

#[derive(Debug)]
struct Leaf {
    path: Vec<String>,
    alias: Option<String>,
    glob: bool,
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "tests") {
                rs_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The non-test sources under `root/dir`.
fn scan_crate(root: &Path, dir: &str, is_drawing: bool) -> Vec<Source> {
    let mut files = Vec::new();
    rs_files(&root.join(dir), &mut files);
    let mut read = Vec::new();
    let mut test_files = HashSet::new();
    for file in &files {
        let src = std::fs::read_to_string(file).unwrap();
        let Some((toks, test_mods)) = without_tests(lex(&src)) else {
            continue;
        };
        let here = file.parent().unwrap();
        let name = file.file_stem().unwrap().to_string_lossy();
        let mod_dir = if matches!(&*name, "mod" | "lib" | "main") {
            here.to_path_buf()
        } else {
            here.join(&*name)
        };
        for m in test_mods {
            test_files.insert(mod_dir.join(format!("{m}.rs")));
            test_files.insert(mod_dir.join(&m).join("mod.rs"));
        }
        let rel = file
            .strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let module = if !is_drawing || name == "lib" {
            String::new()
        } else {
            name.to_string()
        };
        read.push((file.clone(), rel, module, toks));
    }
    read.into_iter()
        .filter(|(file, ..)| !test_files.contains(file))
        .map(|(_, path, module, toks)| {
            let (in_use, uses) = use_items(&toks);
            Source {
                path,
                module,
                toks,
                in_use,
                uses,
            }
        })
        .collect()
}

/// Item position: where a `use`, `impl`, `fn`… can start an item.
fn item_start(toks: &[Tok], i: usize) -> bool {
    i == 0
        || ["}", ";", "{", "]", "pub", ")", "unsafe"]
            .iter()
            .any(|p| toks[i - 1].is(p))
}

fn use_items(toks: &[Tok]) -> (Vec<bool>, Vec<UseItem>) {
    let mut in_use = vec![false; toks.len()];
    let mut uses = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if toks[i].is("use") && item_start(toks, i) {
            let public = i > 0 && toks[i - 1].is("pub");
            let mut leaves = Vec::new();
            let mut j = i + 1;
            use_tree(toks, &mut j, Vec::new(), &mut leaves);
            while j < toks.len() && !toks[j].is(";") {
                j += 1;
            }
            for flag in &mut in_use[i..=j.min(toks.len() - 1)] {
                *flag = true;
            }
            uses.push(UseItem { public, leaves });
            i = j;
        }
        i += 1;
    }
    (in_use, uses)
}

fn use_tree(toks: &[Tok], i: &mut usize, mut prefix: Vec<String>, out: &mut Vec<Leaf>) {
    if toks.get(*i).is_some_and(|t| t.is("::")) {
        *i += 1;
    }
    loop {
        let Some(t) = toks.get(*i) else { return };
        if t.is("{") {
            *i += 1;
            while toks.get(*i).is_some_and(|t| !t.is("}")) {
                use_tree(toks, i, prefix.clone(), out);
                if toks.get(*i).is_some_and(|t| t.is(",")) {
                    *i += 1;
                }
            }
            *i += 1;
            return;
        }
        if t.is("*") {
            *i += 1;
            out.push(Leaf {
                path: prefix,
                alias: None,
                glob: true,
            });
            return;
        }
        let Some(name) = t.ident() else { return };
        *i += 1;
        if name != "self" {
            prefix.push(name.to_string());
        }
        if toks.get(*i).is_some_and(|t| t.is("::")) {
            *i += 1;
            continue;
        }
        let mut alias = None;
        if toks.get(*i).is_some_and(|t| t.is("as")) {
            alias = toks.get(*i + 1).and_then(|t| t.ident()).map(str::to_string);
            *i += 2;
        }
        out.push(Leaf {
            path: prefix,
            alias,
            glob: false,
        });
        return;
    }
}

// ---------------------------------------------------------------------------------------------
// What drawing defines, and what names it

/// A `pub fn` of drawing: `module::name` or `module::Type::name`.
#[derive(Debug)]
struct Defined {
    module: String,
    ty: Option<String>,
    name: String,
    takes_self: bool,
    place: String,
}

impl Defined {
    fn path(&self) -> String {
        // A crate root's own (`lib.rs`) are named without a module: `MatchSound::on_events`.
        let module = match self.module.as_str() {
            "" => String::new(),
            m => format!("{m}::"),
        };
        match &self.ty {
            Some(ty) => format!("{module}{ty}::{}", self.name),
            None => format!("{module}{}", self.name),
        }
    }
}

#[derive(Clone, Debug)]
enum Scope {
    Impl {
        ty: Option<String>,
    },
    Fn(String),
    /// A trait, struct, enum or inline module, or a plain block.
    Other {
        holds_items: bool,
    },
}

#[derive(Clone)]
enum Header {
    Impl { ty: Option<String> },
    Fn(String),
    Item,
}

/// Walks a file's tokens, calling `each(index, enclosing scopes)` on every token, with the
/// scopes as they stand at it.
fn walk(toks: &[Tok], mut each: impl FnMut(usize, &[Scope])) {
    let mut scopes: Vec<Scope> = Vec::new();
    let mut pending: Option<(Header, i32)> = None;
    let mut depth = 0i32; // parens and brackets
    for i in 0..toks.len() {
        each(i, &scopes);
        let t = &toks[i];
        let next_ident = toks.get(i + 1).and_then(|t| t.ident());
        if t.kind == Kind::Ident {
            match t.text.as_str() {
                "impl" if item_start(toks, i) || toks[i - 1].is("default") => {
                    pending = Some((
                        Header::Impl {
                            ty: impl_type(toks, i),
                        },
                        depth,
                    ));
                }
                "fn" if next_ident.is_some() => {
                    pending = Some((Header::Fn(next_ident.unwrap().to_string()), depth));
                }
                "trait" | "struct" | "enum" | "mod"
                    if next_ident.is_some() && pending.is_none() =>
                {
                    pending = Some((Header::Item, depth));
                }
                _ => {}
            }
            continue;
        }
        if t.kind != Kind::Punct {
            continue;
        }
        match t.text.as_str() {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            ";" if pending.as_ref().is_some_and(|(_, d)| *d == depth) => pending = None,
            "{" => {
                let scope = match pending.take() {
                    Some((Header::Impl { ty }, d)) if d == depth => Scope::Impl { ty },
                    Some((Header::Fn(name), d)) if d == depth => Scope::Fn(name),
                    Some((Header::Item, d)) if d == depth => Scope::Other { holds_items: true },
                    other => {
                        pending = other;
                        Scope::Other { holds_items: false }
                    }
                };
                scopes.push(scope);
            }
            "}" => {
                scopes.pop();
            }
            _ => {}
        }
    }
}

/// The type of an inherent `impl` whose keyword is at `i`; `None` for `impl Trait for T`.
fn impl_type(toks: &[Tok], i: usize) -> Option<String> {
    let mut j = i + 1;
    let mut angle = 0;
    let mut ty = None;
    let mut after_generics = !toks.get(j).is_some_and(|t| t.is("<"));
    while let Some(t) = toks.get(j) {
        if t.is("{") || t.is(";") || (angle == 0 && t.is("where")) {
            break;
        }
        if t.is("<") {
            angle += 1;
        } else if t.is(">") {
            angle -= 1;
            if angle == 0 && !after_generics {
                after_generics = true;
            }
        } else if angle == 0 && t.is("for") && !toks.get(j + 1).is_some_and(|t| t.is("<")) {
            return None;
        } else if angle == 0 && after_generics && t.kind == Kind::Ident && !t.is("dyn") {
            ty = Some(t.text.clone());
        }
        j += 1;
    }
    ty
}

/// The `pub fn`s a drawing file defines outside traits, trait impls and function bodies.
fn defined_in(src: &Source) -> Vec<Defined> {
    let toks = &src.toks;
    let mut out = Vec::new();
    walk(toks, |i, scopes| {
        if !toks[i].is("fn") {
            return;
        }
        let Some(name) = toks.get(i + 1).and_then(|t| t.ident()) else {
            return;
        };
        // `pub`, then any of `const`, `async`, `unsafe`, `extern "C"`, then `fn`.
        let mut k = i;
        while k > 0
            && (["const", "async", "unsafe", "extern"]
                .iter()
                .any(|q| toks[k - 1].is(q))
                || toks[k - 1].kind == Kind::Lit)
        {
            k -= 1;
        }
        if k == 0 || !toks[k - 1].is("pub") {
            return;
        }
        let mut ty = None;
        for scope in scopes {
            match scope {
                Scope::Impl { ty: Some(t) } => ty = Some(t.clone()),
                Scope::Other { holds_items: true } => {}
                _ => return, // a trait impl, a trait, a fn body, a block
            }
        }
        // `self` in the first parameter.
        let mut j = i + 2;
        let mut angle = 0;
        while let Some(t) = toks.get(j) {
            if t.is("<") {
                angle += 1;
            } else if t.is(">") {
                angle -= 1;
            } else if angle == 0 && t.is("(") {
                break;
            }
            j += 1;
        }
        let mut takes_self = false;
        while let Some(t) = toks.get(j + 1) {
            if t.is(",") || t.is(")") || t.is(":") {
                break;
            }
            takes_self |= t.is("self");
            j += 1;
        }
        out.push(Defined {
            module: src.module.clone(),
            ty,
            name: name.to_string(),
            takes_self,
            place: format!("{}:{}", src.path, toks[i].line),
        });
    });
    out
}

/// Every name the given sources give to drawing's functions, outside tests and `use` lines.
#[derive(Default)]
struct Named {
    /// `(module, name)`: a free function named through its module or imported.
    free: HashSet<(String, String)>,
    /// `(Type, name)`: `Type::name` or `Self::name`.
    assoc: HashSet<(String, String)>,
    /// `.name(` on anything.
    called: HashSet<String>,
}

/// A file's `use` bindings into drawing: local module names, local item names, glob modules.
#[derive(Default)]
struct Bindings {
    modules: HashMap<String, String>,
    items: HashMap<String, (String, String)>,
    globs: Vec<String>,
}

/// A `use` path into drawing, made crate-relative: `drawing::eye::f` from outside,
/// `crate::eye::f` or `super::eye::f` inside (its files are all children of the root).
fn into_drawing<'a>(
    krate: &str,
    path: &'a [String],
    from_drawing: bool,
    modules: &HashSet<String>,
) -> Option<&'a [String]> {
    let first = path.first()?;
    if from_drawing {
        if first == "crate" || first == "super" {
            Some(&path[1..])
        } else if modules.contains(first) {
            Some(path)
        } else {
            None
        }
    } else if first == krate {
        Some(&path[1..])
    } else {
        None
    }
}

fn bindings(krate: &str, src: &Source, from_drawing: bool, modules: &HashSet<String>) -> Bindings {
    let mut b = Bindings::default();
    let bind = |b: &mut Bindings, path: &[String], leaf: &Leaf| match (path, leaf.glob) {
        ([m], true) if modules.contains(m) => b.globs.push(m.clone()),
        ([], true) => b.globs.push(String::new()),
        ([m], false) if modules.contains(m) => {
            b.modules
                .insert(leaf.alias.clone().unwrap_or_else(|| m.clone()), m.clone());
        }
        ([x], false) => {
            let local = leaf.alias.clone().unwrap_or_else(|| x.clone());
            b.items.insert(local, (String::new(), x.clone()));
        }
        ([m, x], false) if modules.contains(m) => {
            let local = leaf.alias.clone().unwrap_or_else(|| x.clone());
            b.items.insert(local, (m.clone(), x.clone()));
        }
        _ => {}
    };
    let leaves = || src.uses.iter().flat_map(|u| &u.leaves);
    for leaf in leaves() {
        if let Some(path) = into_drawing(krate, &leaf.path, from_drawing, modules) {
            bind(&mut b, path, leaf);
        }
    }
    // Then the paths from a module bound above: `use drawing::m;` … `use m::{f, g};`.
    for leaf in leaves() {
        if into_drawing(krate, &leaf.path, from_drawing, modules).is_some() {
            continue;
        }
        if let Some(m) = leaf
            .path
            .first()
            .and_then(|first| b.modules.get(first))
            .cloned()
        {
            let path: Vec<String> = std::iter::once(m)
                .chain(leaf.path[1..].iter().cloned())
                .collect();
            bind(&mut b, &path, leaf);
        }
    }
    b
}

fn record_names(
    krate: &str,
    src: &Source,
    from_drawing: bool,
    modules: &HashSet<String>,
    named: &mut Named,
) {
    let b = bindings(krate, src, from_drawing, modules);
    let toks = &src.toks;
    let is = |i: usize, s: &str| toks[i].is(s);
    walk(toks, |i, scopes| {
        let Some(name) = toks[i].ident() else { return };
        if src.in_use[i] || i == 0 {
            return;
        }
        // Inside drawing's own function of this name: `None` if it is not, else the type of
        // the `impl` it is in (`None` for a free function). Its own body naming it is no reach.
        let own: Option<Option<&str>> = if from_drawing {
            scopes
                .iter()
                .rposition(|s| matches!(s, Scope::Fn(f) if f == name))
                .map(|at| {
                    scopes[..at]
                        .iter()
                        .rev()
                        .find_map(|s| match s {
                            Scope::Impl { ty } => Some(ty.as_deref()),
                            _ => None,
                        })
                        .flatten()
                })
        } else {
            None
        };
        let prev = &toks[i - 1];
        let next = toks.get(i + 1);
        if prev.is(".") {
            if next.is_some_and(|t| t.is("(") || t.is("::")) {
                named.called.insert(name.to_string());
            }
            return;
        }
        if prev.is("::") {
            if i < 2 {
                return;
            }
            // The qualifier, past any turbofish: `Type::<T>::name`.
            let mut q = i - 2;
            if is(q, ">") {
                let mut angle = 0;
                while q > 0 {
                    if is(q, ">") {
                        angle += 1;
                    } else if is(q, "<") {
                        angle -= 1;
                        if angle == 0 {
                            break;
                        }
                    }
                    q -= 1;
                }
                if q < 2 || !is(q - 1, "::") {
                    return;
                }
                q -= 2;
            }
            let Some(qual) = toks[q].ident() else { return };
            let before_is = |s: &str| q >= 2 && is(q - 1, "::") && is(q - 2, s);
            let module = if qual == "Self" {
                let ty = scopes.iter().rev().find_map(|s| match s {
                    Scope::Impl { ty } => ty.clone(),
                    _ => None,
                });
                if let Some(ty) = ty {
                    if own != Some(Some(ty.as_str())) {
                        named.assoc.insert((ty, name.to_string()));
                    }
                }
                return;
            } else if qual.starts_with(char::is_uppercase) {
                if own != Some(Some(qual)) {
                    named.assoc.insert((qual.to_string(), name.to_string()));
                }
                return;
            } else if from_drawing {
                match qual {
                    "crate" | "super" => Some(String::new()),
                    _ if modules.contains(qual) => Some(qual.to_string()),
                    _ => b.modules.get(qual).cloned(),
                }
            } else if qual == krate && !(q >= 1 && is(q - 1, "::")) {
                Some(String::new())
            } else if before_is(krate) && modules.contains(qual) {
                Some(qual.to_string())
            } else if q >= 1 && is(q - 1, "::") {
                None
            } else {
                b.modules.get(qual).cloned()
            };
            if let Some(m) = module {
                if !(own == Some(None) && m == src.module) {
                    named.free.insert((m, name.to_string()));
                }
            }
            return;
        }
        // Unqualified: not a binding, a field or a definition of the same name.
        if next.is_some_and(|t| t.is(":"))
            || [
                "fn", "let", "mut", "struct", "enum", "mod", "trait", "type", "const", "static",
                "ref",
            ]
            .iter()
            .any(|k| prev.is(k))
        {
            return;
        }
        if own == Some(None) {
            return;
        }
        if from_drawing {
            named.free.insert((src.module.clone(), name.to_string()));
        }
        if let Some((m, x)) = b.items.get(name) {
            named.free.insert((m.clone(), x.clone()));
        }
        for g in &b.globs {
            named.free.insert((g.clone(), name.to_string()));
        }
    });
}

/// `pub use` re-exports inside drawing: `(re-exporting module, local name)` →
/// `(defining module, name)`.
fn reexports(
    krate: &str,
    drawing: &[Source],
    modules: &HashSet<String>,
) -> HashMap<(String, String), (String, String)> {
    let mut out = HashMap::new();
    for src in drawing {
        let root = src.module.is_empty();
        for item in src.uses.iter().filter(|u| u.public) {
            for leaf in item.leaves.iter().filter(|l| !l.glob) {
                // In lib.rs a bare `m::f` is crate-relative too.
                let path = if root && leaf.path.first().is_some_and(|m| modules.contains(m)) {
                    Some(&leaf.path[..])
                } else {
                    into_drawing(krate, &leaf.path, true, modules)
                };
                if let Some([m, x]) = path {
                    let local = leaf.alias.clone().unwrap_or_else(|| x.clone());
                    out.insert((src.module.clone(), local), (m.clone(), x.clone()));
                }
            }
        }
    }
    out
}

fn defined(drawing: &[Source]) -> HashSet<String> {
    drawing
        .iter()
        .flat_map(defined_in)
        .map(|d| d.path())
        .collect()
}

/// The unreached `pub fn`s of drawing: path → where it is defined.
fn unreached(krate: &str, drawing: &[Source], consumers: &[Source]) -> BTreeMap<String, String> {
    let modules: HashSet<String> = drawing
        .iter()
        .map(|s| s.module.clone())
        .filter(|m| !m.is_empty())
        .collect();
    let mut named = Named::default();
    for src in drawing {
        record_names(krate, src, true, &modules, &mut named);
    }
    for src in consumers {
        record_names(krate, src, false, &modules, &mut named);
    }
    // A re-exported name reaches what it re-exports.
    let reexported = reexports(krate, drawing, &modules);
    let mut more = BTreeSet::new();
    for (alias, target) in &reexported {
        if named.free.contains(alias) {
            more.insert(target.clone());
        }
    }
    named.free.extend(more);
    let mut out = BTreeMap::new();
    for d in drawing.iter().flat_map(defined_in) {
        let reached = match &d.ty {
            None => named.free.contains(&(d.module.clone(), d.name.clone())),
            Some(ty) => {
                named.assoc.contains(&(ty.clone(), d.name.clone()))
                    || (d.takes_self && named.called.contains(&d.name))
            }
        };
        if !reached {
            out.insert(d.path(), d.place.clone());
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The reading itself, on small sources

#[cfg(test)]
mod reading {
    use super::*;

    fn src(path: &str, module: &str, text: &str) -> Source {
        let (toks, _) = without_tests(lex(text)).unwrap();
        let (in_use, uses) = use_items(&toks);
        Source {
            path: path.into(),
            module: module.into(),
            toks,
            in_use,
            uses,
        }
    }

    fn unreached_of(drawing: &[(&str, &str)], client: &str) -> Vec<String> {
        let drawing: Vec<Source> = drawing.iter().map(|(m, t)| src(m, m, t)).collect();
        unreached("drawing", &drawing, &[src("client", "", client)])
            .into_keys()
            .collect()
    }

    #[test]
    fn a_fn_named_only_by_tests_comments_and_strings_is_unreached() {
        let eye = r#"
            pub fn yaw_pitch() {}
            pub fn inside_body() {}
            pub(crate) fn private() {}
            #[cfg(test)]
            mod tests { use super::*; #[test] fn t() { yaw_pitch(); inside_body(); } }
        "#;
        let client = r##"
            // eye::yaw_pitch() in a comment
            /// eye::inside_body() in a doc comment
            /* drawing::eye::yaw_pitch() /* nested */ */
            fn main() { let s = "drawing::eye::yaw_pitch()"; let r = r#"eye::inside_body"#; let c = '{'; }
        "##;
        assert_eq!(
            unreached_of(&[("eye", eye)], client),
            ["eye::inside_body", "eye::yaw_pitch"]
        );
    }

    #[test]
    fn free_fns_are_reached_through_paths_imports_aliases_and_globs() {
        let eye =
            "pub fn a() {} pub fn b() {} pub fn c() {} pub fn d() {} pub fn e() {} pub fn f() {}";
        let other = "pub fn a() {}";
        let client = r#"
            use drawing::eye::{self as look, b, c as see};
            fn main() { drawing::eye::a(); b(); see(); look::d(); other::a(); }
            mod inner { use drawing::eye::*; fn g() { e(); } }
        "#;
        // `other::a` is the client's own `other`, not drawing's.
        assert_eq!(
            unreached_of(&[("eye", eye), ("other", other)], client),
            ["eye::f", "other::a"]
        );
    }

    #[test]
    fn methods_are_reached_by_calls_and_paths_but_not_by_their_own_body() {
        let lamps = r#"
            pub struct Lamps;
            impl Lamps {
                pub fn new() -> Self { Self::build() }
                pub fn build() -> Self { Lamps }
                pub fn recache(&mut self) { Self::recache(self) }
                pub fn lit(&self) -> bool { true }
                pub fn unused_assoc() {}
            }
            impl Default for Lamps { fn default() -> Self { Lamps } }
            impl std::fmt::Display for Lamps { pub fn fmt(&self) {} }
        "#;
        let client = "fn main() { let l = drawing::lamps::Lamps::new(); l.lit(); }";
        assert_eq!(
            unreached_of(&[("lamps", lamps)], client),
            ["lamps::Lamps::recache", "lamps::Lamps::unused_assoc"]
        );
    }

    #[test]
    fn fns_in_bodies_traits_and_returning_impl_are_read_right() {
        let m = r#"
            pub fn iter() -> impl Iterator<Item = u8> { pub fn inner() {} [1u8].into_iter() }
            pub fn after() {}
            pub trait T { fn t(&self); }
        "#;
        assert_eq!(
            unreached_of(&[("m", m)], "fn main() { drawing::m::iter(); }"),
            ["m::after"]
        );
    }

    #[test]
    fn a_pub_use_re_export_reaches_through_its_new_name_only() {
        let panes = "pub use crate::ports::{lit_key as key}; pub use crate::ports::unlit;";
        let ports = "pub fn lit_key() {} pub fn unlit() {}";
        let client = "fn main() { drawing::panes::key(); }";
        assert_eq!(
            unreached_of(&[("panes", panes), ("ports", ports)], client),
            ["ports::unlit"]
        );
    }

    #[test]
    fn the_list_is_held_to_the_code_both_ways() {
        let unreached: BTreeMap<String, String> = [("eye::a", "x.rs:1"), ("eye::b", "x.rs:2")]
            .map(|(a, b)| (a.into(), b.into()))
            .into();
        let defined: HashSet<String> = ["eye::a", "eye::b", "eye::c"].map(String::from).into();
        let listed =
            "# heading\neye::a — a reason\neye::c — now reached\neye::gone — deleted\nbad line\n";
        let problems = held_to_list(&DRAWING, &unreached, &defined, listed);
        assert_eq!(problems.len(), 4, "{problems:#?}");
        assert!(problems[0].contains("eye::c") && problems[0].contains("remove its line"));
        assert!(problems[1].contains("eye::gone") && problems[1].contains("no longer"));
        assert!(problems[2].contains("bad line"));
        assert!(problems[3].contains("drawing::eye::b") && problems[3].contains("Wire it"));
    }
}
