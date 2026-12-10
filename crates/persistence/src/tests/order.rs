use engine::{
    Key, Ref, Relations, Store, Table, TableOrder, TableSource,
    persistence::{BlockKind, Collection, JournalLocation, OrderEdit},
    wire::{Value, WireCx},
};

use super::*;

const ITEMS: &str = "Example.Items";
const ITEMS_KEY: Key = Key::new("Items");

fn schema() -> SchemaDescription {
    let mut schema = super::schema();
    schema.blocks[0].kind = BlockKind::Owned(Collection::Seq);
    schema
}

fn install() -> (Store, Table<()>, WireCx) {
    let mut store = Store::new().unwrap();
    let relations = Relations::new(&mut store, &[ITEMS_KEY]);
    let table = Table::new(
        &mut store,
        relations,
        ITEMS_KEY,
        TableOrder::Seq,
        TableSource::Owned,
        |_, _, _, _| {},
    )
    .unwrap();
    let mut wire = WireCx::default();
    wire.register_origin(ITEMS, table.origin().unwrap())
        .unwrap();
    table.persist(&mut store, ITEMS);
    (store, table, wire)
}

fn reopen(dir: &Directory) -> (Store, Table<()>, WireCx) {
    let (store, table, wire) = install();
    let store = store
        .open_journal(dir.journal(), &wire, schema(), &[])
        .unwrap();
    (store, table, wire)
}

fn id(number: u64) -> String {
    format!("{ITEMS}~{number}")
}

fn append_order(number: u64) -> OrderEdit {
    OrderEdit::Append { id: id(number) }
}

fn move_before(number: u64, before: u64) -> OrderEdit {
    OrderEdit::Move {
        id: id(number),
        before: Some(id(before)),
    }
}

fn remove(number: u64) -> OrderEdit {
    OrderEdit::Remove { id: id(number) }
}

fn edits(edits: Vec<OrderEdit>) -> Change {
    Change::OrderEdits {
        block: ITEMS.into(),
        edits,
    }
}

fn row(number: u64, value: Option<Value>) -> Change {
    Change::Row {
        block: ITEMS.into(),
        id: id(number),
        value,
    }
}

#[test]
fn order_edits_replay_across_creation_checkpoint_and_nested_savepoints() {
    let dir = Directory::new();
    let (mut store, table, wire) = install();
    let a = store
        .flow(0, 0, |flow| Ok::<_, ()>(table.tx(flow).add(())))
        .unwrap();
    let mut store = store
        .open_journal(dir.journal(), &wire, schema(), &[])
        .unwrap();

    let [b, c] = store
        .startup(1, 0, |flow| {
            let mut rows = table.tx(flow);
            let b = rows.add(());
            let c = rows.add(());
            assert!(rows.move_before(c, a));
            Ok::<_, ()>([b, c])
        })
        .unwrap();
    let creation = fs::read(dir.0.join("log-1")).unwrap();
    let header = frame::read(&creation).unwrap();
    let creation = frame::read(&creation[header.size..]).unwrap();
    let (creation, _) = codec::commit(codec::decode(creation.payload).unwrap(), &schema()).unwrap();
    assert!(creation.changes.contains(&edits(vec![
        append_order(3),
        append_order(1),
        append_order(2),
    ])));
    let live = store.snapshot(&wire).unwrap();
    let boundary = oracle::store_boundary(&store, schema(), TraceId(0));
    oracle::compare_boundary(&dir.0, &boundary, &live, oracle::View::Prefix);
    store.checkpoint().unwrap();
    oracle::compare_boundary(&dir.0, &boundary, &live, oracle::View::Snapshot);
    store
        .flow(2, 0, |flow| {
            let d = table.tx(flow).add(());
            let outer = flow.savepoint();
            assert!(table.tx(flow).move_before(a, d));
            let inner = flow.savepoint();
            let rolled_back = table.tx(flow).add(());
            assert!(table.tx(flow).remove(b));
            flow.undo_to(inner);
            assert!(!table.tx(flow).contains(rolled_back));
            flow.undo_to(outer);
            let mut rows = table.tx(flow);
            assert!(rows.move_before(c, d));
            assert!(rows.remove(b));
            let f = rows.add(());
            let g = rows.add(());
            assert!(rows.move_before(g, d));
            assert!(rows.remove(g));
            assert_eq!(rows.iter().collect::<Vec<Ref>>(), [a, c, d, f]);
            Ok::<_, ()>(())
        })
        .unwrap();
    let snapshot = store.snapshot(&wire).unwrap();
    assert!(snapshot.state.contains(&Change::Order {
        block: ITEMS.into(),
        members: [1, 3, 4, 6].into_iter().map(id).collect(),
    }));
    oracle::finish_store(&dir, store, &wire, schema(), TraceId(1));

    let log = fs::read(dir.0.join("log-2")).unwrap();
    let header = frame::read(&log).unwrap();
    let record = frame::read(&log[header.size..]).unwrap();
    let (commit, _) = codec::commit(codec::decode(record.payload).unwrap(), &schema()).unwrap();
    assert!(commit.changes.contains(&edits(vec![
        append_order(4),
        move_before(3, 4),
        remove(2),
        append_order(6),
        append_order(7),
        move_before(7, 4),
        remove(7),
    ])));
    let (restored, _, wire) = reopen(&dir);
    assert_eq!(restored.snapshot(&wire).unwrap(), snapshot);
}

