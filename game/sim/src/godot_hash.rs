//! Godot's String.hash() (`GodotHash.cs`): the 32-bit hash the Godot game seeds its
//! streams with, kept so the same match seed deals the same match here.

/// Godot's string hash (C# `GodotHash`).
pub struct GodotHash;

impl GodotHash {
    /// djb2 over the text's code points (C# walks UTF-16 and joins each surrogate pair into
    /// its code point, which is what a Rust `char` already is).
    pub fn of(text: &str) -> u32 {
        let mut hash = 5381u32;
        for point in text.chars() {
            hash = (hash << 5).wrapping_add(hash).wrapping_add(point as u32);
        }

        hash
    }
}

#[cfg(test)]
mod tests {
    use super::GodotHash;

    /// SimRngTests.HashesTextAsGodotDoes.
    #[test]
    fn hashes_text_as_godot_does() {
        let cases = [
            ("1701:match", 2581874613u32),
            ("1701:sink", 3852827965),
            ("1701:bonus", 2569326671),
            ("1701:0", 2116696472),
            ("1701:7", 2116696479),
            ("é€😀x", 2108196338),
        ];
        for (text, hash) in cases {
            assert_eq!(GodotHash::of(text), hash, "{text}");
        }
    }
}
