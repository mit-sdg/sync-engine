#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Token(pub String);

pub use engine::Time;
