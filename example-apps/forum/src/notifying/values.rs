text_values!(Kind);

pub use crate::values::Boolean;
pub use crate::values::Count;
pub use crate::values::Time;

impl engine::FromLiteral<&str> for Kind {
    fn from_literal(literal: &str) -> Option<Self> {
        Some(Self(literal.into()))
    }
}
