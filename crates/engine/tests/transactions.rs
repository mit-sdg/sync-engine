use engine::{
    Facts, Failure, Fault, FaultKind, Key, KeyPart, Promise, Ref, Relations, Required, RowRef,
    Store, Table, TableOrder, TableSource, Time,
};

const THINGS: Key = Key::new("Things");
const NAME: Key = Key::new("Things: unique name");
const FIRST: Key = Key::new("First");

#[derive(Clone)]
struct Thing(&'static str);

impl Thing {
    fn facts(&self, facts: &mut Facts) {
        facts.unique(NAME, &self.0);
    }
}

#[derive(Clone)]
struct First(Option<Ref>);

fn things(store: &mut Store, order: TableOrder) -> (Relations, Table<Thing>) {
    let index = Relations::new(store, &[THINGS, FIRST]);
    (
        index,
        Table::new(
            store,
            index,
            THINGS,
            order,
            TableSource::Owned,
            |row: &Thing, _, _, facts| row.facts(facts),
        )
        .unwrap(),
    )
}

#[test]
fn a_refusal_restores_rows_cells_order_indexes_and_flow_randomness() {
    let mut store = Store::new().unwrap();
    let (index, things) = things(&mut store, TableOrder::Seq);
    let cell = Required::new(&mut store, index, FIRST, First(None), |_, _| {});
    let (first, last) = store
        .startup(0, 0, |flow| {
            let mut things = things.tx(flow);
            let first = things.add(Thing("one"));
            let last = things.add(Thing("last"));
            cell.tx(flow).set(First(Some(first)));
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
        cell.tx(flow).set(First(Some(failed)));
        Err("refused")
    });
    assert_eq!(result, Err(Failure::Refused("refused")));
    store
        .flow(8, 42, |flow| {
            assert_eq!(flow.random(), draw);
            assert_eq!(cell.tx(flow).get().0, Some(first));
            let mut things = things.tx(flow);
            assert_eq!(things.get(first).map(|row| row.0), Some("one"));
            assert!(things.get(failed).is_none());
            assert_eq!(things.iter().collect::<Vec<_>>(), [first, last]);
            let mut members: Vec<_> = things.members(THINGS).collect();
            members.sort_unstable();
            assert_eq!(members, [first, last]);
            assert_eq!(
                things.find_parts(NAME, vec![KeyPart::new(&"one")]),
                Some(first)
            );
            assert_eq!(things.find_parts(NAME, vec![KeyPart::new(&"two")]), None);
            let next = things.reserve();
            assert_ne!(next, failed);
            things.fill(next, Thing("next"));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn initial_rows_participate_in_commit_checks_before_any_write() {
    let mut store = Store::new().unwrap();
    let relations = Relations::new(&mut store, &[THINGS, FIRST]);
    let things = Table::new(
        &mut store,
        relations,
        THINGS,
        TableOrder::Set,
        TableSource::Parameter,
        |_, _, _, _| {},
    )
    .unwrap();
    let origin = engine::Origin::new(&mut store).unwrap();
    let id = store.flow(0, 0, |flow| origin.allocate(flow)).unwrap();
    let _first = Required::new(&mut store, relations, FIRST, id, |id, facts| {
        facts.set_member(THINGS, *id, "First.thing");
    });

    let check = |result| {
        let Err(Failure::Fault(fault)) = result else {
            panic!("dangling initial reference committed")
        };
        assert_eq!(fault.kind, FaultKind::Promise(Promise::SetMember));
        assert_eq!(fault.declaration, "First.thing");
    };
    check(store.flow(0, 0, |_| Ok::<_, ()>(())));
    store
        .startup(0, 0, |flow| {
            things.tx(flow).set(id, ());
            Ok::<_, ()>(())
        })
        .unwrap();
    check(store.flow(0, 0, |flow| {
        assert!(things.tx(flow).remove(id));
        Ok(())
    }));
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
fn a_read_only_lookup_of_a_mid_swap_duplicate_does_not_fault() {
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
        assert_eq!(things.find_parts(NAME, vec![KeyPart::new(&"b")]), Some(a));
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
            assert_eq!(
                things.read(flow).find_parts(NAME, vec![KeyPart::new(&"b")]),
                Some(b)
            );
            things.tx(flow).update(a, |row| row.0 = "b");
            assert_eq!(
                things.read(flow).find_parts(NAME, vec![KeyPart::new(&"b")]),
                None
            );
            things.tx(flow).update(b, |row| row.0 = "a");
            assert_eq!(
                things.read(flow).find_parts(NAME, vec![KeyPart::new(&"b")]),
                Some(a)
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}

const TASKS: Key = Key::new("Tasks");
const DONE: Key = Key::within("Done Tasks", "Tasks");
const REVIEWS: Key = Key::new("Reviews");

#[derive(Clone)]
struct Task(bool);
impl Task {
    fn facts(&self, facts: &mut Facts) {
        if self.0 {
            facts.member_of(DONE);
        }
    }
}

struct Review(Ref);
impl Review {
    fn facts(&self, facts: &mut Facts) {
        facts.set_member(TASKS, self.0, "Reviews.doneTask");
        facts.subset_member(DONE, self.0, "Reviews.doneTask");
    }
}

#[test]
fn promises_one_and_three_report_the_source_and_the_removed_member() {
    let mut store = Store::new().unwrap();
    let index = Relations::new(&mut store, &[TASKS, DONE, REVIEWS]);
    let tasks = Table::new(
        &mut store,
        index,
        TASKS,
        TableOrder::Set,
        TableSource::Owned,
        |row: &Task, _, _, facts| row.facts(facts),
    )
    .unwrap();
    let reviews = Table::new(
        &mut store,
        index,
        REVIEWS,
        TableOrder::Set,
        TableSource::Owned,
        |row: &Review, _, _, facts| row.facts(facts),
    )
    .unwrap();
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
    let Err(Failure::Fault(fault)) = result else {
        panic!("invalid write committed");
    };
    assert_eq!(fault.kind, FaultKind::NoReservation);
    assert_eq!(fault.declaration, "Things");
    assert_eq!(fault.members, [RowRef::row(THINGS, id)]);
    let result = store.flow(0, 0, |flow| {
        let mut table = table.tx(flow);
        assert!(table.remove(id));
        table.update(id, |row| row.0 = "two");
        Ok::<_, Fault>(())
    });
    let Err(Failure::Fault(fault)) = result else {
        panic!("invalid write committed");
    };
    assert_eq!(fault.kind, FaultKind::MissingMember);
    assert_eq!(fault.declaration, "Things");
    assert_eq!(fault.members, [RowRef::row(THINGS, id)]);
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

#[test]
fn allocation_through_another_store_returns_no_identity_and_faults_the_flow() {
    let mut a = Store::new().unwrap();
    let mut b = Store::new().unwrap();
    let origin = engine::Origin::new(&mut a).unwrap();
    let result = b.startup(0, 0, |flow| {
        for _ in 0..2 {
            assert_eq!(
                origin.allocate(flow).unwrap_err().kind,
                FaultKind::WrongStore
            );
        }
        Ok::<_, ()>(())
    });
    assert!(matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::WrongStore));
    a.startup(0, 0, |flow| {
        let first = origin.allocate(flow)?;
        assert_eq!(RowRef::row(THINGS, first).to_string(), "Things#1");
        Ok::<_, Fault>(())
    })
    .unwrap();
}

#[test]
fn a_refusal_rolls_back_only_its_own_store_during_a_nested_flow() {
    let mut a = Store::new().unwrap();
    let mut b = Store::new().unwrap();
    let (_, first) = things(&mut a, TableOrder::Set);
    let (_, second) = things(&mut b, TableOrder::Set);
    a.startup(0, 0, |flow| {
        Ok::<_, Fault>(first.tx(flow).add(Thing("one")))
    })
    .unwrap();
    b.startup(0, 0, |_| Ok::<_, Fault>(())).unwrap();
    let result = a.flow(0, 0, |outer| {
        first.tx(outer).add(Thing("refused"));
        b.flow(0, 0, |inner| {
            Ok::<_, Fault>(second.tx(inner).add(Thing("committed")))
        })
        .unwrap();
        Err::<(), _>("refused")
    });
    assert_eq!(result, Err(Failure::Refused("refused")));
    a.flow(0, 0, |flow| {
        assert_eq!(first.tx(flow).iter().count(), 1);
        assert!(
            first
                .tx(flow)
                .find_parts(NAME, vec![KeyPart::new(&"refused")])
                .is_none()
        );
        Ok::<_, Fault>(())
    })
    .unwrap();
    b.flow(0, 0, |flow| {
        assert_eq!(second.tx(flow).iter().count(), 1);
        assert!(
            second
                .tx(flow)
                .find_parts(NAME, vec![KeyPart::new(&"committed")])
                .is_some()
        );
        Ok::<_, Fault>(())
    })
    .unwrap();
}

#[test]
fn repeated_seq_moves_roll_back_in_reverse_order_before_the_next_move() {
    let mut store = Store::new().unwrap();
    let (_, table) = things(&mut store, TableOrder::Seq);
    let [a, b, c, d] = store
        .startup(0, 0, |flow| {
            let mut table = table.tx(flow);
            Ok::<_, Fault>([
                table.add(Thing("a")),
                table.add(Thing("b")),
                table.add(Thing("c")),
                table.add(Thing("d")),
            ])
        })
        .unwrap();
    let result = store.flow(0, 0, |flow| {
        let mut table = table.tx(flow);
        for _ in 0..64 {
            assert!(table.move_before(c, b));
            assert!(table.move_before(d, b));
        }
        assert_eq!(table.iter().collect::<Vec<_>>(), [a, c, d, b]);
        Err::<(), _>("refused")
    });
    assert_eq!(result, Err(Failure::Refused("refused")));
    store
        .flow(0, 0, |flow| {
            let mut table = table.tx(flow);
            assert_eq!(table.iter().collect::<Vec<_>>(), [a, b, c, d]);
            assert!(table.move_before(d, a));
            Ok::<_, Fault>(())
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            assert_eq!(table.tx(flow).iter().collect::<Vec<_>>(), [d, a, b, c]);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_fault_distinguishes_same_numbered_members_from_different_origins() {
    let mut store = Store::new().unwrap();
    let relations = Relations::new(&mut store, &[THINGS]);
    let table = Table::new(
        &mut store,
        relations,
        THINGS,
        TableOrder::Set,
        TableSource::Parameter,
        |row: &Thing, _, _, facts| row.facts(facts),
    )
    .unwrap();
    let one = engine::Origin::new(&mut store).unwrap();
    let two = engine::Origin::new(&mut store).unwrap();
    let Err(Failure::Fault(fault)) = store.startup(0, 0, |flow| {
        let a = one.allocate(flow)?;
        let b = two.allocate(flow)?;
        table.tx(flow).set(a, Thing("same"));
        table.tx(flow).set(b, Thing("same"));
        Ok::<_, Fault>(())
    }) else {
        panic!("duplicate unique key committed");
    };
    assert_eq!(fault.kind, FaultKind::Promise(Promise::Unique));
    let message = fault.to_string();
    assert_eq!(message.matches("Things#1 (store ").count(), 2);
    assert!(message.contains("origin 1)"), "{message}");
    assert!(message.contains("origin 2)"), "{message}");
}
