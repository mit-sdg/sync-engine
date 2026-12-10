use engine::wire::Shape;

text_values!(Token => Shape::Credential(Box::new(Shape::Text)));

pub type Boolean = bool;
pub use engine::Time;
