//! Ordered values and codecs shared by transports and generated code.

use std::{error::Error, fmt};

mod decimal;
mod identities;
mod types;

pub use decimal::Decimal;
pub use identities::WireCx;
#[cfg(debug_assertions)]
pub(crate) use identities::compare_value;

/// A transport-independent value, without floating-point numbers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Null,
    Bool(bool),
    Integer(i128),
    Decimal(String),
    String(String),
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub fn as_object(&self) -> Result<&[(String, Value)], BadInput> {
        match self {
            Self::Object(fields) => Ok(fields),
            _ => Err(BadInput::Expected("object")),
        }
    }

    pub fn as_list(&self) -> Result<&[Self], BadInput> {
        match self {
            Self::List(values) => Ok(values),
            _ => Err(BadInput::Expected("list")),
        }
    }

    /// Returns `None` for an absent key and `Some(Value::Null)` for a null.
    pub fn field(&self, key: &str) -> Result<Option<&Self>, BadInput> {
        let mut matches = self.as_object()?.iter().filter(|(name, _)| name == key);
        let found = matches.next().map(|(_, value)| value);
        if matches.next().is_some() {
            return Err(BadInput::DuplicateField(key.into()));
        }
        Ok(found)
    }

    pub fn required_field(&self, key: &str) -> Result<&Self, BadInput> {
        self.field(key)?
            .ok_or_else(|| BadInput::MissingField(key.into()))
    }
}

pub trait Wire: Sized {
    fn encode(&self, cx: &WireCx) -> Value;
    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadInput {
    Expected(&'static str),
    MissingField(String),
    DuplicateField(String),
    DuplicateElement,
    InvalidIdentity,
    WrongIdentityKind,
    InvalidOriginName(String),
    OriginNameConflict(String),
}

impl fmt::Display for BadInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expected(what) => write!(f, "Expected {what}"),
            Self::MissingField(name) => write!(f, "Missing field {name}"),
            Self::DuplicateField(name) => write!(f, "Duplicate field {name}"),
            Self::DuplicateElement => f.write_str("Duplicate set element"),
            Self::InvalidIdentity => f.write_str("Malformed identity or unknown origin"),
            Self::WrongIdentityKind => f.write_str("Identity is of the wrong kind"),
            Self::InvalidOriginName(name) => write!(f, "Invalid origin name {name:?}"),
            Self::OriginNameConflict(name) => write!(f, "Origin name {name:?} is already in use"),
        }
    }
}

impl Error for BadInput {}
