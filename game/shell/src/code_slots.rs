//! A room code's slots (the Unity game's CodeSlots): four letters of the code's alphabet,
//! typed, erased, turned with the keys or a pad, or pasted. Kept for the online menu, which
//! is not ported yet (ADR 0001).

/// How many letters a room code has (RoomCodec.CodeLength).
pub const CODE_LENGTH: usize = 4;

/// The letters a room code is made of: no I and no O, which nobody reads apart (RoomCodec.CodeLetters).
pub const CODE_LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";

/// The slots, each a letter or empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeSlots {
    letters: [Option<char>; CODE_LENGTH],
}

impl CodeSlots {
    /// Every slot empty.
    pub fn new() -> CodeSlots {
        CodeSlots::default()
    }

    /// How many slots.
    pub fn count(&self) -> usize {
        CODE_LENGTH
    }

    /// A slot's letter, or `None` while empty.
    pub fn get(&self, index: usize) -> Option<char> {
        self.letters[index]
    }

    /// The code the slots spell, the empty ones left out.
    pub fn code(&self) -> String {
        self.letters.iter().flatten().collect()
    }

    /// Fills the slots with a text's code letters ([`letters`]), the rest emptied.
    pub fn set(&mut self, typed: &str) {
        let letters: Vec<char> = letters(typed).chars().collect();
        for (index, slot) in self.letters.iter_mut().enumerate() {
            *slot = letters.get(index).copied();
        }
    }

    /// A letter typed into a slot: the slot after takes the focus, or the same where the letter
    /// is no code letter (an I); -1 where it is no letter at all.
    pub fn type_letter(&mut self, index: usize, typed: char) -> i32 {
        let upper = typed.to_ascii_uppercase();
        if !upper.is_ascii_uppercase() {
            return -1;
        }
        if !CODE_LETTERS.contains(upper) {
            return index as i32;
        }
        self.letters[index] = Some(upper);
        index as i32 + 1
    }

    /// Backspace in a slot: empties it, or the one before where it is empty; the slot that has the focus after.
    pub fn erase(&mut self, index: usize) -> usize {
        let at = if self.letters[index].is_some() || index == 0 {
            index
        } else {
            index - 1
        };
        self.letters[at] = None;
        at
    }

    /// Turns a slot round the code letters by a step: an empty one up to the first, down to the last.
    pub fn turn(&mut self, index: usize, step: i32) {
        let letters: Vec<char> = CODE_LETTERS.chars().collect();
        let count = letters.len() as i32;
        let at = match self.letters[index]
            .and_then(|letter| letters.iter().position(|l| *l == letter))
        {
            None if step > 0 => 0,
            None => count - 1,
            Some(at) => (at as i32 + step).rem_euclid(count),
        };
        self.letters[index] = Some(letters[at as usize]);
    }
}

/// A text's code letters, upper-cased, the rest left out, no more than [`CODE_LENGTH`].
pub fn letters(typed: &str) -> String {
    typed
        .to_uppercase()
        .chars()
        .filter(|letter| CODE_LETTERS.contains(*letter))
        .take(CODE_LENGTH)
        .collect()
}
