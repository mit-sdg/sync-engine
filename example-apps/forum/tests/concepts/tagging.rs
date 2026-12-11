use engine::{Failure, FaultKind, Promise, Store};
use forum::tagging::{
    Actions, AddTagRefusal, CreateTagRefusal, Queries, RemoveTagRefusal, State, TagId, Tagging,
    Target, values::Name,
};

use super::{outside, run};

fn setup() -> (Store, State, [Target; 2]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let targets = outside(&mut store).map(Target::bind);
    (store, state, targets)
}

fn name(text: &str) -> Name {
    Name(text.into())
}

fn create(store: &mut Store, state: &State, label: &str) -> TagId {
    store
        .flow(0, 0, |flow| {
            Tagging.create_tag(&mut state.tx(flow).unwrap(), name(label))
        })
        .unwrap()
}

#[test]
fn creating_a_tag_catalogs_it_and_refuses_duplicate_names() {
    let (mut store, state, _) = setup();
    let urgent = create(&mut store, &state, "urgent");
    let review = create(&mut store, &state, "review");
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let tags = Tagging
            .get_all_tags(&read)
            .into_iter()
            .map(|row| (row.tag, row.name))
            .collect::<Vec<_>>();
        assert_eq!(tags, [(urgent, name("urgent")), (review, name("review"))]);
        assert_eq!(Tagging.get_by_name(&read, name("urgent")), Some(urgent));
        assert_eq!(Tagging.get_by_name(&read, name("missing")), None);
    });
    assert_eq!(
        store.flow(0, 0, |flow| Tagging
            .create_tag(&mut state.tx(flow).unwrap(), name("urgent"))),
        Err(Failure::Refused(CreateTagRefusal::TagAlreadyExists))
    );
}

#[test]
fn adding_tags_preserves_application_order_and_refuses_repeats() {
    let (mut store, state, [report, _]) = setup();
    let review = create(&mut store, &state, "review");
    let urgent = create(&mut store, &state, "urgent");
    for tag in [urgent, review] {
        assert_eq!(
            store.flow(0, 0, |flow| Tagging.add_tag(
                &mut state.tx(flow).unwrap(),
                report,
                tag
            )),
            Ok(())
        );
    }
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let applied = Tagging
            .get_tags(&read, report)
            .into_iter()
            .map(|row| (row.tag, row.name))
            .collect::<Vec<_>>();
        assert_eq!(
            applied,
            [(urgent, name("urgent")), (review, name("review"))]
        );
        assert_eq!(
            Tagging.get_targets(&read, read.tags().get(urgent).unwrap()),
            [report]
        );
    });
    assert_eq!(
        store.flow(0, 0, |flow| Tagging.add_tag(
            &mut state.tx(flow).unwrap(),
            report,
            urgent
        )),
        Err(Failure::Refused(AddTagRefusal::TagAlreadyApplied))
    );
}

#[test]
fn adding_a_tag_from_another_instance_cannot_commit() {
    let (mut store, state, [report, _]) = setup();
    let other = State::new(&mut store).unwrap();
    let unknown = create(&mut store, &other, "ghost");
    let result = store.flow(0, 0, |flow| {
        Tagging.add_tag(&mut state.tx(flow).unwrap(), report, unknown)
    });
    assert!(
        matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::SetMember))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Tagging.get_tags(&read, report).is_empty());
    });
}

#[test]
fn removing_a_tag_takes_it_off_and_refuses_when_not_applied() {
    let (mut store, state, [report, _]) = setup();
    let tag = create(&mut store, &state, "urgent");
    store
        .flow(0, 0, |flow| {
            Tagging.add_tag(&mut state.tx(flow).unwrap(), report, tag)
        })
        .unwrap();
    assert_eq!(
        store.flow(0, 0, |flow| Tagging.remove_tag(
            &mut state.tx(flow).unwrap(),
            report,
            tag
        )),
        Ok(())
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Tagging.get_tags(&read, report).is_empty());
        assert!(read.targets().get(report).is_none());
    });
    assert_eq!(
        store.flow(0, 0, |flow| Tagging.remove_tag(
            &mut state.tx(flow).unwrap(),
            report,
            tag
        )),
        Err(Failure::Refused(RemoveTagRefusal::TagNotApplied))
    );
}

#[test]
fn deleting_a_tag_withdraws_all_its_applications_but_preserves_other_tags() {
    let (mut store, state, [report, memo]) = setup();
    let tag = create(&mut store, &state, "urgent");
    let other = create(&mut store, &state, "review");
    for (target, applied) in [(memo, other), (memo, tag), (report, tag)] {
        store
            .flow(0, 0, |flow| {
                Tagging.add_tag(&mut state.tx(flow).unwrap(), target, applied)
            })
            .unwrap();
    }
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let mut targets = Tagging.get_targets(&read, read.tags().get(tag).unwrap());
        targets.sort_unstable_by_key(|&id| engine::Ref::from(id));
        assert_eq!(targets, [report, memo]);
    });
    run(&mut store, 0, |flow| {
        Tagging.delete_tag(&mut state.tx(flow).unwrap(), tag)
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(!read.tags().contains(tag));
        assert_eq!(Tagging.get_by_name(&read, name("urgent")), None);
        assert_eq!(
            Tagging
                .get_all_tags(&read)
                .into_iter()
                .map(|row| row.tag)
                .collect::<Vec<_>>(),
            [other]
        );
        assert!(Tagging.get_tags(&read, report).is_empty());
        assert!(read.targets().by_applied(tag).next().is_none());
        assert_eq!(
            Tagging.get_targets(&read, read.tags().get(other).unwrap()),
            [memo]
        );
    });
}

#[test]
fn clearing_a_target_removes_its_tags_and_is_idempotent() {
    let (mut store, state, [report, memo]) = setup();
    let urgent = create(&mut store, &state, "urgent");
    let review = create(&mut store, &state, "review");
    for (target, tag) in [(report, urgent), (report, review), (memo, urgent)] {
        store
            .flow(0, 0, |flow| {
                Tagging.add_tag(&mut state.tx(flow).unwrap(), target, tag)
            })
            .unwrap();
    }
    for _ in 0..2 {
        run(&mut store, 0, |flow| {
            Tagging.clear_target(&mut state.tx(flow).unwrap(), report);
            let read = state.read_tx(flow).unwrap();
            assert!(Tagging.get_tags(&read, report).is_empty());
            assert_eq!(
                Tagging.get_targets(&read, read.tags().get(urgent).unwrap()),
                [memo]
            );
        });
    }
}
