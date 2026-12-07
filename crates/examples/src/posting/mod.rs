pub mod values;

include!(concat!(env!("OUT_DIR"), "/posting.rs"));

pub struct Posting;

impl Actions for Posting {
    fn create(&self, tx: &mut Tx<'_>, author: Author, body: values::Body) -> PostId {
        if body.0 == "ghost" {
            return tx.posts().reserve();
        }
        tx.posts().add(Post { author, body })
    }

    fn edit(&self, tx: &mut Tx<'_>, post: PostId, body: values::Body) {
        tx.posts().set_body(post, body);
    }

    fn replace_body(&self, tx: &mut Tx<'_>, post: PostId, body: values::Body) {
        tx.posts().set_body(post, body);
    }

    fn count_choices(&self, _: &mut Tx<'_>, choices: Vec<values::Count>) -> CountChoicesOutput {
        CountChoicesOutput {
            size: choices.len(),
            choices,
        }
    }

    fn delete(&self, tx: &mut Tx<'_>, post: PostId) {
        let _ = tx.posts().remove(post);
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

    fn broken_optional(&self, tx: &ReadTx<'_>, post: PostId) -> Option<PostId> {
        let posts = tx.posts();
        Some(PostId::from_ref((*posts.get(post)?.author()).into()))
    }

    fn posts(&self, tx: &ReadTx<'_>) -> Vec<PostsRow> {
        let posts = tx.posts();
        posts
            .iter()
            .filter_map(|post| {
                let row = posts.get(post)?;
                Some(PostsRow {
                    post: if row.body().0 == "broken rows" {
                        PostId::from_ref((*row.author()).into())
                    } else {
                        post
                    },
                    author: *row.author(),
                    body: row.body().clone(),
                })
            })
            .collect()
    }
}
