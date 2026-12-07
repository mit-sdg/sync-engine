use crate::{Pairs, Sequence, Set, Time, TraceId};

use super::{BadInput, Value, Wire, WireCx};

impl Wire for Value {
    fn encode(&self, _: &WireCx) -> Value {
        self.clone()
    }

    fn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {
        Ok(value.clone())
    }
}

impl Wire for () {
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
    ($ty:ty, $variant:ident, $expected:literal) => {
        impl Wire for $ty {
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
scalar!(bool, Bool, "bool");
scalar!(String, String, "string");
scalar!(i128, Integer, "integer");

macro_rules! integers {
    ($($ty:ty),+) => {$(
        impl Wire for $ty {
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
    ($ty:ident) => {
        impl Wire for $ty {
            fn encode(&self, cx: &WireCx) -> Value {
                self.0.encode(cx)
            }

            fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
                u64::decode(value, cx).map(Self)
            }
        }
    };
}
number!(Time);
number!(TraceId);

impl<T: Wire> Wire for Option<T> {
    fn encode(&self, cx: &WireCx) -> Value {
        self.as_ref().map_or(Value::Null, |value| value.encode(cx))
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        match value {
            Value::Null => Ok(None),
            _ => T::decode(value, cx).map(Some),
        }
    }
}

impl<T: Wire> Wire for Vec<T> {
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
