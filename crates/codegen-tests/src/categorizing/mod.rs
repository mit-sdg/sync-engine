pub mod values;

include!(concat!(env!("OUT_DIR"), "/categorizing.rs"));

pub struct Categorizing;

impl Actions for Categorizing {
    fn create(&self, tx: &mut Tx<'_>, name: values::Name) -> Result<CategoryId, CreateRefusal> {
        let mut categories = tx.categories();
        if categories.find_by_name(&name).is_some() {
            return Err(CreateRefusal::DuplicateName);
        }
        Ok(categories.add(Category {
            name,
            items: Default::default(),
        }))
    }

    fn rename(&self, tx: &mut Tx<'_>, category: CategoryId, name: values::Name) {
        tx.categories().set_name(category, name);
    }

    fn add(&self, tx: &mut Tx<'_>, category: CategoryId, item: Item) {
        let _ = tx.category_items(category).add(item);
    }

    fn remove(&self, tx: &mut Tx<'_>, category: CategoryId, item: Item) {
        let _ = tx.category_items(category).remove(item);
    }
}

impl Queries for Categorizing {
    fn categories(&self, tx: &ReadTx<'_>) -> Vec<CategoriesRow> {
        let categories = tx.categories();
        categories
            .iter()
            .filter_map(|category| {
                let row = categories.get(category)?;
                Some(CategoriesRow {
                    category,
                    name: row.name().clone(),
                })
            })
            .collect()
    }

    fn items(&self, tx: &ReadTx<'_>, category: CategoryId) -> Vec<Item> {
        tx.category_items(category).iter().copied().collect()
    }
}
