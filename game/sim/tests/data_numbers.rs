//! Every number written in `data/`, read as the sim's JSON reader reads one (Rust's
//! correctly rounded `parse::<f64>`, as .NET's `double.Parse` since Core 3.0), is the same
//! double the C# sim reads (DataNumbersTests.cs): a file a line — its path, how many numbers
//! it writes and a SHA-256 of their bits in the order written — held to
//! `tests/golden/data_numbers.txt`. And every file of the data is JSON the reader takes,
//! each number of it the double that table hashed.

mod common;

use std::path::Path;

use sim::data::{Json, JsonKind, JsonValue};

/// Every `.json` file under a folder, by its path from there with '/' between names.
fn json_files(root: &Path, under: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(under).expect("a data folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            json_files(root, &path, found);
        } else if path.extension().is_some_and(|e| e == "json") {
            let relative = path.strip_prefix(root).expect("under the root");
            let names: Vec<String> = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            found.push(names.join("/"));
        }
    }
}

/// The matches of C#'s `-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?`, left to right: a run of
/// digits inside a name is read too, and does no harm.
fn numbers_in(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let digits_from = |mut at: usize| {
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        at
    };
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let from = at;
        let start = if bytes[at] == b'-' && at + 1 < bytes.len() && bytes[at + 1].is_ascii_digit() {
            at + 1
        } else if bytes[at].is_ascii_digit() {
            at
        } else {
            at += 1;
            continue;
        };

        let mut end = digits_from(start);
        if end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
            end = digits_from(end + 1);
        }

        if end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
            let mut exponent = end + 1;
            if exponent < bytes.len() && (bytes[exponent] == b'+' || bytes[exponent] == b'-') {
                exponent += 1;
            }
            if exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
                end = digits_from(exponent);
            }
        }

        found.push(&text[from..end]);
        at = end;
    }

    found
}

/// The table (C#'s `DataNumbersTests.Told`).
fn told(root: &Path) -> String {
    let mut files = Vec::new();
    json_files(root, root, &mut files);
    // C# sorts ordinally by UTF-16 units; the data's paths are ASCII, where that is bytes.
    files.sort();
    let mut told = String::new();
    for file in &files {
        let text = std::fs::read_to_string(root.join(file)).expect("a data file");
        let numbers = numbers_in(&text);
        let mut bits = Vec::with_capacity(numbers.len() * 8);
        for number in &numbers {
            let read: f64 = number.parse().expect("a number");
            bits.extend_from_slice(&read.to_bits().to_le_bytes());
        }

        told.push_str(&format!("{file} {} ", numbers.len()));
        for part in common::sha256(&bits) {
            told.push_str(&format!("{part:02x}"));
        }
        told.push('\n');
    }

    told
}

#[test]
fn every_number_of_the_data_is_read_the_same_on_every_runtime() {
    let text = told(&common::data_root());
    assert!(text.split('\n').count() > 40, "the data's files");
    common::check_golden("data_numbers", &text);
}

/// Every number of a value, depth first.
fn walk(value: &JsonValue, found: &mut Vec<(f64, String)>) {
    match value.kind {
        JsonKind::Number => found.push((value.number, value.text.clone())),
        JsonKind::Array => value.items.iter().for_each(|item| walk(item, found)),
        JsonKind::Object => value.fields.values().for_each(|field| walk(field, found)),
        _ => {}
    }
}

#[test]
fn every_data_file_is_json_the_reader_takes() {
    let root = common::data_root();
    let mut files = Vec::new();
    json_files(&root, &root, &mut files);
    assert!(files.len() > 40);
    for file in &files {
        let text = std::fs::read_to_string(root.join(file)).expect("a data file");
        let value = Json::parse(&text).unwrap_or_else(|error| panic!("{file}: {error}"));
        let mut numbers = Vec::new();
        walk(&value, &mut numbers);
        for (number, written) in numbers {
            let parsed: f64 = written.parse().expect("a number");
            assert_eq!(number.to_bits(), parsed.to_bits(), "{file}: {written}");
        }
    }
}

#[test]
fn numbers_are_found_as_the_pattern_finds_them() {
    assert_eq!(
        numbers_in("{\"a1\": [-1.5e-3, 2E+7, 3., -x, 4e, 0.25, 7-8]}"),
        vec!["1", "-1.5e-3", "2E+7", "3", "4", "0.25", "7", "-8"]
    );
}

#[test]
fn sha256_is_fips_180s() {
    let hex = |digest: [u8; 32]| {
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    assert_eq!(
        hex(common::sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        hex(common::sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hex(common::sha256(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
        )),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}
