#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

/// A session token drawn from the transaction's entropy source.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Token(pub String);

use engine::wire::Shape;

wire_value!(Duration: u64, Token: String => Shape::Credential(Box::new(Shape::Text)));

pub use engine::Time;
