//! A little-endian byte buffer written field by field, and read back the same way
//! (`ByteCursor.cs`): whole numbers, a string, a value or a run of bytes. Reading past the
//! end, or a field that does not decode, turns `ok` off and answers a zero value, so a
//! reader checks `ok` once at the end and refuses the whole buffer — the shape of every
//! file the match writes (InputLog, ReplayFile).
//!
//! The Godot game writes a value as its engine's var_to_bytes does, any Variant; the sim
//! writes the three kinds a match's choices hold — a bool, a whole number, a string — each
//! its kind's number and then the value, and reads no other. No file crosses between the
//! two games (MatchConfig.DataHash), so the bytes need not be Godot's.

/// The kinds of value `put_var` writes, by the number that announces each.
const KIND_BOOL: i32 = 1;
const KIND_INT: i32 = 2;
const KIND_STRING: i32 = 4;

/// A value `put_var` writes and `variant` reads: C# writes a `bool`, an `int` or a `long`
/// (both as a whole number of 64 bits) or a `string`, and reads a whole number back as a `long`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Variant {
    Bool(bool),
    Int(i64),
    String(String),
}

impl From<bool> for Variant {
    fn from(flag: bool) -> Self {
        Variant::Bool(flag)
    }
}

impl From<i32> for Variant {
    fn from(whole: i32) -> Self {
        Variant::Int(whole as i64)
    }
}

impl From<i64> for Variant {
    fn from(wide: i64) -> Self {
        Variant::Int(wide)
    }
}

impl From<&str> for Variant {
    fn from(text: &str) -> Self {
        Variant::String(text.to_string())
    }
}

impl From<String> for Variant {
    fn from(text: String) -> Self {
        Variant::String(text)
    }
}

/// A byte buffer written and read field by field (C# `ByteCursor`).
#[derive(Clone, Debug)]
pub struct ByteCursor {
    pub ok: bool,
    bytes: Vec<u8>,
    at: usize,
}

impl Default for ByteCursor {
    fn default() -> Self {
        ByteCursor::new()
    }
}

impl ByteCursor {
    /// An empty cursor, to write.
    pub fn new() -> Self {
        ByteCursor {
            ok: true,
            bytes: Vec::new(),
            at: 0,
        }
    }

