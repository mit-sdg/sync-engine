pub mod values;

include!(concat!(env!("OUT_DIR"), "/bookmarking.rs"));

use values::{Boolean, Time};

/// Private lists of saved items.
pub struct Bookmarking;

impl Actions for Bookmarking {
    fn save(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        item: Item,
        at: Time,
    ) -> Result<BookmarkId, SaveRefusal> {
        let mut bookmarks = tx.bookmarks();
        if bookmarks.find_by_user_and_item(&user, &item).is_some() {
            return Err(SaveRefusal::BookmarkAlreadyExists);
        }
        Ok(bookmarks.add(Bookmark {
            user,
            item,
            saved_at: at,
        }))
    }

    fn unsave(&self, tx: &mut Tx<'_>, user: User, item: Item) -> Result<(), UnsaveRefusal> {
        let mut bookmarks = tx.bookmarks();
        let id = bookmarks
            .find_by_user_and_item(&user, &item)
            .ok_or(UnsaveRefusal::BookmarkNotFound)?;
        let _ = bookmarks.remove(id);
        Ok(())
    }

    fn clear_item(&self, tx: &mut Tx<'_>, item: Item) -> Item {
        let mut bookmarks = tx.bookmarks();
        let ids: Vec<_> = bookmarks.by_item(item).collect();
        for id in ids {
            let _ = bookmarks.remove(id);
        }
        item
    }
}

impl Queries for Bookmarking {
    fn get_bookmark(&self, tx: &ReadTx<'_>, user: User, item: Item) -> Option<BookmarkId> {
        tx.bookmarks().find_by_user_and_item(&user, &item)
    }

    fn get_saved(&self, tx: &ReadTx<'_>, user: User) -> Vec<GetSavedRow> {
        let bookmarks = tx.bookmarks();
        let mut rows: Vec<_> = bookmarks
            .by_user(user)
            .filter_map(|id| bookmarks.get(id))
            .map(|row| GetSavedRow {
                item: *row.item(),
                saved_at: *row.saved_at(),
            })
            .collect();
        rows.sort_by_key(|row| row.saved_at);
        rows.reverse();
        rows
    }

    fn is_saved(&self, tx: &ReadTx<'_>, user: User, item: Item) -> Boolean {
        tx.bookmarks().find_by_user_and_item(&user, &item).is_some()
    }
}
