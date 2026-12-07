pub mod values;

include!(concat!(env!("OUT_DIR"), "/categorizing.rs"));

use values::{Description, Home, Name};

/// Named categories and the items assigned to them.
pub struct Categorizing;

impl Actions for Categorizing {
    fn create_category(
        &self,
        tx: &mut Tx<'_>,
        name: Name,
        description: Description,
    ) -> Result<CategoryId, CreateCategoryRefusal> {
        let mut categories = tx.categories();
        if categories.find_by_name(&name).is_some() {
            return Err(CreateCategoryRefusal::CategoryAlreadyExists);
        }
        Ok(categories.append(Category { name, description }))
    }

    fn ensure_category(&self, tx: &mut Tx<'_>, name: Name, description: Description) -> CategoryId {
        let mut categories = tx.categories();
        categories
            .find_by_name(&name)
            .unwrap_or_else(|| categories.append(Category { name, description }))
    }

    fn rename_category(
        &self,
        tx: &mut Tx<'_>,
        category: CategoryId,
        name: Name,
    ) -> Result<CategoryId, RenameCategoryRefusal> {
        let mut categories = tx.categories();
        if categories
            .find_by_name(&name)
            .is_some_and(|id| id != category)
        {
            return Err(RenameCategoryRefusal::CategoryAlreadyExists);
        }
        categories.set_name(category, name);
        Ok(category)
    }

    fn assign(&self, tx: &mut Tx<'_>, item: Item, category: CategoryId) -> Item {
        let mut memberships = tx.memberships();
        if let Some(id) = memberships.find_by_item(&item) {
            memberships.set_home(id, category);
        } else {
            memberships.append(Membership {
                item,
                home: category,
            });
        }
        item
    }

    fn unassign(&self, tx: &mut Tx<'_>, item: Item) -> Result<Item, UnassignRefusal> {
        let mut memberships = tx.memberships();
        let id = memberships
            .find_by_item(&item)
            .ok_or(UnassignRefusal::ItemNotCategorized)?;
        let _ = memberships.remove(id);
        Ok(item)
    }

    fn delete_category(&self, tx: &mut Tx<'_>, category: CategoryId) -> CategoryId {
        let mut memberships = tx.memberships();
        let ids: Vec<_> = memberships.by_home(category).collect();
        for id in ids {
            let _ = memberships.remove(id);
        }
        let _ = tx.categories().remove(category);
        category
    }
}

impl Queries for Categorizing {
    fn get_category(&self, tx: &ReadTx<'_>, item: Item) -> Option<GetCategoryRow> {
        let Home {
            category,
            name,
            description,
        } = self.get_home(tx, item)?;
        Some(GetCategoryRow {
            category,
            name,
            description,
        })
    }

    fn get_category_detail(
        &self,
        tx: &ReadTx<'_>,
        category: CategoryId,
    ) -> Option<GetCategoryDetailRow> {
        let categories = tx.categories();
        let row = categories.get(category)?;
        Some(GetCategoryDetailRow {
            name: row.name().clone(),
            description: row.description().clone(),
        })
    }

    fn get_home(&self, tx: &ReadTx<'_>, item: Item) -> Option<Home> {
        let memberships = tx.memberships();
        let category = *memberships.get(memberships.find_by_item(&item)?)?.home();
        let GetCategoryDetailRow { name, description } = self.get_category_detail(tx, category)?;
        Some(Home {
            category,
            name,
            description,
        })
    }

    fn get_items(&self, tx: &ReadTx<'_>, category: CategoryId) -> Vec<Item> {
        let memberships = tx.memberships();
        memberships
            .by_home(category)
            .filter_map(|id| memberships.get(id).map(|row| *row.item()))
            .collect()
    }

    fn get_all_categories(&self, tx: &ReadTx<'_>) -> Vec<GetAllCategoriesRow> {
        let categories = tx.categories();
        categories
            .iter()
            .filter_map(|category| {
                let row = categories.get(category)?;
                Some(GetAllCategoriesRow {
                    category,
                    name: row.name().clone(),
                    description: row.description().clone(),
                })
            })
            .collect()
    }
}
