use engine::wire::Shape;

text_values!(Token => Shape::Credential(Box::new(Shape::Text)));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

impl engine::wire::Wire for Duration {
    fn shape() -> Shape {
        Shape::Integer
    }

    fn encode(&self, cx: &engine::wire::WireCx) -> engine::wire::Value {
        self.0.encode(cx)
    }

    fn decode(
        value: &engine::wire::Value,
        cx: &engine::wire::WireCx,
    ) -> Result<Self, engine::wire::BadInput> {
        u64::decode(value, cx).map(Self)
    }
}
pub use crate::values::Time;
