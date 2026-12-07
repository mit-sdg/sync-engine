#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Amount(pub u32);

wire_value!(Amount: u32);