#[test]
fn replay_moves_a_member_to_the_end() {
    let dir = Directory::new();
    let (mut store, items, _) = reopen(&dir);
    store
        .startup(1, 0, |flow| {
            items.tx(flow).add(());
            items.tx(flow).add(());
            Ok::<_, ()>(())
        })
        .unwrap();
    drop(store);

    let mut journal = dir.journal();
    journal.load_state().unwrap();
    let mut update = commit(2);
    update.changes.push(edits(vec![OrderEdit::Move {
        id: id(1),
        before: None,
    }]));
    journal.append(2, &schema(), &update, None).unwrap();
    journal.sync().unwrap();
    drop(journal);

    let (restored, _, wire) = reopen(&dir);
    assert!(
        restored
            .snapshot(&wire)
            .unwrap()
            .state
            .contains(&Change::Order {
                block: ITEMS.into(),
                members: vec![id(2), id(1)],
            })
    );
}

#[test]
fn replay_refuses_inconsistent_order_edits_at_their_record() {
    for (changes, identity, detail) in [
        (
            vec![row(3, Some(Value::Null)), edits(vec![append_order(1)])],
            id(1),
            "absent member",
        ),
        (
            vec![row(3, Some(Value::Null)), row(2, None)],
            id(2),
            "row membership",
        ),
        (
            vec![edits(vec![move_before(3, 1)])],
            id(3),
            "move of a present member",
        ),
        (
            vec![edits(vec![move_before(1, 3)])],
            id(1),
            "present sequence member as destination",
        ),
    ] {
        let dir = Directory::new();
        let (mut store, items, _) = reopen(&dir);
        store
            .startup(1, 0, |flow| {
                items.tx(flow).add(());
                items.tx(flow).add(());
                Ok::<_, ()>(())
            })
            .unwrap();
        drop(store);
        let file = dir.0.join("log-1");
        let offset = fs::metadata(&file).unwrap().len();
        let mut journal = dir.journal();
        journal.load_state().unwrap();
        let mut bad = commit(3);
        bad.changes.extend(changes);
        journal.append(2, &schema(), &bad, None).unwrap();
        journal.sync().unwrap();
        drop(journal);
        let error = dir.journal().load_state().unwrap_err();
        let LoadError::At { location, error } = error else {
            panic!("{error}");
        };
        assert_eq!(
            location,
            JournalLocation {
                file,
                offset,
                sequence: 2
            }
        );
        assert!(matches!(*error, LoadError::State { block, detail: message }
            if block == ITEMS && message.contains(&identity) && message.contains(detail)));
    }
}

#[test]
fn a_checkpoint_order_must_be_a_permutation_even_without_later_edits() {
    let dir = Directory::new();
    let (mut store, items, wire) = reopen(&dir);
    store
        .startup(1, 0, |flow| {
            items.tx(flow).add(());
            items.tx(flow).add(());
            Ok::<_, ()>(())
        })
        .unwrap();
    let mut snapshot = store.snapshot(&wire).unwrap();
    for change in &mut snapshot.state {
        if let Change::Order { members, .. } = change {
            members[1] = members[0].clone();
        }
    }
    drop(store);
    let mut journal = dir.journal();
    journal.load_state().unwrap();
    journal.checkpoint(&snapshot).unwrap();
    drop(journal);
    let message = dir.journal().load_state().unwrap_err().to_string();
    assert!(
        message.contains("snap-1") && message.contains("every member exactly once"),
        "{message}"
    );
}

