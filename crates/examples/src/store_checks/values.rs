#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Alias(pub u64);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Code(pub u64);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Step(pub u64);

wire_value!(Alias: u64, Code: u64, Step: u64);
