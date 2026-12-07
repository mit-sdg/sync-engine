use engine::wire::{BadInput, Value, Wire, WireCx};

use super::CategoryId;

text_values!(Name, Description);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Home {
    pub category: CategoryId,
    pub name: Name,
    pub description: Description,
}

impl Wire for Home {
    fn encode(&self, cx: &WireCx) -> Value {
        Value::Object(vec![
            ("category".into(), self.category.encode(cx)),
            ("name".into(), self.name.encode(cx)),
            ("description".into(), self.description.encode(cx)),
        ])
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        Ok(Self {
            category: CategoryId::decode(value.required_field("category")?, cx)?,
            name: Name::decode(value.required_field("name")?, cx)?,
            description: Description::decode(value.required_field("description")?, cx)?,
        })
    }
}
