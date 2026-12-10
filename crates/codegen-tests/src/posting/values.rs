#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Body(pub String);

wire_value!(Body: String);

pub type Count = usize;

impl engine::FromLiteral<&str> for Body {
    fn from_literal(literal: &str) -> Option<Self> {
        Some(Self(literal.into()))
    }
}
