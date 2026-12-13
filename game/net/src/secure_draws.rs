//! Draws from the OS generator (SH12, R9; the Unity port's `SecureDraws`); fails closed with -1.

use crate::draws::Draws;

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
    pub const SPAN: i64 = 1 << 32;

    pub fn new() -> SecureDraws {
        SecureDraws::with_bytes(Self::system_bytes)
    }

    /// A test's source, which may give fewer bytes than asked (C#'s virtual `Bytes`).
    pub fn with_bytes(bytes: impl FnMut(usize) -> Vec<u8> + Send + 'static) -> SecureDraws {
        SecureDraws {
            bytes: Box::new(bytes),
        }
    }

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

        // Past the last whole multiple of count is drawn again, or low numbers come up more.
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
