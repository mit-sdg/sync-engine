use engine::{
    Flow, Key, Ref, Relations, Store, Table, TableOrder, TableSource,
    persistence::{Block, BlockKind, Collection},
    wire::WireCx,
};

use super::*;

const ITEMS: &str = "Example.Items";
const PICKED: &str = "Example.Items.Picked";
const OTHERS: &str = "Example.Others";
const PARAMETER: &str = "Example.Parameter";
const ORIGIN_PARAMETER: &str = "Example.AllowedItem";
const ITEMS_KEY: Key = Key::new("Items");
const PICKED_KEY: Key = Key::within("Picked Items", "Items");
const OTHERS_KEY: Key = Key::new("Others");
const PARAMETER_KEY: Key = Key::new("Parameter");

fn schema() -> SchemaDescription {
    let block = |name: &str, kind| Block {
        name: name.into(),
        kind,
        row: Default::default(),
    };
    SchemaDescription {
        blocks: vec![
            block(ITEMS, BlockKind::Owned(Collection::Seq)),
            block(PICKED, BlockKind::Subset(Collection::Seq)),
            block(OTHERS, BlockKind::Owned(Collection::Seq)),
            block(
                PARAMETER,
                BlockKind::Parameter {
                    collection: Collection::Seq,
                    parameter: ORIGIN_PARAMETER.into(),
                },
            ),
        ],
        parameters: vec![(ORIGIN_PARAMETER.into(), vec![ITEMS.into()])],
        ..Default::default()
    }
}

type Tables = [Table<()>; 4];

fn install() -> (Store, Tables, WireCx) {
    let mut store = Store::new().unwrap();
    let relations = Relations::new(
        &mut store,
        &[ITEMS_KEY, PICKED_KEY, OTHERS_KEY, PARAMETER_KEY],
    );
    let owned = |store: &mut Store, key, source| {
        Table::new(
            store,
            relations,
            key,
            TableOrder::Seq,
            source,
            |_, _, _, _| {},
        )
        .unwrap()
    };
    let items = owned(&mut store, ITEMS_KEY, TableSource::Owned);
    let picked = Table::subset(
        &mut store,
        items.members(),
        PICKED_KEY,
        TableOrder::Seq,
        |_, _, _, _| {},
    );
    let others = owned(&mut store, OTHERS_KEY, TableSource::Owned);
    let parameter = owned(&mut store, PARAMETER_KEY, TableSource::Parameter);
    let tables = [items, picked, others, parameter];
    let mut wire = WireCx::default();
    for (name, table) in [ITEMS, PICKED, OTHERS, PARAMETER].into_iter().zip(tables) {
        if let Some(origin) = table.origin() {
            wire.register_origin(name, origin).unwrap();
        }
        table.persist(&mut store, name);
    }
    (store, tables, wire)
}

fn assert_reopened(dir: &Directory, sequence: u64, snapshot: &Snapshot) {
    let (store, _, wire) = install();
    let store = store
        .open_journal(dir.journal(), &wire, schema(), &[])
        .unwrap();
    assert_eq!(store.sequences().committed, sequence);
    assert_eq!(
        &store.snapshot(&wire).unwrap(),
        snapshot,
        "sequence {sequence}"
    );
}

fn pick(flow: &mut Flow<'static>, table: Table<()>) -> Option<Ref> {
    let ids: Vec<_> = table.read(flow).iter().collect();
    (!ids.is_empty()).then(|| ids[(flow.random() % ids.len() as u64) as usize])
}

