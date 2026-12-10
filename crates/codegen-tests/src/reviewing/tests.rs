use engine::{Failure, Fault, Origin, Store};

use super::{values::Rating, *};

#[test]
fn item_lookups_follow_writes_and_rollback() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let items = Origin::new(&mut store).unwrap();
    let reviewers = Origin::new(&mut store).unwrap();
    let (item, other, first, second, reviewer) = store
        .startup(0, 0, |flow| {
            let item = Item::bind(items.allocate(flow)?);
            let other = Item::bind(items.allocate(flow)?);
            let a = Reviewer::bind(reviewers.allocate(flow)?);
            let b = Reviewer::bind(reviewers.allocate(flow)?);
            let mut tx = state.tx(flow)?;
            let mut reviews = tx.reviews();
            let first = reviews.append(review(item, a, 5));
            let second = reviews.append(review(item, b, 3));
            assert_eq!(reviews.by_item(item).collect::<Vec<_>>(), [first, second]);
            Ok::<_, Fault>((item, other, first, second, b))
        })
        .unwrap();

    assert_eq!(
        store.flow(1, 0, |flow| {
            let mut tx = state.tx(flow).unwrap();
            let mut reviews = tx.reviews();
            reviews.set_item(first, other);
            assert!(reviews.remove(second));
            let added = reviews.append(review(other, reviewer, 1));
            assert_eq!(reviews.by_item(item).next(), None);
            assert_eq!(reviews.by_item(other).collect::<Vec<_>>(), [first, added]);
            let read = state.read_tx(flow).unwrap();
            assert_eq!(Reviewing.average(&read, other), Some(Rating(3)));
            Err::<(), _>("refused")
        }),
        Err(Failure::Refused("refused"))
    );

    store
        .flow(2, 0, |flow| {
            let read = state.read_tx(flow)?;
            assert_eq!(read.reviews().by_item(other).next(), None);
            let rows = Reviewing.reviews(&read, item);
            assert_eq!(
                rows.iter().map(|row| row.review).collect::<Vec<_>>(),
                [first, second]
            );
            assert_eq!(Reviewing.average(&read, item), Some(Rating(4)));
            let mut tx = state.tx(flow)?;
            tx.reviews().set_item(first, other);
            assert!(tx.reviews().remove(second));
            Ok::<_, Fault>(())
        })
        .unwrap();
    store
        .flow(3, 0, |flow| {
            let read = state.read_tx(flow)?;
            assert_eq!(read.reviews().by_item(other).collect::<Vec<_>>(), [first]);
            assert_eq!(Reviewing.average(&read, item), None);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_seq_subset_keeps_its_own_order_when_its_parent_moves() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let items = Origin::new(&mut store).unwrap();
    let reviewers = Origin::new(&mut store).unwrap();
    store
        .startup(0, 0, |flow| {
            let item = Item::bind(items.allocate(flow)?);
            let a = Reviewer::bind(reviewers.allocate(flow)?);
            let b = Reviewer::bind(reviewers.allocate(flow)?);
            let mut tx = state.tx(flow)?;
            let first = tx.reviews().append(review(item, a, 5));
            let second = tx.reviews().append(review(item, b, 3));
            tx.pinned_reviews().append(first);
            tx.pinned_reviews().append(second);
            assert!(tx.reviews().move_before(second, first));
            assert!(tx.reviews().by_item(item).eq([second, first]));
            assert!(tx.pinned_reviews().iter().eq([first, second]));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

fn review(item: Item, reviewer: Reviewer, rating: u8) -> Review {
    Review {
        item,
        reviewer,
        rating: Rating(rating),
        note: None,
    }
}
