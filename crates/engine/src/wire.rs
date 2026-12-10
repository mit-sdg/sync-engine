//! Ordered values and codecs shared by transports and generated code.

use std::{error::Error, fmt};

mod decimal;
mod fields;
mod identities;
pub mod json;
mod types;

pub use decimal::Decimal;
pub use fields::{
    Object, defaulted, defaulted_optional_set, defaulted_set, object, object_from, optional,
    optional_set, required, required_set,
};
pub use identities::WireCx;
#[cfg(debug_assertions)]
pub(crate) use identities::compare_value;

pub const MAX_SAFE_INTEGER: i128 = (1 << 53) - 1;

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

    /// Checks that all integers fit the JavaScript safe integer range.
    pub fn has_only_safe_integers(&self) -> bool {
        match self {
            Self::Integer(number) => (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(number),
            Self::List(items) => items.iter().all(Self::has_only_safe_integers),
            Self::Object(fields) => fields
                .iter()
                .all(|(_, value)| value.has_only_safe_integers()),
            _ => true,
        }
    }

    /// Returns `None` for an absent key and `Some(Value::Null)` for a null.
    pub fn field(&self, key: &str) -> Result<Option<&Self>, BadInput> {
        Object::read(self)?.field(key)
    }

    pub fn required_field(&self, key: &str) -> Result<&Self, BadInput> {
        Object::read(self)?.required(key)
    }
}

/// Encodes a named, versioned reaction payload.
pub fn after_envelope<'a>(
    reaction: &str,
    version: u64,
    payload: impl IntoIterator<Item = (&'a str, Value)>,
) -> Value {
    object_from([
        ("reaction", Value::String(reaction.into())),
        ("version", Value::Integer(version.into())),
        ("payload", object_from(payload)),
    ])
}

/// Opens a reaction payload with the expected version.
pub fn read_after_envelope<'a>(
    value: &'a Value,
    wire: &WireCx,
    version: u64,
) -> Result<(&'a str, Object<'a>), BadInput> {
    let envelope = Object::read(value)?;
    if required::<u64>(&envelope, wire, "version")? != version {
        return Err(BadInput::Expected("supported after payload version"));
    }
    let payload = Object::read(envelope.required("payload")?)?;
    let Value::String(reaction) = envelope.required("reaction")? else {
        return Err(BadInput::Expected("string"));
    };
    Ok((reaction, payload))
}

/// A description of a value on the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Any,
    Null,
    Boolean,
    Integer,
    Decimal,
    Text,
    /// A credential with its underlying wire shape.
    Credential(Box<Shape>),
    /// Integer milliseconds.
    Time,
    /// Stable origin names. An empty slice leaves the kind to the wire context.
    Identity(&'static [&'static str]),
    Classification(&'static [&'static str]),
    List(Box<Shape>),
    Set(Box<Shape>),
    /// A field that may be absent.
    Optional(Box<Shape>),
    Nullable(Box<Shape>),
    Row(Vec<(&'static str, Shape)>),
    Tuple(Vec<Shape>),
    OneOf(Vec<Shape>),
}

impl Shape {
    pub fn contains_credential(&self) -> bool {
        match self {
            Self::Credential(_) => true,
            Self::List(item) | Self::Set(item) | Self::Optional(item) | Self::Nullable(item) => {
                item.contains_credential()
            }
            Self::Row(fields) => fields.iter().any(|(_, shape)| shape.contains_credential()),
            Self::Tuple(items) | Self::OneOf(items) => items.iter().any(Self::contains_credential),
            _ => false,
        }
    }
}

pub trait Wire: Sized {
    /// The version of this value type's normalization.
    const NORMALIZATION_VERSION: u64 = 1;

    fn shape() -> Shape;
    fn encode(&self, cx: &WireCx) -> Value;
    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput>;

    #[doc(hidden)]
    fn changed_on_reload(&self, reloaded: &Self, cx: &WireCx) -> Option<BadInput>
    where
        Self: PartialEq,
    {
        (self != reloaded || self.encode(cx) != reloaded.encode(cx))
            .then(|| BadInput::ChangedValue(std::any::type_name::<Self>()))
    }
}

pub(crate) fn encode_stored<T: Wire + PartialEq>(
    value: &T,
    cx: &WireCx,
) -> Result<Value, BadInput> {
    let encoded = value.encode(cx);
    if let Some(error) = cx.invalid_encoding() {
        return Err(error);
    }
    let reloaded = T::decode(&encoded, cx).map_err(unreadable_value::<T>)?;
    let reencoded = reloaded.encode(cx);
    if let Some(error) = cx.invalid_encoding() {
        return Err(error);
    }
    if value == &reloaded && encoded == reencoded {
        Ok(encoded)
    } else {
        Err(value
            .changed_on_reload(&reloaded, cx)
            .unwrap_or_else(|| BadInput::ChangedValue(std::any::type_name::<T>())))
    }
}

#[doc(hidden)]
pub fn stored_field<T>(
    result: Result<T, BadInput>,
    cx: &WireCx,
    field: &'static str,
) -> Result<T, BadInput> {
    if cx.is_persistence() {
        result.map_err(|error| BadInput::StoredField(field, Box::new(unreadable_value::<T>(error))))
    } else {
        result
    }
}

fn unreadable_value<T>(error: BadInput) -> BadInput {
    match error {
        BadInput::StoredField(..) => error,
        _ => BadInput::UnreadableValue(std::any::type_name::<T>(), Box::new(error)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadInput {
    Expected(&'static str),
    ChangedValue(&'static str),
    UnreadableValue(&'static str, Box<BadInput>),
    StoredField(&'static str, Box<BadInput>),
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
            Self::ChangedValue(ty) => write!(f, "Value type {ty} changes when reloaded"),
            Self::UnreadableValue(ty, error) => {
                write!(f, "Value type {ty} cannot be reloaded: {error}")
            }
            Self::StoredField(field, error) => write!(f, "{field}: {error}"),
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
