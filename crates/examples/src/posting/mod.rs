pub mod values;

include!(concat!(env!("OUT_DIR"), "/posting.rs"));

pub struct Posting;

impl Actions for Posting {
    fn create(&self, tx: &mut Tx<'_>, author: Author, body: values::Body) -> PostId {
        tx.posts().add(Post { author, body })
    }

    fn edit(&self, tx: &mut Tx<'_>, post: PostId, body: values::Body) {
        tx.posts().set_body(post, body);
    }
}

impl Queries for Posting {
    fn post_details(&self, tx: &ReadTx<'_>, post: PostId) -> Option<PostDetailsRow> {
        let posts = tx.posts();
        let row = posts.get(post)?;
        Some(PostDetailsRow {
            author: *row.author(),
            body: row.body().clone(),
        })
    }

    fn body_of(&self, tx: &ReadTx<'_>, post: PostId) -> values::Body {
        tx.posts()
            .get(post)
            .map_or_else(|| values::Body(String::new()), |row| row.body().clone())
    }

    fn posts(&self, tx: &ReadTx<'_>) -> Vec<PostsRow> {
        let posts = tx.posts();
        posts
            .iter()
            .filter_map(|post| {
                let row = posts.get(post)?;
                Some(PostsRow {
                    post,
                    author: *row.author(),
                    body: row.body().clone(),
                })
            })
            .collect()
    }
}