fn random_edits(flow: &mut Flow<'static>, tables: Tables) {
    let [items, picked, others, parameter] = tables;
    let mut marks = Vec::new();
    for _ in 0..1 + flow.random() % 8 {
        let table = tables[(flow.random() % tables.len() as u64) as usize];
        match flow.random() % 12 {
            0 | 1 => {
                let owned = if table.origin().is_some() {
                    table
                } else {
                    items
                };
                owned.tx(flow).add(());
            }
            2 | 3 => {
                if let Some(id) = pick(flow, table) {
                    table.tx(flow).remove(id);
                }
            }
            4 | 5 => {
                if let (Some(id), Some(before)) = (pick(flow, table), pick(flow, table)) {
                    table.tx(flow).move_before(id, before);
                }
            }
            6 | 7 => {
                if let Some(id) = pick(flow, items) {
                    let related = if flow.random().is_multiple_of(2) {
                        picked
                    } else {
                        parameter
                    };
                    related.tx(flow).set(id, ());
                }
            }
            8 | 9 => {
                let owned = if flow.random().is_multiple_of(2) {
                    items
                } else {
                    others
                };
                if let Some(id) = pick(flow, owned) {
                    assert!(owned.tx(flow).remove(id));
                    owned.tx(flow).set(id, ());
                }
            }
            10 => marks.push(flow.savepoint()),
            _ if !marks.is_empty() => {
                let at = (flow.random() % marks.len() as u64) as usize;
                flow.undo_to(marks[at]);
                marks.truncate(at);
            }
            _ => {}
        }
    }
}

#[test]
fn random_flows_reload_exactly_after_every_prefix() {
    for seed in [17, 48, 913] {
        let dir = Directory::new();
        let (store, tables, wire) = install();
        let mut store = store
            .open_journal(dir.journal(), &wire, schema(), &[])
            .unwrap();
        let [items, picked, others, parameter] = tables;
        store
            .startup(0, seed, |flow| {
                for _ in 0..3 {
                    let id = items.tx(flow).add(());
                    picked.tx(flow).set(id, ());
                    parameter.tx(flow).set(id, ());
                    others.tx(flow).add(());
                }
                Ok::<_, ()>(())
            })
            .unwrap();

        let mut expected = BTreeMap::new();
        for step in 1..=32 {
            store
                .flow(step, seed * step, |flow| {
                    random_edits(flow, tables);
                    Ok::<_, ()>(())
                })
                .unwrap();
            expected.insert(store.sequences().committed, store.snapshot(&wire).unwrap());
            if matches!(step, 10 | 20) {
                store.checkpoint().unwrap();
            }
        }
        let last = store.sequences().committed;
        drop(store);
        assert_reopened(&dir, last, &expected[&last]);

        let catalog = catalog(&dir.0).unwrap();
        let active = &catalog.logs.last().unwrap().path;
        let bytes = fs::read(active).unwrap();
        let copy = Directory::new();
        for entry in catalog.logs.iter().chain(&catalog.snapshots) {
            fs::copy(&entry.path, copy.0.join(entry.path.file_name().unwrap())).unwrap();
        }
        let target = copy.0.join(active.file_name().unwrap());
        let header = frame::read(&bytes).unwrap();
        fs::write(&target, &bytes[..header.size / 2]).unwrap();
        assert!(
            copy.journal().load_state().is_err(),
            "torn header, seed {seed}"
        );
        fs::write(&target, &bytes[..header.size]).unwrap();
        assert_reopened(
            &copy,
            header.sequence - 1,
            &expected[&(header.sequence - 1)],
        );

        let mut offset = header.size;
        assert!(offset < bytes.len());
        while offset < bytes.len() {
            let record = frame::read(&bytes[offset..]).unwrap();
            for (cut, sequence) in [
                (offset + record.size / 2, record.sequence - 1),
                (offset + record.size, record.sequence),
            ] {
                fs::write(&target, &bytes[..cut]).unwrap();
                assert_reopened(&copy, sequence, &expected[&sequence]);
            }
            offset += record.size;
        }
    }
}

#[test]
fn random_creation_records_reload_prepopulated_sequences() {
    for seed in [17, 48, 913] {
        let dir = Directory::new();
        let (mut store, tables, wire) = install();
        for step in 1..=4 {
            store
                .flow(step, seed * step, |flow| {
                    tables[0].tx(flow).add(());
                    random_edits(flow, tables);
                    Ok::<_, ()>(())
                })
                .unwrap();
        }
        let mut store = store
            .open_journal(dir.journal(), &wire, schema(), &[])
            .unwrap();
        store
            .startup(5, seed * 5, |flow| {
                random_edits(flow, tables);
                Ok::<_, ()>(())
            })
            .unwrap();
        let expected = store.snapshot(&wire).unwrap();
        drop(store);
        assert_reopened(&dir, 1, &expected);
    }
}
