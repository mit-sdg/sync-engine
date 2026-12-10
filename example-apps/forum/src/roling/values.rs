pub use crate::categorizing::values::Name;

text_values!(Capability);

pub use crate::values::Boolean;

impl engine::FromLiteral<&str> for Capability {
    fn from_literal(literal: &str) -> Option<Self> {
        Some(Self(literal.into()))
    }
}
