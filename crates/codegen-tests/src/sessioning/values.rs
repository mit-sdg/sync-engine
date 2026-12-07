#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

/// A session token drawn from the transaction's entropy source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Token(pub [u8; 32]);

wire_value!(Duration: u64, Token: [u8; 32]);

pub use engine::Time;
