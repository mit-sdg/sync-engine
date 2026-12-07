#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reason(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Explanation(pub String);

wire_value!(Reason: String, Explanation: String);
