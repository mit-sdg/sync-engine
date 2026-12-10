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

fn edit(number: u64, from: Option<usize>, to: Option<usize>) -> OrderEdit {
    OrderEdit {
        id: id(number),
        from,
        to,
    }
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
    let (creation, _) = codec::commit(codec::decode(creation.payload).unwrap()).unwrap();
    assert!(creation.changes.contains(&edits(vec![
        edit(3, None, Some(0)),
        edit(1, None, Some(1)),
        edit(2, None, Some(2)),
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
    let (commit, _) = codec::commit(codec::decode(record.payload).unwrap()).unwrap();
    assert!(commit.changes.contains(&edits(vec![
        edit(4, None, Some(3)),
        edit(3, Some(0), Some(2)),
        edit(2, Some(1), None),
        edit(6, None, Some(3)),
        edit(7, None, Some(4)),
        edit(7, Some(4), Some(2)),
        edit(7, Some(2), None),
    ])));
    let (restored, _, wire) = reopen(&dir);
    assert_eq!(restored.snapshot(&wire).unwrap(), snapshot);
}

#[test]
fn replay_refuses_inconsistent_order_edits_at_their_record() {
    for (changes, identity, detail) in [
        (
            vec![
                row(3, Some(Value::Null)),
                edits(vec![edit(1, None, Some(2))]),
            ],
            id(1),
            "absent member",
        ),
        (
            vec![row(3, Some(Value::Null)), row(2, None)],
            id(2),
            "row membership",
        ),
        (
            vec![edits(vec![edit(1, Some(1), Some(0))])],
            id(1),
            "source position",
        ),
        (
            vec![edits(vec![edit(1, Some(0), Some(2))])],
            id(1),
            "destination in bounds",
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
    // An id and a position can take a few more decimal digits.
    assert!(sizes[1] - sizes[0] <= 8 && sizes[1] < 350, "{sizes:?}");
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
        vec![
            row(99, Some(Value::Null)),
            edits(vec![edit(99, None, Some(0))]),
        ],
        vec![edits(vec![
            edit(99, None, Some(0)),
            edit(99, Some(0), None),
        ])],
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
        edits(vec![edit(1, None, Some(0)), edit(2, None, Some(1))]),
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
    second.changes.push(edits(vec![edit(2, Some(1), Some(0))]));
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
