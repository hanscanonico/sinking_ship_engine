//! One value of a JSON text as `Json::parse` read it (`Data/JsonValue.cs`). An object keeps
//! its fields in the order they were written.

use indexmap::IndexMap;

/// The kind of a JSON value (C# `JsonValue.JsonKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JsonKind {
    Null = 0,
    Bool = 1,
    Number = 2,
    String = 3,
    Array = 4,
    Object = 5,
}

/// One JSON value (C# `JsonValue`): its kind, and the members of that kind filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonValue {
    pub kind: JsonKind,

    /// A Bool's value.
    pub flag: bool,

    /// A Number's value, and its text as written: a whole number too big for a double is read from it.
    pub number: f64,

    /// A String's value, or a Number's text.
    pub text: String,

    /// An Array's items; empty for any other kind.
    pub items: Vec<JsonValue>,

    /// An Object's fields by name, in the order written (C#'s `Names` and `Fields` in one);
    /// empty for any other kind.
    pub fields: IndexMap<String, JsonValue>,
}

impl JsonValue {
    /// A value of a kind, empty: null, or an array or an object to fill.
    pub fn of_kind(kind: JsonKind) -> Self {
        JsonValue {
            kind,
            flag: false,
            number: 0.0,
            text: String::new(),
            items: Vec::new(),
            fields: IndexMap::new(),
        }
    }

    pub fn from_bool(flag: bool) -> Self {
        JsonValue {
            flag,
            ..JsonValue::of_kind(JsonKind::Bool)
        }
    }

    pub fn from_number(number: f64, text: impl Into<String>) -> Self {
        JsonValue {
            number,
            text: text.into(),
            ..JsonValue::of_kind(JsonKind::Number)
        }
    }

    pub fn from_string(text: impl Into<String>) -> Self {
        JsonValue {
            text: text.into(),
            ..JsonValue::of_kind(JsonKind::String)
        }
    }

    pub fn is_null(&self) -> bool {
        self.kind == JsonKind::Null
    }

    /// An Object's field names in order (C#'s `Names`).
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.fields.keys().map(String::as_str)
    }

    /// An Object's field of a name, or `None` where it has none.
    pub fn field(&self, name: &str) -> Option<&JsonValue> {
        self.fields.get(name)
    }
}
