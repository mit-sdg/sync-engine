#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reputation(pub u32);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Time(pub u64);

wire_value!(Reputation: u32, Time: engine::Time);
