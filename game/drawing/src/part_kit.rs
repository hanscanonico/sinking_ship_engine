/// Whether a model has a part (Unity's `ModelKit.Has`); the client's is the baked models.
pub trait Kit: Sync {
    fn has(&self, part: &str) -> bool;

    /// Unity's `ModelKit.Letters`: None where none are baked, and her signs go unsigned.
    fn letters(&self) -> Option<&crate::sign_font::SignFont> {
        None
    }

    /// C6's `Language.Titled`.
    fn titled(&self, name: &str) -> String {
        name.to_owned()
    }

    /// C6's `Language.T`.
    fn said(&self, words: &str) -> String {
        words.to_owned()
    }
}

/// What her plan is worked out with when no models are loaded (and the tests).
#[derive(Clone, Copy, Debug, Default)]
pub struct EveryPart;

impl Kit for EveryPart {
    fn has(&self, _part: &str) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoParts;

impl Kit for NoParts {
    fn has(&self, _part: &str) -> bool {
        false
    }
}
