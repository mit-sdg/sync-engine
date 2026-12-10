use std::fmt;

use engine::wire::{BadInput, Shape, Value, Wire, WireCx};
use sha2::{Digest, Sha256};

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Token(pub String);

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token([redacted])")
    }
}

impl Wire for Token {
    fn shape() -> Shape {
        Shape::Credential(Box::new(Shape::Text))
    }

    fn encode(&self, cx: &WireCx) -> Value {
        self.0.encode(cx)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        String::decode(value, cx).map(Self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TokenHash([u8; 32]);

impl TokenHash {
    pub(crate) fn of(token: &str) -> Self {
        Self(Sha256::digest(token.as_bytes()).into())
    }
}

impl Wire for TokenHash {
    fn shape() -> Shape {
        Shape::Tuple(vec![u8::shape(); 32])
    }

    fn encode(&self, cx: &WireCx) -> Value {
        self.0.encode(cx)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        <[u8; 32]>::decode(value, cx).map(Self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

impl engine::wire::Wire for Duration {
    fn shape() -> Shape {
        Shape::Integer
    }

    fn encode(&self, cx: &engine::wire::WireCx) -> engine::wire::Value {
        self.0.encode(cx)
    }

    fn decode(
        value: &engine::wire::Value,
        cx: &engine::wire::WireCx,
    ) -> Result<Self, engine::wire::BadInput> {
        u64::decode(value, cx).map(Self)
    }
}
pub use crate::values::Time;
