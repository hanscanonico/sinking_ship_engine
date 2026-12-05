//! The sim's JSON reader (`Data/Json.cs`): the whole of the grammar, no more, with nothing
//! from a crate. A text that is not JSON, or an object naming a field twice, is a
//! `DataError` saying where.
//!
//! C# walks the text's UTF-16 units; this walks its UTF-8 bytes, which comes to the same
//! values and the same refusals (every character the grammar names is ASCII), and counts a
//! refusal's column in UTF-16 units, as C# does.

use crate::data::data_exception::DataError;
use crate::data::json_value::{JsonKind, JsonValue};

/// The JSON reader (C# `Json`).
pub struct Json;

const DEEPEST_NESTING: i32 = 64;

impl Json {
    pub fn parse(text: &str) -> Result<JsonValue, DataError> {
        let mut reader = Reader {
            text,
            bytes: text.as_bytes(),
            at: 0,
        };
        let value = reader.read_value(0)?;
        reader.skip_space();
        if reader.at != reader.bytes.len() {
            return Err(reader.bad(reader.at, "something after the value"));
        }

        Ok(value)
    }
}

struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn read_value(&mut self, depth: i32) -> Result<JsonValue, DataError> {
        if depth > DEEPEST_NESTING {
            return Err(self.bad(self.at, "nested too deep"));
        }

        self.skip_space();
        if self.at >= self.bytes.len() {
            return Err(self.bad(self.at, "the text ends where a value should be"));
        }

        let first = self.bytes[self.at];
        if first == b'{' {
            return self.read_object(depth);
        }

        if first == b'[' {
            return self.read_array(depth);
        }

        if first == b'"' {
            return Ok(JsonValue::from_string(self.read_string()?));
        }

        if first == b'-' || first.is_ascii_digit() {
            return self.read_number();
        }

        if self.takes("true") {
            return Ok(JsonValue::from_bool(true));
        }

        if self.takes("false") {
            return Ok(JsonValue::from_bool(false));
        }

        if self.takes("null") {
            return Ok(JsonValue::of_kind(JsonKind::Null));
        }

        let first = self.text[self.at..].chars().next().unwrap_or(' ');
        Err(self.bad(self.at, &format!("no value starts with '{first}'")))
    }

    fn read_object(&mut self, depth: i32) -> Result<JsonValue, DataError> {
        let mut value = JsonValue::of_kind(JsonKind::Object);
        self.at += 1;
        self.skip_space();
        if self.at < self.bytes.len() && self.bytes[self.at] == b'}' {
            self.at += 1;
            return Ok(value);
        }

        loop {
            self.skip_space();
            if self.at >= self.bytes.len() || self.bytes[self.at] != b'"' {
                return Err(self.bad(self.at, "a field's name should be here"));
            }

            let name_at = self.at;
            let name = self.read_string()?;
            self.skip_space();
            if self.at >= self.bytes.len() || self.bytes[self.at] != b':' {
                return Err(self.bad(self.at, &format!("a ':' should follow the name {name}")));
            }

            self.at += 1;
            if value.fields.contains_key(&name) {
                return Err(self.bad(name_at, &format!("the field {name} is given twice")));
            }

            let field = self.read_value(depth + 1)?;
            value.fields.insert(name, field);
            self.skip_space();
            if self.at < self.bytes.len() && self.bytes[self.at] == b',' {
                self.at += 1;
                continue;
            }

            if self.at < self.bytes.len() && self.bytes[self.at] == b'}' {
                self.at += 1;
                return Ok(value);
            }

            return Err(self.bad(self.at, "a ',' or a '}' should be here"));
        }
    }

    fn read_array(&mut self, depth: i32) -> Result<JsonValue, DataError> {
        let mut value = JsonValue::of_kind(JsonKind::Array);
        self.at += 1;
        self.skip_space();
        if self.at < self.bytes.len() && self.bytes[self.at] == b']' {
            self.at += 1;
            return Ok(value);
        }

        loop {
            let item = self.read_value(depth + 1)?;
            value.items.push(item);
            self.skip_space();
            if self.at < self.bytes.len() && self.bytes[self.at] == b',' {
                self.at += 1;
                continue;
            }

            if self.at < self.bytes.len() && self.bytes[self.at] == b']' {
                self.at += 1;
                return Ok(value);
            }

            return Err(self.bad(self.at, "a ',' or a ']' should be here"));
        }
    }

    fn read_string(&mut self) -> Result<String, DataError> {
        let mut read = String::new();
        // The UTF-16 units of \u escapes not yet joined: a surrogate pair written as two
        // escapes is one character, as C#'s string holds it.
        let mut escaped_units: Vec<u16> = Vec::new();
        self.at += 1;
        loop {
            // A run of plain characters, copied whole.
            let from = self.at;
            while self.at < self.bytes.len() {
                let next = self.bytes[self.at];
                if next == b'"' || next == b'\\' || next < b' ' {
                    break;
                }

                self.at += 1;
            }

            if self.at > from {
                flush(&mut read, &mut escaped_units);
                read.push_str(&self.text[from..self.at]);
            }

            if self.at >= self.bytes.len() {
                return Err(self.bad(self.at, "the text ends inside a string"));
            }

            let next = self.bytes[self.at];
            self.at += 1;
            if next == b'"' {
                flush(&mut read, &mut escaped_units);
                return Ok(read);
            }

            if next < b' ' {
                return Err(self.bad(self.at - 1, "a control character inside a string"));
            }

            // A backslash.
            if self.at >= self.bytes.len() {
                return Err(self.bad(self.at, "the text ends inside a string"));
            }

            let escaped = self.bytes[self.at];
            self.at += 1;
            let plain = match escaped {
                b'"' => '"',
                b'\\' => '\\',
                b'/' => '/',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => {
                    let unit = self.read_hex()?;
                    escaped_units.push(unit);
                    continue;
                }
                _ => {
                    let at = self.at - 1;
                    let written = self.text[at..].chars().next().unwrap_or(' ');
                    return Err(self.bad(at, &format!("no escape is written \\{written}")));
                }
            };

            flush(&mut read, &mut escaped_units);
            read.push(plain);
        }
    }

    fn read_hex(&mut self) -> Result<u16, DataError> {
        // Four UTF-16 units left, as C# counts them.
        let left: usize = self.text[self.at..]
            .chars()
            .take(4)
            .map(char::len_utf16)
            .sum();
        if left < 4 {
            return Err(self.bad(self.at, "the text ends inside a \\u escape"));
        }

        let mut code: u16 = 0;
        for _ in 0..4 {
            let next = self.bytes[self.at];
            self.at += 1;
            let value = match next {
                b'0'..=b'9' => next - b'0',
                b'a'..=b'f' => next - b'a' + 10,
                b'A'..=b'F' => next - b'A' + 10,
                _ => return Err(self.bad(self.at - 1, "a \\u escape takes four hex digits")),
            };
            code = (code * 16) + value as u16;
        }

        Ok(code)
    }

    fn read_number(&mut self) -> Result<JsonValue, DataError> {
        let from = self.at;
        if self.bytes[self.at] == b'-' {
            self.at += 1;
        }

        let whole = self.skip_digits();
        if whole == 0 || (whole > 1 && self.bytes[self.at - whole] == b'0') {
            return Err(self.bad(from, "not a number"));
        }

        if self.at < self.bytes.len() && self.bytes[self.at] == b'.' {
            self.at += 1;
            if self.skip_digits() == 0 {
                return Err(self.bad(from, "not a number"));
            }
        }

        if self.at < self.bytes.len()
            && (self.bytes[self.at] == b'e' || self.bytes[self.at] == b'E')
        {
            self.at += 1;
            if self.at < self.bytes.len()
                && (self.bytes[self.at] == b'+' || self.bytes[self.at] == b'-')
            {
                self.at += 1;
            }

            if self.skip_digits() == 0 {
                return Err(self.bad(from, "not a number"));
            }
        }

        // Rust's parse rounds a decimal to the nearest double, as .NET's does since Core 3.0
        // (tests/golden/data_numbers.txt holds every number of the data to it).
        let written = &self.text[from..self.at];
        let number: f64 = written
            .parse()
            .map_err(|_| self.bad(from, "not a number"))?;
        Ok(JsonValue::from_number(number, written))
    }

    fn skip_digits(&mut self) -> usize {
        let from = self.at;
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_digit() {
            self.at += 1;
        }

        self.at - from
    }

    fn takes(&mut self, word: &str) -> bool {
        if !self.bytes[self.at..].starts_with(word.as_bytes()) {
            return false;
        }

        self.at += word.len();
        true
    }

    fn skip_space(&mut self) {
        while self.at < self.bytes.len() {
            let next = self.bytes[self.at];
            if next != b' ' && next != b'\n' && next != b'\r' && next != b'\t' {
                return;
            }

            self.at += 1;
        }
    }

    /// A refusal, with its line and column (counted in UTF-16 units, as C# counts them).
    fn bad(&self, at: usize, what: &str) -> DataError {
        let mut line = 1;
        let mut column = 1;
        let upto = at.min(self.bytes.len());
        for next in self.text[..upto].chars() {
            if next == '\n' {
                line += 1;
                column = 1;
            } else {
                column += next.len_utf16();
            }
        }

        DataError::new(format!("json: line {line}, column {column}: {what}"))
    }
}

