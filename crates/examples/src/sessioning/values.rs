#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

/// A deterministic fixture token, not a production credential.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Token(pub u64);

pub use engine::Time;
