#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

/// A session token drawn from the transaction's entropy source.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Token(pub String);

wire_value!(Duration: u64, Token: String);

pub use engine::Time;
