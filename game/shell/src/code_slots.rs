//! A room code's four slots, as RoomCodec.CodeLength (the Unity game's CodeSlots; ADR 0120).

pub const CODE_LENGTH: usize = 4;

/// No I and no O, which nobody reads apart (RoomCodec.CodeLetters).
pub const CODE_LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeSlots {
    letters: [Option<char>; CODE_LENGTH],
}

impl CodeSlots {
    pub fn new() -> CodeSlots {
        CodeSlots::default()
    }

    pub fn count(&self) -> usize {
        CODE_LENGTH
    }

    pub fn get(&self, index: usize) -> Option<char> {
        self.letters[index]
    }

    /// The empty slots left out.
    pub fn code(&self) -> String {
        self.letters.iter().flatten().collect()
    }

    pub fn set(&mut self, typed: &str) {
        let letters: Vec<char> = letters(typed).chars().collect();
        for (index, slot) in self.letters.iter_mut().enumerate() {
            *slot = letters.get(index).copied();
        }
    }

    /// The slot to focus after: the same for no code letter (an I); -1 for no letter at all.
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

    /// Empties the slot, or the one before where it is empty; returns the slot focused after.
    pub fn erase(&mut self, index: usize) -> usize {
        let at = if self.letters[index].is_some() || index == 0 {
            index
        } else {
            index - 1
        };
        self.letters[at] = None;
        at
    }

    /// An empty slot turns up to the first letter, down to the last.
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

pub fn letters(typed: &str) -> String {
    typed
        .to_uppercase()
        .chars()
        .filter(|letter| CODE_LETTERS.contains(*letter))
        .take(CODE_LENGTH)
        .collect()
}
