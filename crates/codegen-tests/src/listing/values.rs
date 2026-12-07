#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Name(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Position(pub usize);

wire_value!(Name: String, Position: usize);
