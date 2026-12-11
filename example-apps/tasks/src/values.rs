use engine::{
    Condition, FromNumber, Number, PageBound,
    wire::{BadInput, Shape, Value, Wire, WireCx},
};

pub type Text = String;
pub use engine::Time;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Boolean(pub bool);

impl Condition for Boolean {
    fn holds(&self) -> bool {
        self.0
    }
}

impl Wire for Boolean {
    fn shape() -> Shape {
        bool::shape()
    }

    fn encode(&self, cx: &WireCx) -> Value {
        self.0.encode(cx)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        bool::decode(value, cx).map(Self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Count(pub usize);

impl FromNumber for Count {
    const MAX_UNSIGNED_LITERAL: Option<u128> = Some(usize::MAX as u128);

    fn from_number(number: Number) -> Option<Self> {
        usize::from_number(number).map(Self)
    }
}

impl PageBound for Count {
    fn page_bound(&self) -> Option<usize> {
        Some(self.0)
    }
}

impl Wire for Count {
    fn shape() -> Shape {
        usize::shape()
    }

    fn encode(&self, cx: &WireCx) -> Value {
        self.0.encode(cx)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        usize::decode(value, cx).map(Self)
    }
}
