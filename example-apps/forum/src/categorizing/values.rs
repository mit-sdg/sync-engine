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