    /// A cursor over bytes, to read (C#'s `new ByteCursor(bytes)`).
    pub fn from_bytes(bytes: &[u8]) -> Self {
        ByteCursor {
            ok: true,
            bytes: bytes.to_vec(),
            at: 0,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.bytes.clone()
    }

    /// Whether every byte has been read.
    pub fn at_end(&self) -> bool {
        self.at == self.bytes.len()
    }

    pub fn put_s32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub fn put_s64(&mut self, value: i64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// The string's UTF-8 bytes, their length first.
    pub fn put_string(&mut self, value: &str) {
        self.put_bytes(value.as_bytes());
    }

    /// A length, then that many bytes.
    pub fn put_bytes(&mut self, value: &[u8]) {
        self.put_s32(value.len() as i32);
        self.bytes.extend_from_slice(value);
    }

    /// A value — a bool, a whole number or a string — as its kind and itself, its length first.
    pub fn put_var(&mut self, value: &Variant) {
        let mut inner = ByteCursor::new();
        match value {
            Variant::Bool(flag) => {
                inner.put_s32(KIND_BOOL);
                inner.put_s32(if *flag { 1 } else { 0 });
            }
            Variant::Int(whole) => {
                inner.put_s32(KIND_INT);
                inner.put_s64(*whole);
            }
            Variant::String(text) => {
                inner.put_s32(KIND_STRING);
                inner.put_string(text);
            }
        }

        self.put_bytes(&inner.bytes);
    }

    pub fn s32(&mut self) -> i32 {
        if !self.take(4) {
            return 0;
        }

        let from = self.at - 4;
        i32::from_le_bytes(self.bytes[from..self.at].try_into().expect("four bytes"))
    }

    pub fn s64(&mut self) -> i64 {
        if !self.take(8) {
            return 0;
        }

        let from = self.at - 8;
        i64::from_le_bytes(self.bytes[from..self.at].try_into().expect("eight bytes"))
    }

    /// The next length-prefixed string; bytes that are not UTF-8 read as U+FFFD, as .NET's
    /// decoder reads them.
    pub fn string(&mut self) -> String {
        let encoded = self.bytes_next();
        if self.ok {
            String::from_utf8_lossy(&encoded).into_owned()
        } else {
            String::new()
        }
    }

    /// The next length-prefixed run of bytes.
    pub fn bytes_next(&mut self) -> Vec<u8> {
        let count = self.s32();
        if !self.ok || count < 0 || !self.take(count as usize) {
            self.ok = false;
            return Vec::new();
        }

        self.bytes[self.at - count as usize..self.at].to_vec()
    }

    /// The next length-prefixed value — a bool, a long or a string; `None`, and not `ok`,
    /// when it does not decode.
    pub fn variant(&mut self) -> Option<Variant> {
        let encoded = self.bytes_next();
        if !self.ok {
            return None;
        }

        let mut inner = ByteCursor::from_bytes(&encoded);
        let decoded = match inner.s32() {
            KIND_BOOL => Some(Variant::Bool(inner.s32() != 0)),
            KIND_INT => Some(Variant::Int(inner.s64())),
            KIND_STRING => Some(Variant::String(inner.string())),
            _ => None,
        };

        if decoded.is_none() || !inner.ok || !inner.at_end() {
            self.ok = false;
            return None;
        }

        decoded
    }

    /// Exactly so many raw bytes.
    pub fn raw(&mut self, count: i32) -> Vec<u8> {
        if count < 0 || !self.take(count as usize) {
            self.ok = false;
            return Vec::new();
        }

        self.bytes[self.at - count as usize..self.at].to_vec()
    }

    fn take(&mut self, count: usize) -> bool {
        if !self.ok || self.at as u64 + count as u64 > self.bytes.len() as u64 {
            self.ok = false;
            return false;
        }

        self.at += count;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{ByteCursor, Variant};

    #[test]
    fn what_is_written_reads_back() {
        let mut written = ByteCursor::new();
        written.put_s32(-7);
        written.put_s64(i64::MIN + 3);
        written.put_string("é€😀x");
        written.put_bytes(&[1, 2, 3]);
        written.put_var(&Variant::from(true));
        written.put_var(&Variant::from(42));
        written.put_var(&Variant::from(-5_000_000_000i64));
        written.put_var(&Variant::from("titanic"));
        let bytes = written.bytes();

        let mut read = ByteCursor::from_bytes(&bytes);
        assert_eq!(read.s32(), -7);
        assert_eq!(read.s64(), i64::MIN + 3);
        assert_eq!(read.string(), "é€😀x");
        assert_eq!(read.bytes_next(), vec![1, 2, 3]);
        assert_eq!(read.variant(), Some(Variant::Bool(true)));
        assert_eq!(read.variant(), Some(Variant::Int(42)));
        assert_eq!(read.variant(), Some(Variant::Int(-5_000_000_000)));
        assert_eq!(read.variant(), Some(Variant::String("titanic".to_string())));
        assert!(read.ok);
        assert!(read.at_end());
    }

    #[test]
    fn the_bytes_are_little_endian_and_length_first() {
        let mut written = ByteCursor::new();
        written.put_s32(0x01020304);
        written.put_var(&Variant::from(false));
        assert_eq!(
            written.bytes(),
            vec![4, 3, 2, 1, 8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn reading_past_the_end_turns_ok_off_for_good() {
        let mut read = ByteCursor::from_bytes(&[1, 0, 0]);
        assert_eq!(read.s32(), 0);
        assert!(!read.ok);
        assert_eq!(read.raw(0), Vec::<u8>::new());
        assert!(!read.ok);

        let mut negative = ByteCursor::from_bytes(&[0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(negative.bytes_next(), Vec::<u8>::new());
        assert!(!negative.ok);

        let mut short = ByteCursor::from_bytes(&[1, 2]);
        assert_eq!(short.raw(-1), Vec::<u8>::new());
        assert!(!short.ok);

        let mut exact = ByteCursor::from_bytes(&[1, 2]);
        assert_eq!(exact.raw(2), vec![1, 2]);
        assert!(exact.ok && exact.at_end());
    }

    #[test]
    fn a_value_that_does_not_decode_is_refused() {
        // An unknown kind.
        let mut inner = ByteCursor::new();
        inner.put_s32(3);
        inner.put_s32(1);
        let mut written = ByteCursor::new();
        written.put_bytes(&inner.bytes());
        let mut read = ByteCursor::from_bytes(&written.bytes());
        assert_eq!(read.variant(), None);
        assert!(!read.ok);

        // A bool with a byte left over.
        let mut inner = ByteCursor::new();
        inner.put_s32(1);
        inner.put_s32(1);
        inner.put_bytes(&[]);
        let mut written = ByteCursor::new();
        written.put_bytes(&inner.bytes());
        let mut read = ByteCursor::from_bytes(&written.bytes());
        assert_eq!(read.variant(), None);
        assert!(!read.ok);
    }

    #[test]
    fn bytes_that_are_not_utf8_read_as_replacement_characters() {
        let mut written = ByteCursor::new();
        written.put_bytes(&[b'a', 0xFF, b'b']);
        let mut read = ByteCursor::from_bytes(&written.bytes());
        assert_eq!(read.string(), "a\u{FFFD}b");
    }
}
