use engine::{
    Failure, Store, Time,
    wire::{Value, Wire, WireCx},
};
use forum::{
    hosting::{Hosting, Queries as _},
    pinning::{
        Actions, Item, PinId, PinRefusal, Pinning, Queries, Scope, SetPriorityRefusal, State,
        UnpinRefusal, values::Priority,
    },
};

use super::{outside, run};

fn setup() -> (Store, State, [Item; 3], [Scope; 2]) {
    let mut store = Store::new().unwrap();
    let hosting_state = super::hosting::started(&mut store);
    let hosting = Hosting;
    let forum = run(&mut store, 0, |flow| {
        hosting.forum(&hosting_state.read_tx(flow).unwrap())
    });
    let [conversation] = outside(&mut store).map(Scope::bind);
    let items = outside(&mut store).map(Item::bind);
    let state = State::new(&mut store).unwrap();
    (
        store,
        state,
        items,
        [Scope::bind(forum.into()), conversation],
    )
}

fn priority(text: &str) -> Priority {
    Priority::parse(text).unwrap()
}

fn pin(store: &mut Store, state: &State, item: Item, scope: Scope, value: &str, at: u64) -> PinId {
    store
        .flow(at, 0, |flow| {
            Pinning.pin(&mut state.tx(flow).unwrap(), item, scope, priority(value))
        })
        .unwrap()
}

fn pinned(store: &mut Store, state: &State, scope: Scope) -> Vec<(Item, Priority)> {
    run(store, 0, |flow| {
        Pinning
            .get_pinned(&state.read_tx(flow).unwrap(), scope)
            .into_iter()
            .map(|row| (row.item, row.priority))
            .collect()
    })
}

#[test]
fn pins_are_listed_by_priority_and_scope() {
    let (mut store, state, [post, reply, _], [forum, conversation]) = setup();
    let id = pin(&mut store, &state, post, forum, "1", 20);
    assert_ne!(pin(&mut store, &state, reply, forum, "5", 30), id);
    assert_eq!(
        pinned(&mut store, &state, forum),
        [(reply, priority("5")), (post, priority("1"))]
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Pinning.is_pinned(&read, post, forum).0);
        assert!(!Pinning.is_pinned(&read, post, conversation).0);
        assert_eq!(*read.pins().get(id).unwrap().pinned_at(), Time(20));
    });
}

#[test]
fn duplicate_pins_are_refused_but_scopes_are_independent() {
    let (mut store, state, [post, ..], [forum, conversation]) = setup();
    let id = pin(&mut store, &state, post, forum, "1", 20);
    assert_eq!(
        store.flow(0, 0, |flow| Pinning.pin(
            &mut state.tx(flow).unwrap(),
            post,
            forum,
            priority("2")
        )),
        Err(Failure::Refused(PinRefusal::ItemAlreadyPinned))
    );
    assert_ne!(pin(&mut store, &state, post, conversation, "2", 30), id);
}

#[test]
fn reprioritizing_reorders_without_changing_pin_time() {
    let (mut store, state, [post, reply, _], [forum, ..]) = setup();
    let id = pin(&mut store, &state, post, forum, "1", 20);
    let removed = pin(&mut store, &state, reply, forum, "5", 30);
    assert_eq!(
        store.flow(0, 0, |flow| Pinning.set_priority(
            &mut state.tx(flow).unwrap(),
            post,
            forum,
            priority("10")
        )),
        Ok(id)
    );
    assert_eq!(
        pinned(&mut store, &state, forum),
        [(post, priority("10")), (reply, priority("5"))]
    );
    assert_eq!(
        store.flow(0, 0, |flow| Pinning.unpin(
            &mut state.tx(flow).unwrap(),
            reply,
            forum
        )),
        Ok(())
    );
    run(&mut store, 30, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(*read.pins().get(id).unwrap().pinned_at(), Time(20));
        assert!(!read.pins().contains(removed));
    });
    assert_eq!(pinned(&mut store, &state, forum), [(post, priority("10"))]);
    assert_eq!(
        store.flow(0, 0, |flow| Pinning.unpin(
            &mut state.tx(flow).unwrap(),
            reply,
            forum
        )),
        Err(Failure::Refused(UnpinRefusal::ItemNotPinned))
    );
    assert_eq!(
        store.flow(0, 0, |flow| Pinning.set_priority(
            &mut state.tx(flow).unwrap(),
            reply,
            forum,
            priority("3")
        )),
        Err(Failure::Refused(SetPriorityRefusal::ItemNotPinned))
    );
}

#[test]
fn clearing_an_item_removes_its_pins_in_all_scopes_and_is_idempotent() {
    let (mut store, state, [post, reply, _], [forum, conversation]) = setup();
    pin(&mut store, &state, post, forum, "1", 20);
    pin(&mut store, &state, post, conversation, "2", 30);
    pin(&mut store, &state, reply, forum, "5", 40);
    for _ in 0..2 {
        run(&mut store, 0, |flow| {
            Pinning.clear_item(&mut state.tx(flow).unwrap(), post);
            let read = state.read_tx(flow).unwrap();
            assert!(!Pinning.is_pinned(&read, post, forum).0);
            assert!(!Pinning.is_pinned(&read, post, conversation).0);
        });
        assert_eq!(pinned(&mut store, &state, forum), [(reply, priority("5"))]);
    }
}

#[test]
fn priorities_order_numerically_and_ties_use_pin_order() {
    let (mut store, state, [post, reply, other], [forum, ..]) = setup();
    let cx = WireCx::default();
    let fraction = Value::Decimal("-2.50".into());
    assert_eq!(Priority::decode(&fraction, &cx).unwrap(), priority("-2.5"));
    assert_eq!(
        Priority::decode(&Value::Integer(10), &cx).unwrap(),
        priority("10")
    );
    pin(&mut store, &state, post, forum, "-2.5", 10);
    pin(&mut store, &state, reply, forum, "-10", 20);
    pin(&mut store, &state, other, forum, "-2.05", 20);
    assert_eq!(
        pinned(&mut store, &state, forum),
        [
            (other, priority("-2.05")),
            (post, priority("-2.5")),
            (reply, priority("-10"))
        ]
    );
    store
        .flow(0, 0, |flow| {
            Pinning.set_priority(
                &mut state.tx(flow).unwrap(),
                post,
                forum,
                priority("-2.050"),
            )
        })
        .unwrap();
    assert_eq!(
        pinned(&mut store, &state, forum),
        [
            (other, priority("-2.05")),
            (post, priority("-2.05")),
            (reply, priority("-10"))
        ]
    );
}
