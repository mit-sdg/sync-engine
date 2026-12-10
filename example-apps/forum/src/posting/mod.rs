pub mod values;

include!(concat!(env!("OUT_DIR"), "/posting.rs"));

use std::{cmp::Reverse, collections::HashSet};

use engine::Ref;
use values::{Boolean, Content, Handle};

/// Posts and their mentions.
pub struct Posting;

impl Actions for Posting {
    fn create(&self, tx: &mut Tx<'_>, author: Author, content: Content) -> PostId {
        let at = tx.now();
        tx.posts().add(Post {
            author,
            content,
            created_at: at,
            edited_at: None,
        })
    }

    fn edit(&self, tx: &mut Tx<'_>, post: PostId, content: Content) {
        let at = tx.now();
        let mut posts = tx.posts();
        posts.set_content(post, content);
        posts.set_edited_at(post, Some(at));
    }

    fn delete(&self, tx: &mut Tx<'_>, post: PostId) {
        let mut posts = tx.posts();
        if !posts.remove(post) {
            // Raw trait calls do not yet have the composition membership check.
            posts.set_edited_at(post, None);
        }
    }
}

impl Queries for Posting {
    fn get_post(&self, tx: &ReadTx<'_>, post: PostId) -> Option<GetPostRow> {
        let posts = tx.posts();
        let row = posts.get(post)?;
        Some(GetPostRow {
            author: *row.author(),
            content: row.content().clone(),
            created_at: *row.created_at(),
            edited_at: *row.edited_at(),
        })
    }

    fn get_by_author(&self, tx: &ReadTx<'_>, author: Author) -> Vec<PostId> {
        let posts = tx.posts();
        let mut rows: Vec<_> = posts
            .by_author(author)
            .filter_map(|id| Some((id, *posts.get(id)?.created_at())))
            .collect();
        rows.sort_unstable_by_key(|&(id, at)| Reverse((at, Ref::from(id))));
        rows.into_iter().map(|(id, _)| id).collect()
    }

    fn get_mentions(&self, tx: &ReadTx<'_>, post: PostId) -> Vec<Handle> {
        let posts = tx.posts();
        let Some(row) = posts.get(post) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        mentions(&row.content().0)
            .filter(|&handle| seen.insert(handle))
            .map(|handle| Handle(handle.into()))
            .collect()
    }

    fn is_mentioned(&self, tx: &ReadTx<'_>, post: PostId, handle: Handle) -> Boolean {
        Boolean(
            tx.posts()
                .get(post)
                .is_some_and(|row| mentions(&row.content().0).any(|name| name == handle.0)),
        )
    }
}

fn mentions(content: &str) -> impl Iterator<Item = &str> {
    content.match_indices('@').filter_map(|(start, _)| {
        let tail = &content[start + 1..];
        let end = tail
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(tail.len());
        (end != 0).then_some(&tail[..end])
    })
}
