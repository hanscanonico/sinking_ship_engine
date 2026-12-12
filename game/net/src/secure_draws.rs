//! Draws from the operating system's generator (SH12, R9; the Unity port's `SecureDraws`, the
//! Godot game's): nothing a client is shown tells it the next draw. Every server draws its room
//! codes here, and its match seeds too unless a run that repeats is asked for.

// It fails closed: given fewer bytes than it asked for, it draws nothing (-1), and the server
// makes no room and starts no match on it. C#'s virtual `Bytes`, which a test overrides to give
// fewer, is the source of bytes it is made with (`with_bytes`).

use crate::draws::Draws;

/// So many bytes from a generator; fewer when it has none to give.
type Bytes = Box<dyn FnMut(usize) -> Vec<u8> + Send>;

pub struct SecureDraws {
    bytes: Bytes,
}

impl Default for SecureDraws {
    fn default() -> Self {
        SecureDraws::new()
    }
}

impl SecureDraws {
    /// The draws a u32 holds.
    pub const SPAN: i64 = 1 << 32;

    /// Draws from the operating system's generator.
    pub fn new() -> SecureDraws {
        SecureDraws::with_bytes(Self::system_bytes)
    }

    /// Draws from another source of bytes: a test's, which may give fewer than asked.
    pub fn with_bytes(bytes: impl FnMut(usize) -> Vec<u8> + Send + 'static) -> SecureDraws {
        SecureDraws {
            bytes: Box::new(bytes),
        }
    }

    /// So many bytes from the operating system, or none when it has none to give.
    fn system_bytes(count: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; count];
        match getrandom::fill(&mut bytes) {
            Ok(()) => bytes,
            Err(_) => Vec::new(),
        }
    }
}

impl Draws for SecureDraws {
    fn below(&mut self, count: i32) -> i32 {
        if count <= 0 {
            return -1;
        }

        // A draw past the last whole multiple of count is drawn again, or the low numbers
        // would come up more often than the high.
        let limit = Self::SPAN - (Self::SPAN % i64::from(count));
        loop {
            let drawn = self.u32();
            if drawn < 0 {
                return -1;
            }

            if drawn < limit {
                return (drawn % i64::from(count)) as i32;
            }
        }
    }

    fn u32(&mut self) -> i64 {
        let bytes = (self.bytes)(4);
        if bytes.len() < 4 {
            return -1;
        }

        i64::from(bytes[0])
            | (i64::from(bytes[1]) << 8)
            | (i64::from(bytes[2]) << 16)
            | (i64::from(bytes[3]) << 24)
    }
}
