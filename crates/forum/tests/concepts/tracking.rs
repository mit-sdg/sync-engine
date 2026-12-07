use engine::{Failure, Store};
use forum::tracking::{
    Actions, Item, MarkSeenRefusal, Queries, RegisterRefusal, Scope, State, Tracking, User,
};

use super::{outside, run};

fn setup() -> (Store, State, [User; 2], [Item; 4], [Scope; 3]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let users = outside(&mut store).map(User::bind);
    let items = outside(&mut store).map(Item::bind);
    let scopes = outside(&mut store).map(Scope::bind);
    (store, state, users, items, scopes)
}

#[test]
fn register_places_items_in_their_scope_in_registration_order() {
    let (mut store, state, _, [second, first, third, _], [algebra, biology, _]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        assert_eq!(Tracking.register(&mut tx, first, algebra), Ok(first));
        Tracking.register(&mut tx, second, algebra).unwrap();
        Tracking.register(&mut tx, third, biology).unwrap();
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Tracking.in_scope(&read, algebra), [first, second]);
    });
}

#[test]
fn register_refuses_an_item_already_tracked_even_in_a_different_scope() {
    let (mut store, state, _, [first, ..], [algebra, biology, _]) = setup();
    run(&mut store, 0, |flow| {
        Tracking
            .register(&mut state.tx(flow).unwrap(), first, algebra)
            .unwrap();
    });
    assert_eq!(
        store.flow(0, 0, |flow| Tracking.register(
            &mut state.tx(flow).unwrap(),
            first,
            biology
        )),
        Err(Failure::Refused(RegisterRefusal::ItemAlreadyRegistered))
    );
}

#[test]
fn unregister_removes_an_item_and_is_idempotent() {
    let (mut store, state, _, [first, ..], [algebra, ..]) = setup();
    run(&mut store, 0, |flow| {
        Tracking
            .register(&mut state.tx(flow).unwrap(), first, algebra)
            .unwrap();
        for _ in 0..2 {
            assert_eq!(
                Tracking.unregister(&mut state.tx(flow).unwrap(), first),
                first
            );
            assert!(
                Tracking
                    .in_scope(&state.read_tx(flow).unwrap(), algebra)
                    .is_empty()
            );
        }
    });
}

#[test]
fn unread_lists_unseen_items_in_registration_order_and_only_in_scope() {
    let (mut store, state, [bob, _], [r2, p1, r1, other], [a, b, empty]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (item, scope) in [(p1, a), (r1, a), (r2, a), (other, b)] {
            Tracking.register(&mut tx, item, scope).unwrap();
        }
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Tracking.get_unread(&read, bob, a), [p1, r1, r2]);
        assert_eq!(Tracking.get_unread_count(&read, bob, a), 3);
        assert!(Tracking.get_unread(&read, bob, empty).is_empty());
        assert_eq!(Tracking.get_unread_count(&read, bob, empty), 0);
    });
}

#[test]
fn mark_seen_only_affects_the_reader_and_refuses_duplicates_and_unregistered_items() {
    let (mut store, state, [bob, ada], [p1, r1, ghost, _], [scope, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Tracking.register(&mut tx, p1, scope).unwrap();
        Tracking.register(&mut tx, r1, scope).unwrap();
        assert_eq!(Tracking.mark_seen(&mut tx, bob, p1), Ok(p1));
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Tracking.get_unread(&read, bob, scope), [r1]);
        assert_eq!(Tracking.get_unread_count(&read, bob, scope), 1);
        assert_eq!(Tracking.get_unread_count(&read, ada, scope), 2);
    });
    for (item, refusal) in [
        (p1, MarkSeenRefusal::ItemAlreadySeen),
        (ghost, MarkSeenRefusal::ItemNotRegistered),
    ] {
        assert_eq!(
            store.flow(0, 0, |flow| Tracking.mark_seen(
                &mut state.tx(flow).unwrap(),
                bob,
                item
            )),
            Err(Failure::Refused(refusal))
        );
    }
}

#[test]
fn mark_all_seen_only_sweeps_the_scope_and_is_idempotent() {
    let (mut store, state, [bob, ada], [p1, r1, other, _], [a, b, _]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (item, scope) in [(p1, a), (r1, a), (other, b)] {
            Tracking.register(&mut tx, item, scope).unwrap();
        }
        Tracking.mark_seen(&mut tx, bob, p1).unwrap();
        for _ in 0..2 {
            assert_eq!(
                Tracking.mark_all_seen(&mut state.tx(flow).unwrap(), bob, a),
                bob
            );
            let read = state.read_tx(flow).unwrap();
            assert_eq!(Tracking.get_unread_count(&read, bob, a), 0);
            assert_eq!(Tracking.get_unread_count(&read, bob, b), 1);
            assert_eq!(Tracking.get_unread_count(&read, ada, a), 2);
        }
    });
}

#[test]
fn unregister_clears_the_items_seen_marks_before_it_is_registered_again() {
    let (mut store, state, [bob, ada], [first, second, ..], [scope, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Tracking.register(&mut tx, first, scope).unwrap();
        Tracking.register(&mut tx, second, scope).unwrap();
        Tracking.mark_seen(&mut tx, bob, first).unwrap();
        Tracking.mark_seen(&mut tx, ada, first).unwrap();
        Tracking.mark_seen(&mut tx, ada, second).unwrap();
        Tracking.unregister(&mut tx, first);
        Tracking.register(&mut tx, first, scope).unwrap();
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Tracking.in_scope(&read, scope), [second, first]);
        assert_eq!(Tracking.get_unread(&read, bob, scope), [second, first]);
        assert_eq!(Tracking.get_unread_count(&read, ada, scope), 1);
        assert_eq!(Tracking.get_unread(&read, ada, scope), [first]);
    });
}
