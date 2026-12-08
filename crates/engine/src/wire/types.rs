use crate::{Pairs, Sequence, Set, Time, TraceId};

use super::{BadInput, Shape, Value, Wire, WireCx};

impl Wire for Value {
    fn shape() -> Shape {
        Shape::Any
    }

    fn encode(&self, _: &WireCx) -> Value {
        self.clone()
    }

    fn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {
        Ok(value.clone())
    }
}

impl Wire for () {
    fn shape() -> Shape {
        Shape::Null
    }

    fn encode(&self, _: &WireCx) -> Value {
        Value::Null
    }

    fn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {
        match value {
            Value::Null => Ok(()),
            _ => Err(BadInput::Expected("null")),
        }
    }
}

macro_rules! scalar {
    ($ty:ty, $variant:ident, $shape:ident, $expected:literal) => {
        impl Wire for $ty {
            fn shape() -> Shape {
                Shape::$shape
            }

            fn encode(&self, _: &WireCx) -> Value {
                Value::$variant(self.to_owned())
            }

            fn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {
                match value {
                    Value::$variant(value) => Ok(value.to_owned()),
                    _ => Err(BadInput::Expected($expected)),
                }
            }
        }
    };
}
scalar!(bool, Bool, Boolean, "bool");
scalar!(String, String, Text, "string");
scalar!(i128, Integer, Integer, "integer");

macro_rules! integers {
    ($($ty:ty),+) => {$(
        impl Wire for $ty {
            fn shape() -> Shape {
                Shape::Integer
            }

            fn encode(&self, _: &WireCx) -> Value {
                Value::Integer(*self as i128)
            }

            fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
                i128::decode(value, cx)?.try_into().map_err(|_| BadInput::Expected("integer in range"))
            }
        }
    )+};
}
integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

macro_rules! number {
    ($ty:ident, $shape:ident) => {
        impl Wire for $ty {
            fn shape() -> Shape {
                Shape::$shape
            }

            fn encode(&self, cx: &WireCx) -> Value {
                self.0.encode(cx)
            }

            fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
                u64::decode(value, cx).map(Self)
            }
        }
    };
}
number!(Time, Time);
number!(TraceId, Integer);

impl<T: Wire> Wire for Option<T> {
    fn shape() -> Shape {
        Shape::Nullable(Box::new(T::shape()))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        let Some(value) = self else {
            return Value::Null;
        };
        let value = value.encode(cx);
        if cx.is_persistence() && (value == Value::Null || present(&value).is_some()) {
            Value::Object(vec![("$some".into(), value)])
        } else {
            value
        }
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        match value {
            Value::Null => Ok(None),
            _ => {
                let value = if cx.is_persistence() {
                    present(value).unwrap_or(value)
                } else {
                    value
                };
                T::decode(value, cx).map(Some)
            }
        }
    }
}

fn present(value: &Value) -> Option<&Value> {
    if let Value::Object(fields) = value
        && let [(key, value)] = fields.as_slice()
        && key == "$some"
    {
        Some(value)
    } else {
        None
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn shape() -> Shape {
        Shape::List(Box::new(T::shape()))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        Value::List(self.iter().map(|item| item.encode(cx)).collect())
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        value
            .as_list()?
            .iter()
            .map(|item| T::decode(item, cx))
            .collect()
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    fn shape() -> Shape {
        Shape::List(Box::new(T::shape()))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        Value::List(self.iter().map(|item| item.encode(cx)).collect())
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        Vec::decode(value, cx)?
            .try_into()
            .map_err(|_| BadInput::Expected("list of fixed length"))
    }
}

impl<T: Wire> Wire for Sequence<T> {
    fn shape() -> Shape {
        Shape::List(Box::new(T::shape()))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        Value::List(self.iter().map(|item| item.encode(cx)).collect())
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        let mut result = Self::new();
        for item in value.as_list()? {
            result.append(T::decode(item, cx)?);
        }
        Ok(result)
    }
}

impl<T: Wire + Eq> Wire for Set<T> {
    fn shape() -> Shape {
        Shape::Set(Box::new(T::shape()))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        Value::List(self.iter().map(|item| item.encode(cx)).collect())
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        let mut result = Self::new();
        for item in value.as_list()? {
            if !result.insert(T::decode(item, cx)?) {
                return Err(BadInput::DuplicateElement);
            }
        }
        Ok(result)
    }
}

impl<K: Wire + Eq, V: Wire> Wire for Pairs<K, V> {
    fn shape() -> Shape {
        Shape::List(Box::new(Shape::Tuple(vec![K::shape(), V::shape()])))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        Value::List(
            self.iter()
                .map(|(key, row)| Value::List(vec![key.encode(cx), row.encode(cx)]))
                .collect(),
        )
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        let mut result = Self::new();
        for pair in value.as_list()? {
            let [key, row] = pair.as_list()? else {
                return Err(BadInput::Expected("element and pair row"));
            };
            if result
                .set(K::decode(key, cx)?, V::decode(row, cx)?)
                .is_some()
            {
                return Err(BadInput::DuplicateElement);
            }
        }
        Ok(result)
    }
}
