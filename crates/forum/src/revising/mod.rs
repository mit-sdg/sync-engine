pub mod values;

include!(concat!(env!("OUT_DIR"), "/revising.rs"));

use values::{Content, Number, Time};

/// Numbered item revisions.
pub struct Revising;

impl Actions for Revising {
    fn record(&self, tx: &mut Tx<'_>, item: Item, content: Content, at: Time) -> RecordOutput {
        let mut revisions = tx.revisions();
        let number = revisions
            .by_item(item)
            .filter_map(|id| Some(*revisions.get(id)?.number()))
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let revision = revisions.add(Revision {
            item,
            number,
            content,
            saved_at: at,
        });
        RecordOutput { revision, number }
    }

    fn clear_item(&self, tx: &mut Tx<'_>, item: Item) -> Item {
        let mut revisions = tx.revisions();
        let ids: Vec<_> = revisions.by_item(item).collect();
        for id in ids {
            let _ = revisions.remove(id);
        }
        item
    }
}

impl Queries for Revising {
    fn get_revisions(&self, tx: &ReadTx<'_>, item: Item) -> Vec<GetRevisionsRow> {
        let revisions = tx.revisions();
        let mut rows: Vec<_> = revisions
            .by_item(item)
            .filter_map(|revision| {
                let row = revisions.get(revision)?;
                Some(GetRevisionsRow {
                    revision,
                    number: *row.number(),
                    content: row.content().clone(),
                    saved_at: *row.saved_at(),
                })
            })
            .collect();
        rows.sort_unstable_by_key(|row| row.number);
        rows
    }

    fn get_revision(&self, tx: &ReadTx<'_>, item: Item, number: Number) -> Option<GetRevisionRow> {
        let revisions = tx.revisions();
        let revision = revisions.find_by_item_and_number(&item, &number)?;
        let row = revisions.get(revision)?;
        Some(GetRevisionRow {
            revision,
            number,
            content: row.content().clone(),
            saved_at: *row.saved_at(),
        })
    }

    fn get_latest(&self, tx: &ReadTx<'_>, item: Item) -> Option<GetLatestRow> {
        let revisions = tx.revisions();
        let (revision, row) = revisions
            .by_item(item)
            .filter_map(|id| Some((id, revisions.get(id)?)))
            .max_by_key(|(_, row)| *row.number())?;
        Some(GetLatestRow {
            revision,
            number: *row.number(),
            content: row.content().clone(),
            saved_at: *row.saved_at(),
        })
    }
}
