#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Name(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Position(pub usize);

wire_value!(Position: usize);
impl engine::wire::Wire for Name {
    const NORMALIZATION_VERSION: u64 = 2;
    fn shape() -> engine::wire::Shape {
        String::shape()
    }
    fn encode(&self, cx: &engine::wire::WireCx) -> engine::wire::Value {
        self.0.encode(cx)
    }
    fn decode(
        value: &engine::wire::Value,
        cx: &engine::wire::WireCx,
    ) -> Result<Self, engine::wire::BadInput> {
        String::decode(value, cx).map(|name| Self(name.to_lowercase()))
    }
}
