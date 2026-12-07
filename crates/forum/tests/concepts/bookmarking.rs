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
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let one = Bookmarking.save(&mut tx, ada, first, Time(10)).unwrap();
        let two = Bookmarking.save(&mut tx, bob, first, Time(10)).unwrap();
        assert_ne!(one, two);
        assert!(tx.bookmarks().contains(one));
        let read = state.read_tx(flow).unwrap();
        assert!(Bookmarking.is_saved(&read, ada, first));
        assert!(Bookmarking.is_saved(&read, bob, first));
        assert!(!Bookmarking.is_saved(&read, cal, first));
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
            .save(&mut state.tx(flow).unwrap(), ada, first, Time(10))
            .unwrap();
    });
    assert_eq!(
        store.flow(0, 0, |flow| Bookmarking.save(
            &mut state.tx(flow).unwrap(),
            ada,
            first,
            Time(20)
        )),
        Err(Failure::Refused(SaveRefusal::BookmarkAlreadyExists))
    );
}

#[test]
fn unsave_removes_only_the_named_bookmark_and_refuses_repetition() {
    let (mut store, state, [ada, ..], [first, second, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let id = Bookmarking.save(&mut tx, ada, first, Time(10)).unwrap();
        Bookmarking.save(&mut tx, ada, second, Time(20)).unwrap();
        assert_eq!(Bookmarking.unsave(&mut tx, ada, first), Ok(id));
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
fn saved_items_are_newest_first_then_latest_save_first() {
    let (mut store, state, [ada, ..], [first, second, third, fourth]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (item, at) in [(first, 10), (second, 20), (third, 30), (fourth, 20)] {
            Bookmarking.save(&mut tx, ada, item, Time(at)).unwrap();
        }
        let read = state.read_tx(flow).unwrap();
        let rows: Vec<_> = Bookmarking
            .get_saved(&read, ada)
            .into_iter()
            .map(|row| (row.item, row.saved_at))
            .collect();
        assert_eq!(
            rows,
            [
                (third, Time(30)),
                (fourth, Time(20)),
                (second, Time(20)),
                (first, Time(10))
            ]
        );
    });
}

#[test]
fn clear_item_reaches_all_users_and_is_idempotent() {
    let (mut store, state, [ada, bob, _], [first, second, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (user, item) in [(ada, first), (bob, first), (ada, second)] {
            Bookmarking.save(&mut tx, user, item, Time(10)).unwrap();
        }
        for _ in 0..2 {
            assert_eq!(
                Bookmarking.clear_item(&mut state.tx(flow).unwrap(), first),
                first
            );
            let read = state.read_tx(flow).unwrap();
            assert!(!Bookmarking.is_saved(&read, ada, first));
            assert!(!Bookmarking.is_saved(&read, bob, first));
            let rows: Vec<_> = Bookmarking
                .get_saved(&read, ada)
                .into_iter()
                .map(|row| row.item)
                .collect();
            assert_eq!(rows, [second]);
        }
    });
}
