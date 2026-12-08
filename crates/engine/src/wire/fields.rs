//! Field policies for named wire values.

use std::{collections::HashSet, hash::Hash};

use super::{BadInput, Value, Wire, WireCx};

/// An ordered wire object.
pub struct Object<'a>(&'a [(String, Value)]);

impl<'a> Object<'a> {
    pub fn read(value: &'a Value) -> Result<Self, BadInput> {
        value.as_object().map(Self)
    }

    pub fn field(&self, key: &str) -> Result<Option<&'a Value>, BadInput> {
        let mut matches = self.0.iter().filter(|(name, _)| name == key);
        let found = matches.next().map(|(_, value)| value);
        if matches.next().is_some() {
            return Err(BadInput::DuplicateField(key.into()));
        }
        Ok(found)
    }

    pub fn required(&self, key: &str) -> Result<&'a Value, BadInput> {
        self.field(key)?
            .ok_or_else(|| BadInput::MissingField(key.into()))
    }
}

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    object_from(fields)
}

/// Encodes ordered fields without first collecting the input.
pub fn object_from<'a>(fields: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.into(), value))
            .collect(),
    )
}

pub fn required<T: Wire>(object: &Object<'_>, wire: &WireCx, key: &str) -> Result<T, BadInput> {
    T::decode(object.required(key)?, wire)
}

pub fn optional<T: Wire>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
) -> Result<Option<T>, BadInput> {
    Option::<T>::decode(object.field(key)?.unwrap_or(&Value::Null), wire)
}

fn decode_set<T: Wire + Eq + Hash + Clone>(
    value: &Value,
    wire: &WireCx,
) -> Result<Vec<T>, BadInput> {
    let values = value.as_list()?;
    let mut seen = HashSet::with_capacity(values.len());
    let mut items = Vec::with_capacity(values.len());
    for value in values {
        let value = T::decode(value, wire)?;
        if !seen.insert(value.clone()) {
            return Err(BadInput::DuplicateElement);
        }
        items.push(value);
    }
    Ok(items)
}

fn decode_optional_set<T: Wire + Eq + Hash + Clone>(
    value: &Value,
    wire: &WireCx,
) -> Result<Option<Vec<T>>, BadInput> {
    match value {
        Value::Null => Ok(None),
        value => decode_set(value, wire).map(Some),
    }
}

pub fn required_set<T: Wire + Eq + Hash + Clone>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
) -> Result<Vec<T>, BadInput> {
    decode_set(object.required(key)?, wire)
}

pub fn optional_set<T: Wire + Eq + Hash + Clone>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
) -> Result<Option<Vec<T>>, BadInput> {
    decode_optional_set(object.field(key)?.unwrap_or(&Value::Null), wire)
}

fn default_or<T, E>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
    default: impl FnOnce(&WireCx) -> Result<T, E>,
    decode: fn(&Value, &WireCx) -> Result<T, BadInput>,
) -> Result<T, BadInput> {
    if let Some(value) = object.field(key)? {
        decode(value, wire)
    } else {
        default(wire).map_err(|_| BadInput::Expected("valid default"))
    }
}

pub fn defaulted<T: Wire, E>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
    default: impl FnOnce(&WireCx) -> Result<T, E>,
) -> Result<T, BadInput> {
    default_or(object, wire, key, default, T::decode)
}

pub fn defaulted_set<T: Wire + Eq + Hash + Clone, E>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
    default: impl FnOnce(&WireCx) -> Result<Vec<T>, E>,
) -> Result<Vec<T>, BadInput> {
    default_or(object, wire, key, default, decode_set)
}

pub fn defaulted_optional_set<T: Wire + Eq + Hash + Clone, E>(
    object: &Object<'_>,
    wire: &WireCx,
    key: &str,
    default: impl FnOnce(&WireCx) -> Result<Option<Vec<T>>, E>,
) -> Result<Option<Vec<T>>, BadInput> {
    default_or(object, wire, key, default, decode_optional_set)
}

/// Declares a struct and its ordered field codec.
#[macro_export]
macro_rules! wire_fields {
    ($(@$stored:ident;)? $(#[$attr:meta])* $vis:vis struct $name:ident {
        $($field:ident: $ty:ty => $policy:ident($key:literal $(, $default:expr)?) $(=> $shape:expr)?),* $(,)?
    }) => {
        $(#[$attr])*
        $vis struct $name {
            $(pub $field: $ty),*
        }

        impl $crate::wire::Wire for $name {
            fn shape() -> $crate::wire::Shape {
                $crate::wire::Shape::Row(vec![$(($key, $crate::wire_fields!(@shape $ty $(, $shape)?))),*])
            }

            fn encode(&self, _cx: &$crate::wire::WireCx) -> $crate::wire::Value {
                $crate::wire::object_from([$(($key, $crate::wire::Wire::encode(&self.$field, _cx))),*])
            }

            fn decode(value: &$crate::wire::Value, _cx: &$crate::wire::WireCx) -> ::core::result::Result<Self, $crate::wire::BadInput> {
                let _object = $crate::wire::Object::read(value)?;
                ::core::result::Result::Ok(Self {
                    $($field: $crate::wire::stored_field(
                        $crate::wire::$policy(&_object, _cx, $key $(, $default)?), _cx, $key,
                    )?),*
                })
            }

            $crate::wire_fields!(@reload [$($stored)?] $($field: $key),*);
        }
    };
    (@reload [] $($field:ident: $key:literal),*) => {};
    (@reload [stored] $($field:ident: $key:literal),*) => {
        fn changed_on_reload(&self, _reloaded: &Self, _cx: &$crate::wire::WireCx) -> ::core::option::Option<$crate::wire::BadInput> {
            $(if let ::core::option::Option::Some(error) = $crate::wire::Wire::changed_on_reload(&self.$field, &_reloaded.$field, _cx) {
                return ::core::option::Option::Some($crate::wire::BadInput::StoredField($key, ::std::boxed::Box::new(error)));
            })*
            ::core::option::Option::None
        }
    };
    (@shape $ty:ty, $shape:expr) => { $shape };
    (@shape $ty:ty) => { <$ty as $crate::wire::Wire>::shape() };
}

/// Declares an identity with its origin-checked wire codec.
#[macro_export]
macro_rules! wire_identity {
    ($vis:vis $name:ident $(, $origin:literal)* $(,)?) => {
        #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
        $vis struct $name($crate::Ref);

        impl ::core::convert::From<$name> for $crate::Ref {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl $crate::wire::Wire for $name {
            fn shape() -> $crate::wire::Shape {
                $crate::wire::Shape::Identity(&[$($origin),*])
            }

            fn encode(&self, cx: &$crate::wire::WireCx) -> $crate::wire::Value {
                cx.encode_kind::<Self>(self.0)
            }

            fn decode(value: &$crate::wire::Value, cx: &$crate::wire::WireCx) -> ::core::result::Result<Self, $crate::wire::BadInput> {
                cx.decode_kind::<Self>(value).map(Self)
            }
        }
    };
}
