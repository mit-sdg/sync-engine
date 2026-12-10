use super::CategoryId;

text_values!(Name, Description);

engine::wire_fields! {
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct Home {
        category: CategoryId => required("category"),
        name: Name => required("name"),
        description: Description => required("description"),
    }
}

impl engine::FromLiteral<&str> for Name {
    fn from_literal(literal: &str) -> Option<Self> {
        Some(Self(literal.into()))
    }
}
