#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Title(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Time(pub u64);

wire_value!(Title: String, Time: engine::Time);