#[test]
fn a_checkpoint_cannot_contain_two_orders_for_the_same_sequence() {
    let dir = Directory::new();
    let (mut store, items, wire) = reopen(&dir);
    store
        .startup(1, 0, |flow| {
            items.tx(flow).add(());
            items.tx(flow).add(());
            Ok::<_, ()>(())
        })
        .unwrap();
    let mut snapshot = store.snapshot(&wire).unwrap();
    snapshot.state.push(Change::Order {
        block: ITEMS.into(),
        members: vec![id(2), id(1)],
    });
    drop(store);
    let mut journal = dir.journal();
    journal.load_state().unwrap();
    journal.checkpoint(&snapshot).unwrap();
    drop(journal);
    let error = dir.journal().load_state().unwrap_err();
    assert!(matches!(error, LoadError::At { location, error }
        if location.file == dir.0.join("snap-1") && location.sequence == 1
            && matches!(&*error, LoadError::State { block, detail }
                if block == ITEMS && detail.contains("Repeated sequence order"))));
}

#[test]
fn a_self_move_is_rejected_during_decode() {
    let mut update = commit(2);
    update.changes.push(edits(vec![move_before(2, 2)]));
    assert!(codec::commit(codec::commit_value(&update, None), &schema()).is_none());
}

#[test]
fn order_edits_require_valid_member_and_anchor_identities() {
    for (member, anchor, valid) in [
        (id(1), id(2), true),
        (id(1), "junk".into(), false),
        ("junk".into(), id(2), false),
        (id(1), "Example.Other~2".into(), false),
        ("Example.Other~1".into(), id(2), false),
        (id(1), format!("{ITEMS}~02"), false),
    ] {
        let mut update = commit(2);
        update.changes.push(edits(vec![OrderEdit::Move {
            id: member,
            before: Some(anchor),
        }]));
        assert_eq!(
            codec::commit(codec::commit_value(&update, None), &schema()).is_some(),
            valid
        );
    }
}

#[test]
fn a_transition_checkpoint_rejects_a_changes_field() {
    let mut update = commit(2);
    update.changes = vec![edits(vec![move_before(1, 99)])];
    let snapshot = Snapshot::default();
    let payload = codec::commit_value(&update, Some(&snapshot));
    assert_eq!(payload.field("changes").unwrap(), None);
    let (decoded, saved) = codec::commit(payload.clone(), &schema()).unwrap();
    assert!(decoded.changes.is_empty());
    assert_eq!(saved, Some(snapshot));

    for changes in [Vec::new(), update.changes] {
        let Value::Object(mut fields) = payload.clone() else {
            panic!()
        };
        fields.push(("changes".into(), codec::changes_value(&changes)));
        assert!(codec::commit(Value::Object(fields), &schema()).is_none());
    }
}

#[test]
fn a_later_schema_transition_cannot_hide_an_earlier_order_error() {
    let dir = Directory::new();
    let (mut store, items, wire) = reopen(&dir);
    store
        .startup(1, 0, |flow| {
            items.tx(flow).add(());
            items.tx(flow).add(());
            Ok::<_, ()>(())
        })
        .unwrap();
    let snapshot = store.snapshot(&wire).unwrap();
    drop(store);

    let mut journal = dir.journal();
    journal.load_state().unwrap();
    let file = dir.0.join("log-1");
    let offset = fs::metadata(&file).unwrap().len();
    let mut bad = commit(2);
    bad.changes.push(edits(vec![move_before(1, 99)]));
    journal.append(2, &schema(), &bad, None).unwrap();
    journal.sync().unwrap();

    let mut next = schema();
    next.concepts.push(("New".into(), "New".into()));
    let mut transition = commit(3);
    transition.changes.clear();
    journal
        .append(3, &next, &transition, Some(&snapshot))
        .unwrap();
    journal.sync().unwrap();
    drop(journal);

    let LoadError::At { location, error } = dir.journal().load_state().unwrap_err() else {
        panic!("expected a located replay error");
    };
    assert_eq!(
        location,
        JournalLocation {
            file,
            offset,
            sequence: 2
        }
    );
    assert!(matches!(*error, LoadError::State { block, detail }
        if block == ITEMS && detail.contains("present sequence member as destination")));
}

