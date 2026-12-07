use engine::{Failure, Store, Time};
use forum::subscribing::{
    Actions, Person, Queries, State, SubscribeRefusal, Subscribing, Target, UnsubscribeRefusal,
};

use super::{outside, run};

fn setup() -> (Store, State, [Person; 2], [Target; 3]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let people = outside(&mut store).map(Person::bind);
    let targets = outside(&mut store).map(Target::bind);
    (store, state, people, targets)
}

#[test]
fn subscribers_are_listed_in_subscription_order() {
    let (mut store, state, [noah, mara], [thread, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = Subscribing
            .subscribe(&mut tx, mara, thread, Time(20))
            .unwrap();
        let second = Subscribing
            .subscribe(&mut tx, noah, thread, Time(10))
            .unwrap();
        assert_ne!(first, second);
        assert!(tx.subscriptions().contains(first));
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Subscribing.get_subscribers(&read, thread), [mara, noah]);
    });
}

#[test]
fn duplicate_subscription_is_refused() {
    let (mut store, state, [mara, _], [thread, ..]) = setup();
    run(&mut store, 0, |flow| {
        Subscribing
            .subscribe(&mut state.tx(flow).unwrap(), mara, thread, Time(10))
            .unwrap();
    });
    assert_eq!(
        store.flow(0, 0, |flow| Subscribing.subscribe(
            &mut state.tx(flow).unwrap(),
            mara,
            thread,
            Time(20)
        )),
        Err(Failure::Refused(SubscribeRefusal::AlreadySubscribed))
    );
}

#[test]
fn unsubscribe_removes_only_that_subscription_and_a_second_drop_is_refused() {
    let (mut store, state, [mara, _], [first, second, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let id = Subscribing
            .subscribe(&mut tx, mara, first, Time(10))
            .unwrap();
        Subscribing
            .subscribe(&mut tx, mara, second, Time(20))
            .unwrap();
        assert_eq!(Subscribing.unsubscribe(&mut tx, mara, first), Ok(id));
        let read = state.read_tx(flow).unwrap();
        let rows: Vec<_> = Subscribing
            .get_subscriptions(&read, mara)
            .into_iter()
            .map(|row| (row.target, row.subscribed_at))
            .collect();
        assert_eq!(rows, [(second, Time(20))]);
    });
    assert_eq!(
        store.flow(0, 0, |flow| Subscribing.unsubscribe(
            &mut state.tx(flow).unwrap(),
            mara,
            first
        )),
        Err(Failure::Refused(UnsubscribeRefusal::NotSubscribed))
    );
}

#[test]
fn subscriptions_are_newest_first_and_is_subscribed_always_answers() {
    let (mut store, state, [mara, noah], [first, second, third]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Subscribing
            .subscribe(&mut tx, mara, first, Time(10))
            .unwrap();
        Subscribing
            .subscribe(&mut tx, mara, second, Time(20))
            .unwrap();
        Subscribing
            .subscribe(&mut tx, noah, first, Time(30))
            .unwrap();
        let read = state.read_tx(flow).unwrap();
        let rows: Vec<_> = Subscribing
            .get_subscriptions(&read, mara)
            .into_iter()
            .map(|row| (row.target, row.subscribed_at))
            .collect();
        assert_eq!(rows, [(second, Time(20)), (first, Time(10))]);
        assert!(Subscribing.is_subscribed(&read, mara, first));
        assert!(!Subscribing.is_subscribed(&read, mara, third));
        assert!(!Subscribing.is_subscribed(&read, noah, second));
        Subscribing
            .subscribe(&mut state.tx(flow).unwrap(), mara, third, Time(20))
            .unwrap();
        let read = state.read_tx(flow).unwrap();
        let targets: Vec<_> = Subscribing
            .get_subscriptions(&read, mara)
            .into_iter()
            .map(|row| row.target)
            .collect();
        assert_eq!(targets, [third, second, first]);
    });
}

#[test]
fn clear_target_reaches_all_subscribers_and_is_idempotent() {
    let (mut store, state, [mara, noah], [first, second, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (person, target) in [(mara, first), (noah, first), (mara, second)] {
            Subscribing
                .subscribe(&mut tx, person, target, Time(10))
                .unwrap();
        }
        for _ in 0..2 {
            assert_eq!(
                Subscribing.clear_target(&mut state.tx(flow).unwrap(), first),
                first
            );
            let read = state.read_tx(flow).unwrap();
            assert!(Subscribing.get_subscribers(&read, first).is_empty());
            assert!(Subscribing.is_subscribed(&read, mara, second));
        }
    });
}