/// Joins the escaped UTF-16 units read so far into the string; a surrogate without its
/// pair, which a Rust string cannot hold, becomes U+FFFD.
fn flush(read: &mut String, units: &mut Vec<u16>) {
    if units.is_empty() {
        return;
    }

    read.extend(
        char::decode_utf16(units.drain(..)).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)),
    );
}

#[cfg(test)]
mod tests {
    use super::Json;
    use crate::data::json_value::JsonKind;

    #[test]
    fn every_kind_of_value_is_read() {
        let value = Json::parse(
            " { \"a\" : [1, -2.5, 1e-06, 2E+3, 0], \"b\": \"x\\n\\u00e9\\\"\\\\\", \"c\": true,\r\n\t\"d\": false, \"e\": null, \"f\": {}, \"g\": [], \"h\": 9223372036854775807 } ",
        )
        .unwrap();
        assert_eq!(value.kind, JsonKind::Object);
        assert_eq!(
            value.names().collect::<Vec<_>>(),
            vec!["a", "b", "c", "d", "e", "f", "g", "h"]
        );
        let numbers = value.field("a").unwrap();
        assert_eq!(numbers.items.len(), 5);
        assert_eq!(numbers.items[0].number, 1.0);
        assert_eq!(numbers.items[1].number, -2.5);
        assert_eq!(numbers.items[2].number, 0.000001);
        assert_eq!(numbers.items[3].number, 2000.0);
        assert_eq!(value.field("b").unwrap().text, "x\n\u{e9}\"\\");
        assert!(value.field("c").unwrap().flag);
        assert!(!value.field("d").unwrap().flag);
        assert!(value.field("e").unwrap().is_null());
        assert_eq!(value.field("f").unwrap().kind, JsonKind::Object);
        assert_eq!(value.field("g").unwrap().kind, JsonKind::Array);
        assert_eq!(value.field("h").unwrap().text, "9223372036854775807");
        assert!(value.field("nowhere").is_none());
    }

