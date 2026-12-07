include!(concat!(env!("OUT_DIR"), "/app.rs"));
#[cfg(test)]
mod tests;

impl Computations for crate::Computing {
    fn label_for(
        &self,
        _: crate::posting::values::Body,
        _: engine::Time,
    ) -> crate::categorizing::values::Name {
        crate::categorizing::values::Name("Featured".into())
    }
}

impl CodeViews for crate::Computing {
    fn body_using_code(
        &self,
        reads: BodyUsingCodeReads<'_>,
        post: PostingPostId,
    ) -> Result<BodyUsingCodeRow, NotFound> {
        let post = crate::posting::PostId::from_ref(post.into());
        Ok(BodyUsingCodeRow {
            body: reads.posting().body_of(post)?,
        })
    }

    fn category_posts(
        &self,
        reads: CategoryPostsReads<'_>,
        category: TopicsCategoryId,
    ) -> Result<Vec<CategoryPostsRow>, NotFound> {
        let category = crate::categorizing::CategoryId::from_ref(category.into());
        let topics = reads.topics();
        let posting = reads.posting();
        let items = topics.items(category);
        Ok(posting
            .posts()
            .into_iter()
            .filter(|row| items.contains(&crate::categorizing::Item::bind(row.post.into())))
            .map(|row| CategoryPostsRow {
                post: PostingPostId::from_ref(row.post.into()),
            })
            .collect())
    }
}
