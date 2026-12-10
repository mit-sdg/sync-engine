use engine::{Failure, Store, Time};
use forum::bookmarking::{
    Actions, Bookmarking, Item, Queries, SaveRefusal, State, UnsaveRefusal, User,
};

use super::{outside, run};

fn setup() -> (Store, State, [User; 3], [Item; 4]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let users = outside(&mut store).map(User::bind);
    let items = outside(&mut store).map(Item::bind);
    (store, state, users, items)
}

#[test]
fn users_can_save_the_same_item_in_private_lists() {
    let (mut store, state, [ada, bob, cal], [first, ..]) = setup();
    run(&mut store, 10, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let one = Bookmarking.save(&mut tx, ada, first).unwrap();
        let two = Bookmarking.save(&mut tx, bob, first).unwrap();
        assert_ne!(one, two);
        assert!(tx.bookmarks().contains(one));
        let read = state.read_tx(flow).unwrap();
        assert!(Bookmarking.is_saved(&read, ada, first).0);
        assert!(Bookmarking.is_saved(&read, bob, first).0);
        assert!(!Bookmarking.is_saved(&read, cal, first).0);
        let rows = Bookmarking.get_saved(&read, ada);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].item, rows[0].saved_at), (first, Time(10)));
        assert!(Bookmarking.get_saved(&read, cal).is_empty());
    });
}

#[test]
fn duplicate_bookmarks_are_refused() {
    let (mut store, state, [ada, ..], [first, ..]) = setup();
    run(&mut store, 0, |flow| {
        Bookmarking
            .save(&mut state.tx(flow).unwrap(), ada, first)
            .unwrap();
    });
    assert_eq!(
        store.flow(0, 0, |flow| Bookmarking.save(
            &mut state.tx(flow).unwrap(),
            ada,
            first
        )),
        Err(Failure::Refused(SaveRefusal::BookmarkAlreadyExists))
    );
}

#[test]
fn unsave_removes_only_the_named_bookmark_and_refuses_repetition() {
    let (mut store, state, [ada, ..], [first, second, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Bookmarking.save(&mut tx, ada, first).unwrap();
        Bookmarking.save(&mut tx, ada, second).unwrap();
        assert_eq!(Bookmarking.unsave(&mut tx, ada, first), Ok(()));
        let read = state.read_tx(flow).unwrap();
        let rows: Vec<_> = Bookmarking
            .get_saved(&read, ada)
            .into_iter()
            .map(|row| row.item)
            .collect();
        assert_eq!(rows, [second]);
    });
    assert_eq!(
        store.flow(0, 0, |flow| Bookmarking.unsave(
            &mut state.tx(flow).unwrap(),
            ada,
            first
        )),
        Err(Failure::Refused(UnsaveRefusal::BookmarkNotFound))
    );
}

#[test]
fn saved_items_are_newest_first_with_no_order_required_for_ties() {
    let (mut store, state, [ada, ..], [first, second, third, fourth]) = setup();
    for (item, at) in [(first, 10), (second, 20), (fourth, 20), (third, 30)] {
        run(&mut store, at, |flow| {
            Bookmarking
                .save(&mut state.tx(flow).unwrap(), ada, item)
                .unwrap();
        });
    }
    run(&mut store, 30, |flow| {
        let read = state.read_tx(flow).unwrap();
        let rows: Vec<_> = Bookmarking
            .get_saved(&read, ada)
            .into_iter()
            .map(|row| (row.item, row.saved_at))
            .collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], (third, Time(30)));
        assert_eq!(rows[3], (first, Time(10)));
        assert!(rows[1..3].contains(&(second, Time(20))));
        assert!(rows[1..3].contains(&(fourth, Time(20))));
    });
}

#[test]
fn clear_item_reaches_all_users_and_is_idempotent() {
    let (mut store, state, [ada, bob, _], [first, second, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (user, item) in [(ada, first), (bob, first), (ada, second)] {
            Bookmarking.save(&mut tx, user, item).unwrap();
        }
        for _ in 0..2 {
            Bookmarking.clear_item(&mut state.tx(flow).unwrap(), first);
            let read = state.read_tx(flow).unwrap();
            assert!(!Bookmarking.is_saved(&read, ada, first).0);
            assert!(!Bookmarking.is_saved(&read, bob, first).0);
            let rows: Vec<_> = Bookmarking
                .get_saved(&read, ada)
                .into_iter()
                .map(|row| row.item)
                .collect();
            assert_eq!(rows, [second]);
        }
    });
}