#[test]
fn a_schema_transition_writes_a_checkpoint_and_updates_live_watches() {
    let dir = Directory::new();
    let (mut old, items, _) = reopen(&dir);
    old.startup(1, 0, |flow| Ok::<_, ()>(items.tx(flow).add(())))
        .unwrap();
    drop(old);

    let (store, items, wire) = install();
    let mut next = schema();
    next.concepts.push(("New".into(), "New".into()));
    let mut store = store.open_journal(dir.journal(), &wire, next, &[]).unwrap();
    store.watch_concepts(&["Example"]);
    store
        .startup(2, 0, |flow| Ok::<_, ()>(items.tx(flow).add(())))
        .unwrap();
    assert_eq!(store.concept_changes(), &[("Example", 2)]);
    let live = store.snapshot(&wire).unwrap();
    drop(store);

    let bytes = fs::read(dir.0.join("log-2")).unwrap();
    let header = frame::read(&bytes).unwrap();
    let record = frame::read(&bytes[header.size..]).unwrap();
    let payload = codec::decode(record.payload).unwrap();
    assert_eq!(payload.field("changes").unwrap(), None);
    assert_eq!(
        payload.field("checkpoint").unwrap(),
        Some(&codec::changes_value(&live.state))
    );
    let loaded = dir.journal().load_state().unwrap().unwrap();
    assert_eq!(loaded.state.blocks[ITEMS].order, Some(vec![id(1), id(2)]));
}

#[test]
fn journal_bytes_for_one_append_stay_flat_as_the_sequence_grows() {
    let mut sizes = Vec::new();
    for length in [100, 10_000] {
        let dir = Directory::new();
        let (mut store, items, _) = reopen(&dir);
        store
            .startup(1, 0, |flow| {
                for _ in 0..length {
                    items.tx(flow).add(());
                }
                Ok::<_, ()>(())
            })
            .unwrap();
        let before = store.log_growth().unwrap().bytes;
        store
            .flow(2, 0, |flow| Ok::<_, ()>(items.tx(flow).add(())))
            .unwrap();
        sizes.push(store.log_growth().unwrap().bytes - before);
    }
    // The counter and the two copies of the member identity each gain two digits.
    assert!(sizes[1] - sizes[0] <= 6 && sizes[1] < 350, "{sizes:?}");
}

#[test]
fn creation_refuses_rows_outside_their_owned_origin() {
    let dir = Directory::new();
    let (mut store, first, mut wire) = install();
    const OTHER: Key = Key::new("Other");
    let rel = Relations::new(&mut store, &[OTHER]);
    let second = Table::new(
        &mut store,
        rel,
        OTHER,
        TableOrder::Seq,
        TableSource::Owned,
        |_: &(), _, _, _| {},
    )
    .unwrap();
    wire.register_origin("Example.Other", second.origin().unwrap())
        .unwrap();
    second.persist(&mut store, "Example.Other");
    let mut schema = schema();
    let mut other = schema.blocks[0].clone();
    other.name = "Example.Other".into();
    schema.blocks.push(other);
    store
        .flow(0, 0, |flow| {
            let id = second.tx(flow).add(());
            first.tx(flow).set(id, ());
            Ok::<_, ()>(())
        })
        .unwrap();
    let mut store = store
        .open_journal(dir.journal(), &wire, schema, &[])
        .unwrap();
    let error = store.startup(1, 0, |_| Ok::<_, ()>(())).unwrap_err();
    assert!(matches!(error, engine::Failure::Fault(fault)
        if matches!(fault.persistence_error(), Some(LoadError::State { block, .. }) if block == ITEMS)));
    drop(store);
    assert!(!dir.0.join("log-1").exists());
}

#[test]
fn existing_history_refuses_prepopulated_tables() {
    let dir = Directory::new();
    let (mut store, table, _) = reopen(&dir);
    store
        .startup(1, 0, |flow| {
            let a = table.tx(flow).add(());
            table.tx(flow).add(());
            assert!(table.tx(flow).remove(a));
            Ok::<_, ()>(())
        })
        .unwrap();
    drop(store);
    let (mut fresh, table, wire) = install();
    fresh
        .flow(0, 0, |flow| Ok::<_, ()>(table.tx(flow).add(())))
        .unwrap();
    let error = fresh
        .open_journal(dir.journal(), &wire, schema(), &[])
        .err()
        .unwrap();
    assert!(matches!(error, LoadError::At { error, .. }
        if matches!(&*error, LoadError::State { block, detail }
            if block == ITEMS && detail.contains("populated"))));
}

