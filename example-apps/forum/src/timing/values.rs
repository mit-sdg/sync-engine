text_values!(Topic);

pub use crate::values::Time;

pub use crate::values::Count;

impl engine::FromLiteral<&str> for Topic {
    fn from_literal(literal: &str) -> Option<Self> {
        Some(Self(literal.into()))
    }
}
