pub mod values;

include!(concat!(env!("OUT_DIR"), "/reviewing.rs"));

#[cfg(test)]
mod tests;

pub struct Reviewing;

impl Queries for Reviewing {
    fn reviews(&self, tx: &ReadTx<'_>, item: Item) -> Vec<ReviewsRow> {
        let reviews = tx.reviews();
        reviews
            .by_item(item)
            .filter_map(|review| {
                let row = reviews.get(review)?;
                Some(ReviewsRow {
                    review,
                    reviewer: *row.reviewer(),
                    rating: row.rating().clone(),
                })
            })
            .collect()
    }

    fn pinned(&self, tx: &ReadTx<'_>) -> Vec<ReviewId> {
        tx.pinned_reviews().iter().collect()
    }

    fn average(&self, tx: &ReadTx<'_>, item: Item) -> Option<values::Rating> {
        let reviews = tx.reviews();
        let (sum, count) = reviews
            .by_item(item)
            .filter_map(|id| reviews.get(id))
            .fold((0u128, 0), |(sum, count), row| {
                (sum + u128::from(row.rating().0), count + 1)
            });
        u8::try_from(sum.checked_div(count)?)
            .ok()
            .map(values::Rating)
    }
}
