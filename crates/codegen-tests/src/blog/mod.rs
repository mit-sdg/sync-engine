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
    fn broken_code_read(
        &self,
        reads: BrokenCodeReadReads<'_>,
        post: PostingPostId,
    ) -> Result<BrokenCodeReadRow, NotFound> {
        let post = crate::posting::PostId::from_ref(post.into());
        let posting = reads.posting();
        assert!(posting.broken_optional(post).is_none());
        Ok(BrokenCodeReadRow {
            body: posting.body_of(post)?,
        })
    }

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

/// Direct calls take the identity types of this application.
///
/// ```compile_fail,E0308
/// use codegen_tests::blog::{AccountingUserId, Direct};
/// fn wrong_kind(d: Direct<'_, '_>, user: AccountingUserId) {
///     let _ = d.publishing.draft(user);
/// }
/// ```
pub struct DirectCallExample;

const _: fn() = || {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<App>();
};

/// A request registered for shared access cannot call a generated write.
///
/// ```compile_fail,E0596
/// use codegen_tests::blog::{App, RegisterInput};
/// use engine::{Reply, Request, wire::Shape};
///
/// let _ = Request::<App>::read("wrong", "/wrong", &[], Shape::Null, Shape::Null,
///     |app, now, seed, _| {
///         let _ = app.register(now, seed, RegisterInput { name: codegen_tests::accounting::values::Name("ari".into()) });
///         Reply::Answered(engine::wire::Value::Null)
///     });
/// ```
pub struct ReadRequestExample;
