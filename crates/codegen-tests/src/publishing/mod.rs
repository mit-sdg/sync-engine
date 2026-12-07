pub mod values;

include!(concat!(env!("OUT_DIR"), "/publishing.rs"));

/// Publishing's actions and queries.
///
/// Implementations must provide every declared action.
///
/// ```compile_fail,E0046
/// use codegen_tests::publishing::Actions;
/// struct Incomplete;
/// impl Actions for Incomplete {}
/// ```
///
/// Queries cannot change state.
///
/// ```compile_fail,E0599
/// use codegen_tests::publishing::{Item, PublishedRow, Queries, ReadTx, Status};
/// struct Writer;
/// impl Queries for Writer {
///     fn status(&self, tx: &ReadTx<'_>, item: Item) -> Option<Status> {
///         tx.items().remove(item);
///         None
///     }
///     fn published(&self, _: &ReadTx<'_>) -> Vec<PublishedRow> {
///         Vec::new()
///     }
/// }
/// ```
pub struct Publishing;

impl Actions for Publishing {
    fn draft(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), DraftRefusal> {
        let mut items = tx.items();
        if items.contains(item) {
            return Err(DraftRefusal::AlreadyKnown);
        }
        items.set(
            item,
            ItemFields {
                status: ItemStatus::Draft,
            },
        );
        Ok(())
    }

    fn reset_draft(&self, tx: &mut Tx<'_>, item: Item) {
        tx.items().set(
            item,
            ItemFields {
                status: ItemStatus::Draft,
            },
        );
    }

    fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal> {
        let published_at = tx.now();
        let mut items = tx.items();
        if !matches!(
            items.get(item).as_ref().map(ItemFieldsView::status),
            Some(ItemStatus::Draft)
        ) {
            return Err(PublishRefusal::NotADraft);
        }
        items.set_status(item, ItemStatus::Published { published_at });
        Ok(published_at)
    }

    fn archive(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), ArchiveRefusal> {
        let mut items = tx.items();
        if !matches!(
            items.get(item).as_ref().map(ItemFieldsView::status),
            Some(ItemStatus::Published { .. })
        ) {
            return Err(ArchiveRefusal::NotPublished);
        }
        items.set_status(item, ItemStatus::Archived);
        Ok(())
    }
}

impl Queries for Publishing {
    fn status(&self, tx: &ReadTx<'_>, item: Item) -> Option<Status> {
        Some(tx.items().get(item)?.status().kind())
    }

    fn published(&self, tx: &ReadTx<'_>) -> Vec<PublishedRow> {
        let items = tx.items();
        items
            .published()
            .filter_map(|item| {
                let ItemStatus::Published { published_at } = items.get(item)?.status() else {
                    return None;
                };
                Some(PublishedRow {
                    item,
                    published_at: *published_at,
                })
            })
            .collect()
    }
}
