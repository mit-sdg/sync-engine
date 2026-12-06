use engine::{
    Count, Facts, Failure, Fault, FaultKind, Key, Promise, Ref, Relations, Row, RowRef, Single,
    Store, Table, TableOrder, Time,
};

const THINGS: Key = Key::new("Things");
const NAME: Key = Key::new("Things: unique name");
const FIRST: Key = Key::new("First");

#[derive(Clone)]
struct Thing(&'static str);

impl Row for Thing {
    fn facts(&self, facts: &mut Facts) {
        facts.unique(NAME, &self.0);
    }
}

#[derive(Clone)]
struct First(Ref);
impl Row for First {}

fn things(store: &mut Store, order: TableOrder) -> (Relations, Table<Thing>) {
    let index = Relations::new(store, &[THINGS, FIRST]);
    (index, Table::owned(store, index, THINGS, order).unwrap())
}

#[test]
fn a_refusal_restores_rows_cells_order_indexes_and_flow_randomness() {
    let mut store = Store::new().unwrap();
    let (index, things) = things(&mut store, TableOrder::Seq);
    let cell = Single::new(&mut store, index, FIRST, Count::Required);
    let (first, last) = store
        .startup(0, 0, |flow| {
            let mut things = things.tx(flow);
            let first = things.add(Thing("one"));
            let last = things.add(Thing("last"));
            cell.tx(flow).set(First(first));
            Ok::<_, Fault>((first, last))
        })
        .unwrap();
    let mut failed = first;
    let mut draw = 0;
    let result = store.flow(7, 42, |flow| -> Result<(), &str> {
        assert_eq!(flow.now(), Time(7));
        draw = flow.random();
        let mut things = things.tx(flow);
        failed = things.add(Thing("two"));
        assert!(things.move_before(failed, first));
        assert!(things.remove(first));
        cell.tx(flow).set(First(failed));
        Err("refused")
    });
    assert_eq!(result, Err(Failure::Refused("refused")));
    store
        .flow(8, 42, |flow| {
            assert_eq!(flow.random(), draw);
            assert_eq!(cell.tx(flow).get()?.0, first);
            let mut things = things.tx(flow);
            assert_eq!(things.get(first).map(|row| row.0), Some("one"));
            assert!(things.get(failed).is_none());
            assert_eq!(things.iter().collect::<Vec<_>>(), [first, last]);
            assert_eq!(things.members(THINGS).collect::<Vec<_>>(), [first, last]);
            assert_eq!(things.find(NAME, &"one"), Some(first));
            assert_eq!(things.find(NAME, &"two"), None);
            let next = things.reserve();
            assert_ne!(next, failed);
            things.fill(next, Thing("next"));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn an_unfilled_reservation_breaks_promise_two() {
    let mut store = Store::new().unwrap();
    let (_, things) = things(&mut store, TableOrder::Set);
    let mut reserved = None;
    let result = store.startup(0, 0, |flow| {
        reserved = Some(things.tx(flow).reserve());
        Ok::<_, Fault>(())
    });
    let Err(Failure::Fault(fault)) = result else {
        panic!("unfilled reservation committed")
    };
    assert_eq!(fault.kind, FaultKind::Promise(Promise::Required));
    assert_eq!(fault.declaration, "Things");
    assert_eq!(fault.members, vec![RowRef::row(THINGS, reserved.unwrap())]);
    store
        .startup(0, 0, |flow| {
            assert!(things.tx(flow).get(reserved.unwrap()).is_none());
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn observing_a_mid_swap_duplicate_faults_but_an_unobserved_swap_commits() {
    let mut store = Store::new().unwrap();
    let (_, things) = things(&mut store, TableOrder::Set);
    let (a, b) = store
        .startup(0, 0, |flow| {
            let mut things = things.tx(flow);
            Ok::<_, Fault>((things.add(Thing("a")), things.add(Thing("b"))))
        })
        .unwrap();
    let result = store.flow(1, 0, |flow| {
        let mut things = things.tx(flow);
        things.update(a, |row| row.0 = "b");
        assert_eq!(things.find(NAME, &"b"), Some(a));
        things.update(b, |row| row.0 = "a");
        Ok::<_, Fault>(())
    });
    let Err(Failure::Fault(fault)) = result else {
        panic!("ambiguous lookup committed")
    };
    assert_eq!(fault.kind, FaultKind::AmbiguousLookup);
    assert_eq!(fault.declaration, "Things: unique name");
    assert_eq!(
        fault.members,
        [RowRef::row(THINGS, a), RowRef::row(THINGS, b)]
    );
    store
        .flow(2, 0, |flow| {
            let mut things = things.tx(flow);
            assert_eq!(things.find(NAME, &"b"), Some(b));
            things.update(a, |row| row.0 = "b");
            things.update(b, |row| row.0 = "a");
            Ok::<_, Fault>(())
        })
        .unwrap();
}

const TASKS: Key = Key::new("Tasks");
const DONE: Key = Key::within("Done Tasks", "Tasks");
const REVIEWS: Key = Key::new("Reviews");

#[derive(Clone)]
struct Task(bool);
impl Row for Task {
    fn facts(&self, facts: &mut Facts) {
        if self.0 {
            facts.member_of(DONE);
        }
    }
}

struct Review(Ref);
impl Row for Review {
    fn facts(&self, facts: &mut Facts) {
        facts.set_member(TASKS, self.0, "Reviews.doneTask");
        facts.subset_member(DONE, self.0, "Reviews.doneTask");
    }
}

#[test]
fn promises_one_and_three_report_the_source_and_the_removed_member() {
    let mut store = Store::new().unwrap();
    let index = Relations::new(&mut store, &[TASKS, DONE, REVIEWS]);
    let tasks = Table::owned(&mut store, index, TASKS, TableOrder::Set).unwrap();
    let reviews = Table::owned(&mut store, index, REVIEWS, TableOrder::Set).unwrap();
    let (task, review) = store
        .startup(0, 0, |flow| {
            let task = tasks.tx(flow).add(Task(true));
            let review = reviews.tx(flow).add(Review(task));
            Ok::<_, Fault>((task, review))
        })
        .unwrap();
    for promise in [Promise::SetMember, Promise::SubsetMember] {
        let result = store.flow(1, 0, |flow| {
            let mut tasks = tasks.tx(flow);
            if promise == Promise::SubsetMember {
                tasks.update(task, |row| row.0 = false);
            } else {
                assert!(tasks.remove(task));
            }
            Ok::<_, Fault>(())
        });
        let Err(Failure::Fault(fault)) = result else {
            panic!("dangling reference committed")
        };
        assert_eq!(fault.kind, FaultKind::Promise(promise));
        assert_eq!(fault.declaration, "Reviews.doneTask");
        assert_eq!(
            fault.members,
            [RowRef::row(REVIEWS, review), RowRef::row(TASKS, task)]
        );
    }
}

#[test]
fn filling_a_filled_slot_and_updating_a_removed_row_fault() {
    let mut store = Store::new().unwrap();
    let (_, table) = things(&mut store, TableOrder::Set);
    let id = store
        .startup(0, 0, |flow| {
            Ok::<_, Fault>(table.tx(flow).add(Thing("one")))
        })
        .unwrap();
    let result = store.flow(0, 0, |flow| {
        table.tx(flow).fill(id, Thing("two"));
        Ok::<_, Fault>(())
    });
    assert_eq!(
        result,
        Err(Failure::Fault(Fault::new(
            FaultKind::NoReservation,
            "Things",
            vec![RowRef::row(THINGS, id)]
        )))
    );
    let result = store.flow(0, 0, |flow| {
        let mut table = table.tx(flow);
        assert!(table.remove(id));
        table.update(id, |row| row.0 = "two");
        Ok::<_, Fault>(())
    });
    assert_eq!(
        result,
        Err(Failure::Fault(Fault::new(
            FaultKind::MissingMember,
            "Things",
            vec![RowRef::row(THINGS, id)]
        )))
    );
    store
        .flow(0, 0, |flow| {
            assert_eq!(table.tx(flow).get(id).map(|row| row.0), Some("one"));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn origin_numbers_are_store_local_but_references_do_not_alias() {
    fn first_member() -> Ref {
        let mut store = Store::new().unwrap();
        let (_, table) = things(&mut store, TableOrder::Set);
        store
            .startup(0, 0, |flow| {
                Ok::<_, Fault>(table.tx(flow).add(Thing("first")))
            })
            .unwrap()
    }

    let one = first_member();
    let two = first_member();
    assert_ne!(one, two);
    assert_eq!(format!("{one:?}"), format!("{two:?}"));
    assert_eq!(RowRef::row(THINGS, one).to_string(), "Things#1");
}
