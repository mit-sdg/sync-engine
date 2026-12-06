use engine::{
    Cell, Facts, Failure, Fault, FaultKind, KeyPart, Order, Origin, Promise, Relations, Rows,
    Store, Subject,
};

fn key(value: &str) -> Vec<KeyPart> {
    vec![KeyPart::new(&value.to_owned())]
}

#[test]
fn a_refusal_restores_rows_cells_order_indexes_and_flow_randomness() {
    let mut store = Store::new().unwrap();
    let ids = Origin::new(&mut store).unwrap();
    let rows = Rows::new(&mut store);
    let cell = Cell::new(&mut store);
    let order = Order::new(&mut store);
    let index = Relations::new(&mut store);
    let first = store
        .startup(0, 0, |flow| {
            let first = ids.allocate(flow);
            rows.put(flow, first, Some("one"));
            cell.put(flow, Some(first));
            order.append(flow, first);
            let member = Subject::member(first);
            let mut facts = Facts::default();
            facts.present(0, first);
            facts.unique(1, None, key("one"), "Things: unique name", &member);
            index.replace(flow, member, facts);
            Ok::<_, Fault>(first)
        })
        .unwrap();
    let mut failed = first;
    let mut draw = 0;
    let result = store.flow(7, 42, |flow| -> Result<(), &str> {
        assert_eq!(flow.now(), 7);
        draw = flow.random();
        failed = ids.allocate(flow);
        rows.put(flow, first, None);
        rows.put(flow, failed, Some("two"));
        cell.put(flow, Some(failed));
        order.append(flow, failed);
        assert!(order.move_before(flow, failed, first));
        order.remove(flow, first);
        index.replace(flow, Subject::member(first), Facts::default());
        let member = Subject::member(failed);
        let mut facts = Facts::default();
        facts.present(0, failed);
        facts.unique(1, None, key("two"), "Things: unique name", &member);
        index.replace(flow, member, facts);
        Err("refused")
    });
    assert_eq!(result, Err(Failure::Refused("refused")));
    store
        .flow(8, 42, |flow| {
            assert_eq!(flow.random(), draw);
            assert_eq!(rows.get(flow, first), Some(&"one"));
            assert!(rows.get(flow, failed).is_none());
            assert_eq!(cell.get(flow), Some(&first));
            assert_eq!(order.iter(flow).collect::<Vec<_>>(), [first]);
            assert_eq!(index.members(flow, 0).collect::<Vec<_>>(), [first]);
            assert_eq!(
                index.find(flow, 1, None, key("one"), "Things: unique name"),
                Some(Subject::member(first))
            );
            assert!(
                index
                    .find(flow, 1, None, key("two"), "Things: unique name")
                    .is_none()
            );
            assert_ne!(ids.allocate(flow), failed);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn an_unfilled_reservation_breaks_promise_two() {
    let mut store = Store::new().unwrap();
    let ids = Origin::new(&mut store).unwrap();
    let rows = Rows::<Option<()>>::new(&mut store);
    let index = Relations::new(&mut store);
    let mut reserved = None;
    let result = store.startup(0, 0, |flow| {
        let id = ids.allocate(flow);
        reserved = Some(id);
        rows.put(flow, id, Some(None));
        let member = Subject::member(id);
        let mut facts = Facts::default();
        facts.missing("Posts", &member);
        index.replace(flow, member, facts);
        Ok::<_, Fault>(())
    });
    let Err(Failure::Fault(fault)) = result else {
        panic!("unfilled reservation committed")
    };
    assert_eq!(fault.kind, FaultKind::Promise(Promise::Required));
    assert_eq!(fault.members, vec![Subject::member(reserved.unwrap())]);
    store
        .startup(0, 0, |flow| {
            assert!(rows.get(flow, reserved.unwrap()).is_none());
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn observing_a_mid_swap_duplicate_faults_but_an_unobserved_swap_commits() {
    let mut store = Store::new().unwrap();
    let ids = Origin::new(&mut store).unwrap();
    let index = Relations::new(&mut store);
    let declaration = "Accounts: unique email";
    let put = |flow: &mut engine::Flow<'_>, id, value: &str| {
        let member = Subject::member(id);
        let mut facts = Facts::default();
        facts.unique(0, None, key(value), declaration, &member);
        index.replace(flow, member, facts);
    };
    let (a, b) = store
        .startup(0, 0, |flow| {
            let a = ids.allocate(flow);
            let b = ids.allocate(flow);
            put(flow, a, "a");
            put(flow, b, "b");
            Ok::<_, Fault>((a, b))
        })
        .unwrap();
    let result = store.flow(1, 0, |flow| {
        put(flow, a, "b");
        assert_eq!(
            index.find(flow, 0, None, key("b"), declaration),
            Some(Subject::member(a))
        );
        put(flow, b, "a");
        Ok::<_, Fault>(())
    });
    let Err(Failure::Fault(fault)) = result else {
        panic!("ambiguous lookup committed")
    };
    assert_eq!(fault.kind, FaultKind::AmbiguousLookup);
    assert_eq!(fault.declaration, declaration);
    assert_eq!(fault.members, [Subject::member(a), Subject::member(b)]);
    store
        .flow(2, 0, |flow| {
            assert_eq!(
                index.find(flow, 0, None, key("b"), declaration),
                Some(Subject::member(b))
            );
            put(flow, a, "b");
            put(flow, b, "a");
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn promises_one_and_three_report_the_source_and_the_removed_member() {
    let mut store = Store::new().unwrap();
    let ids = Origin::new(&mut store).unwrap();
    let index = Relations::new(&mut store);
    let (task, review) = store
        .startup(0, 0, |flow| {
            let task = ids.allocate(flow);
            let review = ids.allocate(flow);
            let mut facts = Facts::default();
            facts.present(0, task);
            facts.present(1, task);
            index.replace(flow, Subject::member(task), facts);
            let mut facts = Facts::default();
            facts.set_member(0, task, "Reviews.doneTask", &Subject::member(review));
            facts.subset_member(1, task, "Reviews.doneTask", &Subject::member(review));
            index.replace(flow, Subject::member(review), facts);
            Ok::<_, Fault>((task, review))
        })
        .unwrap();
    for promise in [Promise::SetMember, Promise::SubsetMember] {
        let result = store.flow(1, 0, |flow| {
            let mut facts = Facts::default();
            if promise == Promise::SubsetMember {
                facts.present(0, task);
            }
            index.replace(flow, Subject::member(task), facts);
            Ok::<_, Fault>(())
        });
        let Err(Failure::Fault(fault)) = result else {
            panic!("dangling reference committed")
        };
        assert_eq!(fault.kind, FaultKind::Promise(promise));
        assert_eq!(fault.declaration, "Reviews.doneTask");
        assert_eq!(
            fault.members,
            [Subject::member(review), Subject::member(task)]
        );
    }
}