#[test]
fn replay_checks_touched_identities_before_later_counters() {
    for changes in [
        vec![row(99, Some(Value::Null)), edits(vec![append_order(99)])],
        vec![edits(vec![append_order(99), remove(99)])],
        vec![row(99, None)],
    ] {
        let dir = Directory::new();
        let mut journal = dir.journal();
        journal.load_state().unwrap();
        journal.append(1, &schema(), &commit(1), None).unwrap();
        journal.sync().unwrap();
        let file = dir.0.join("log-1");
        let offset = fs::metadata(&file).unwrap().len();
        let mut second = commit(2);
        second.changes.extend(changes);
        journal.append(2, &schema(), &second, None).unwrap();
        journal.sync().unwrap();
        let mut third = commit(99);
        third.trace = TraceId(2);
        journal.append(3, &schema(), &third, None).unwrap();
        journal.sync().unwrap();
        drop(journal);
        let LoadError::At { location, error } = dir.journal().load_state().unwrap_err() else {
            panic!("expected located replay failure");
        };
        assert_eq!(
            location,
            JournalLocation {
                file,
                offset,
                sequence: 2
            }
        );
        assert!(
            error.to_string().contains("outside its origin counter"),
            "{error}"
        );
    }
}

#[test]
fn a_bad_checkpoint_is_reported_before_a_later_edit() {
    let dir = Directory::new();
    let mut journal = dir.journal();
    journal.load_state().unwrap();
    let mut first = commit(2);
    first.changes.extend([
        row(1, Some(Value::Null)),
        row(2, Some(Value::Null)),
        edits(vec![append_order(1), append_order(2)]),
    ]);
    journal.append(1, &schema(), &first, None).unwrap();
    journal.sync().unwrap();
    first.changes.pop();
    first.changes.push(Change::Order {
        block: ITEMS.into(),
        members: vec![id(1), id(1)],
    });
    journal
        .checkpoint(&Snapshot {
            state: first.changes,
        })
        .unwrap();
    let mut second = commit(2);
    second.changes.push(edits(vec![move_before(2, 1)]));
    journal.append(2, &schema(), &second, None).unwrap();
    journal.sync().unwrap();
    drop(journal);
    let LoadError::At { location, .. } = dir.journal().load_state().unwrap_err() else {
        panic!()
    };
    let file = dir.0.join("snap-1");
    let header = fs::read(&file).unwrap();
    assert_eq!(
        location,
        JournalLocation {
            file,
            offset: frame::read(&header).unwrap().size as u64,
            sequence: 1,
        }
    );
}

#[test]
fn a_background_snapshot_has_the_live_order_and_deleted_highest_identity() {
    let dir = Directory::new();
    let (store, table, wire) = install();
    let journal = open_with_snapshots(&dir.0, OpenMode::CreateIfMissing, 1, |loaded| {
        let (store, _, wire) = install();
        store.snapshot_from_loaded(&wire, &schema(), loaded)
    })
    .unwrap();
    let mut store = store.open_journal(journal, &wire, schema(), &[]).unwrap();
    let (first, second) = store
        .startup(1, 0, |flow| {
            let mut rows = table.tx(flow);
            Ok::<_, ()>((rows.add(()), rows.add(())))
        })
        .unwrap();
    let live = store.snapshot(&wire).unwrap();
    let boundary = oracle::store_boundary(&store, schema(), TraceId(0));
    store.maintain_journal(1).unwrap();
    oracle::compare_boundary(&dir.0, &boundary, &live, oracle::View::Prefix);
    super::background::await_condition(|| {
        store.maintain_journal(1).unwrap();
        dir.0.join("snap-1").is_file()
    });
    oracle::compare_boundary(&dir.0, &boundary, &live, oracle::View::Snapshot);

    store
        .flow(2, 0, |flow| {
            let mut rows = table.tx(flow);
            let highest = rows.add(());
            assert!(rows.move_before(second, first));
            assert!(rows.remove(highest));
            Ok::<_, ()>(())
        })
        .unwrap();
    let live = store.snapshot(&wire).unwrap();
    let boundary = oracle::store_boundary(&store, schema(), TraceId(1));
    store.maintain_journal(2).unwrap();
    oracle::compare_boundary(&dir.0, &boundary, &live, oracle::View::Prefix);
    super::background::await_condition(|| {
        store.maintain_journal(2).unwrap();
        dir.0.join("snap-2").is_file()
    });
    oracle::compare_boundary(&dir.0, &boundary, &live, oracle::View::Snapshot);

    store
        .flow(3, 0, |flow| {
            assert!(table.tx(flow).move_before(first, second));
            Ok::<_, ()>(())
        })
        .unwrap();
    let final_state = store.snapshot(&wire).unwrap();
    oracle::finish_store(&dir, store, &wire, schema(), TraceId(2));
    let (recovered, _, wire) = reopen(&dir);
    assert_eq!(recovered.snapshot(&wire).unwrap(), final_state);
}
