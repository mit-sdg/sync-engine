#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Name(pub String);

wire_value!(Name);