    #[test]
    fn a_number_reads_to_the_nearest_double() {
        assert_eq!(Json::parse("0.1").unwrap().number, 0.1);
        assert_eq!(Json::parse("-11.375").unwrap().number, -11.375);
        assert_eq!(Json::parse("101325.0").unwrap().number, 101325.0);
        assert_eq!(
            Json::parse("2064.970766002494").unwrap().number,
            2064.970766002494
        );
        assert_eq!(
            Json::parse("-1.4897361723273647e-05").unwrap().number,
            -1.4897361723273647e-05
        );
        assert_eq!(Json::parse("1e400").unwrap().number, f64::INFINITY);
        assert_eq!(
            Json::parse("-0").unwrap().number.to_bits(),
            (-0.0f64).to_bits()
        );
    }

    #[test]
    fn what_is_not_json_is_refused() {
        for text in [
            "",
            "{",
            "[1,]",
            "{\"a\" 1}",
            "{\"a\": 1,}",
            "01",
            "1.",
            "-",
            "tru",
            "\"open",
            "[1] 2",
            "{'a': 1}",
            "{\"a\": 1, \"a\": 2}",
            "\"\\x\"",
            "nan",
            "1e",
            "\"a\u{1}\"",
            "\"\\u12\"",
            "\"\\u12G4\"",
        ] {
            assert!(Json::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_refusal_says_where() {
        assert_eq!(
            Json::parse("{\n  \"a\": 1,\n  \"a\": 2}")
                .unwrap_err()
                .message,
            "json: line 3, column 3: the field a is given twice"
        );
        assert_eq!(
            Json::parse("[1] 2").unwrap_err().message,
            "json: line 1, column 5: something after the value"
        );
        assert_eq!(
            Json::parse("[\"é😀\", x]").unwrap_err().message,
            "json: line 1, column 9: no value starts with 'x'"
        );
        assert_eq!(
            Json::parse("\"\\q\"").unwrap_err().message,
            "json: line 1, column 3: no escape is written \\q"
        );
        let deep = "[".repeat(66);
        assert_eq!(
            Json::parse(&deep).unwrap_err().message,
            "json: line 1, column 66: nested too deep"
        );
    }

    #[test]
    fn escapes_join_surrogate_pairs() {
        assert_eq!(Json::parse("\"\\ud83d\\ude00\"").unwrap().text, "😀");
        assert_eq!(Json::parse("\"a\\u00e9\\u20ACb\"").unwrap().text, "aé€b");
        assert_eq!(Json::parse("\"\\ud83d!\"").unwrap().text, "\u{FFFD}!");
    }
}
