pub mod values;

include!(concat!(env!("OUT_DIR"), "/trashing.rs"));

use values::{Boolean, Time};

/// Trash records for items.
pub struct Trashing;

impl Actions for Trashing {
    fn trash(&self, tx: &mut Tx<'_>, item: Item, by: User, at: Time) -> Result<Item, TrashRefusal> {
        let mut items = tx.items();
        if items.contains(item) {
            return Err(TrashRefusal::ItemAlreadyTrashed);
        }
        items.set(
            item,
            ItemFields {
                trashed_by: by,
                trashed_at: at,
            },
        );
        Ok(item)
    }

    fn restore(&self, tx: &mut Tx<'_>, item: Item) -> Result<Item, RestoreRefusal> {
        tx.items()
            .remove(item)
            .then_some(item)
            .ok_or(RestoreRefusal::ItemNotTrashed)
    }

    fn purge(&self, tx: &mut Tx<'_>, item: Item) -> Result<Item, PurgeRefusal> {
        tx.items()
            .remove(item)
            .then_some(item)
            .ok_or(PurgeRefusal::ItemNotTrashed)
    }
}

impl Queries for Trashing {
    fn is_trashed(&self, tx: &ReadTx<'_>, item: Item) -> Boolean {
        tx.items().contains(item)
    }

    fn get_trashed(&self, tx: &ReadTx<'_>) -> Vec<GetTrashedRow> {
        let items = tx.items();
        items
            .iter()
            .filter_map(|item| {
                let row = items.get(item)?;
                Some(GetTrashedRow {
                    item,
                    trashed_by: *row.trashed_by(),
                    trashed_at: *row.trashed_at(),
                })
            })
            .collect()
    }
}
