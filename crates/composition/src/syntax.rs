#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Is,
    IsNot,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    In,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenceTest {
    Exists,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowCount {
    One,
    Optional,
    Many,
}
