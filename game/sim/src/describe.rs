//! A value's data as the text its hash is of, alike on every machine.

use std::sync::Arc;

/// `{Name=value,...}` in C# ordinal name order, f64 as hex bits; need only match across machines.
pub trait Describe {
    fn describe_into(&self, text: &mut String);
}

impl Describe for f64 {
    /// Its bits as hex: the same text on every runtime.
    fn describe_into(&self, text: &mut String) {
        text.push_str(&format!("{:016x}", self.to_bits()));
    }
}

impl Describe for i32 {
    fn describe_into(&self, text: &mut String) {
        text.push_str(&self.to_string());
    }
}

impl Describe for i64 {
    fn describe_into(&self, text: &mut String) {
        text.push_str(&self.to_string());
    }
}

impl Describe for u8 {
    fn describe_into(&self, text: &mut String) {
        text.push_str(&self.to_string());
    }
}

impl Describe for bool {
    fn describe_into(&self, text: &mut String) {
        text.push_str(if *self { "true" } else { "false" });
    }
}

impl Describe for String {
    fn describe_into(&self, text: &mut String) {
        text.push('"');
        text.push_str(self);
        text.push('"');
    }
}

impl<T: Describe> Describe for Vec<T> {
    fn describe_into(&self, text: &mut String) {
        text.push('[');
        for (index, item) in self.iter().enumerate() {
            if index > 0 {
                text.push(',');
            }

            item.describe_into(text);
        }

        text.push(']');
    }
}

impl<T: Describe> Describe for Option<T> {
    fn describe_into(&self, text: &mut String) {
        match self {
            None => text.push_str("null"),
            Some(value) => value.describe_into(text),
        }
    }
}

impl<T: Describe + ?Sized> Describe for Arc<T> {
    fn describe_into(&self, text: &mut String) {
        (**self).describe_into(text);
    }
}

/// Destructures whole; a `newer` field is told only off its default, so old data hashes alike.
macro_rules! describe_fields {
    ($($type:ident)::+ { $($label:literal => $field:ident),* $(,)? }
        $(newer: { $($newer_label:literal => $newer:ident),+ $(,)? })?
        $(unhashed: $($skip:ident),+)?) => {
        impl $crate::describe::Describe for $($type)::+ {
            fn describe_into(&self, text: &mut String) {
                let $($type)::+ { $($field,)* $($($newer,)+)? $($($skip: _,)+)? } = self;
                text.push('{');
                $(
                    text.push_str($label);
                    $crate::describe::Describe::describe_into($field, text);
                )*
                $(
                    let fresh = Self::default();
                    $(
                        let mut told = String::new();
                        $crate::describe::Describe::describe_into($newer, &mut told);
                        let mut was = String::new();
                        $crate::describe::Describe::describe_into(&fresh.$newer, &mut was);
                        if told != was {
                            text.push_str($newer_label);
                            text.push_str(&told);
                        }
                    )+
                )?
                text.push('}');
            }
        }
    };
}

pub(crate) use describe_fields;

/// An enum as its number (C#'s `Convert.ToInt64`).
macro_rules! describe_enums {
    ($($type:ty),* $(,)?) => {
        $(
            impl Describe for $type {
                fn describe_into(&self, text: &mut String) {
                    text.push_str(&(*self as i64).to_string());
                }
            }
        )*
    };
}

pub(crate) use describe_enums;
