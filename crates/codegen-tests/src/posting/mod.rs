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
    fn post_details(&self, _: &ReadTx<'_>, post: PostView<'_>) -> Option<PostDetailsRow> {
        Some(PostDetailsRow {
            author: *post.author(),
            body: post.body().clone(),
        })
    }

    fn body_of(&self, _: &ReadTx<'_>, post: PostView<'_>) -> values::Body {
        post.body().clone()
    }

    fn body_or_empty(&self, _: &ReadTx<'_>, post: Option<PostView<'_>>) -> Option<values::Body> {
        Some(post.map_or_else(|| values::Body(String::new()), |post| post.body().clone()))
    }

    fn bodies(
        &self,
        _: &ReadTx<'_>,
        first: PostView<'_>,
        second: PostView<'_>,
    ) -> Option<BodiesRow> {
        Some(BodiesRow {
            first_body: first.body().clone(),
            second_body: second.body().clone(),
        })
    }

    fn broken_optional(&self, _: &ReadTx<'_>, post: PostView<'_>) -> Option<PostId> {
        Some(PostId::from_ref((*post.author()).into()))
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
