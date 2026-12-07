#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rating(pub u8);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Note(pub String);

wire_value!(Rating: u8, Note: String);
