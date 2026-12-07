#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Body(pub String);

wire_value!(Body: String);

pub type Count = usize;
