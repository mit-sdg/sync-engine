#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Time(pub u64);

wire_value!(Time: engine::Time);
