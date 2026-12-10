use super::*;
use crate::Failure;

mod paged;

const THINGS: Key = Key::new("Things");

fn table(store: &mut Store, source: TableSource) -> Table<u64> {
    let relations = Relations::new(store, &[THINGS]);
    Table::new(
        store,
        relations,
        THINGS,
        TableOrder::Seq,
        source,
        |_, _, _, _| {},
    )
    .unwrap()
}

fn assert_fault<T>(result: Result<T, Failure<()>>, kind: FaultKind) {
    let Err(Failure::Fault(fault)) = result else {
        panic!("expected {kind:?}");
    };
    assert_eq!(fault.kind, kind);
}

#[test]
fn exhaustion_returns_an_unissued_identity_that_cannot_be_written() {
    let mut store = Store::new().unwrap();
    let things = table(&mut store, TableSource::Owned);
    let Kind::Owned(origin) = things.kind else {
        panic!("owned table has no origin");
    };
    *store.get_mut(origin.counter).unwrap() = u64::MAX - 1;
    let last = store
        .flow(0, 0, |flow| Ok::<_, ()>(things.tx(flow).add(1)))
        .unwrap();
    assert_eq!(last.number, u64::MAX);

    let mut unissued = last;
    assert_fault(
        store.flow(0, 0, |flow| {
            let mut tx = things.tx(flow);
            unissued = tx.add(2);
            assert!(unissued.is_unissued());
            assert_eq!(tx.get(unissued), None);
            assert_eq!(tx.reserve(), unissued);
            assert_eq!(tx.iter().collect::<Vec<_>>(), [last]);
            Err::<(), _>(())
        }),
        FaultKind::IdentityExhausted,
    );

    let outside = table(&mut store, TableSource::Parameter);
    let writes: [fn(TableTx<'_, u64>, Ref); 3] = [
        |mut tx, id| tx.fill(id, 3),
        |mut tx, id| tx.set(id, 3),
        |mut tx, id| tx.update(id, |row| *row = 3),
    ];
    for write in writes {
        assert_fault(
            store.flow(0, 0, |flow| {
                write(things.tx(flow), unissued);
                Ok(())
            }),
            FaultKind::MissingMember,
        );
    }
    assert_fault(
        store.flow(0, 0, |flow| {
            outside.tx(flow).set(unissued, 4);
            assert_eq!(outside.read(flow).get(unissued), None);
            Ok(())
        }),
        FaultKind::MissingMember,
    );

    store
        .flow(0, 0, |flow| {
            assert_eq!(things.read(flow).get(unissued), None);
            assert_eq!(things.read(flow).get(last), Some(&1));
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn parameter_rows_keep_origins_apart_and_restore_removed_slots() {
    let mut store = Store::new().unwrap();
    let mut other = Store::new().unwrap();
    let first = Origin::new(&mut store).unwrap();
    let second = Origin::new(&mut store).unwrap();
    let outside = Origin::new(&mut other).unwrap();
    let foreign = other.flow(0, 0, |flow| outside.allocate(flow)).unwrap();
    let relations = Relations::new(&mut store, &[THINGS]);
    let table = Table::new(
        &mut store,
        relations,
        THINGS,
        TableOrder::Set,
        TableSource::Parameter,
        |_, _, _, _| {},
    )
    .unwrap();
    let (a, b, c) = store
        .flow(0, 0, |flow| {
            let a = first.allocate(flow)?;
            let b = first.allocate(flow)?;
            let c = second.allocate(flow)?;
            let mut rows = table.tx(flow);
            for (id, row) in [(foreign, 4), (c, 3), (b, 2), (a, 1)] {
                rows.set(id, row);
            }
            Ok::<_, Fault>((a, b, c))
        })
        .unwrap();
    assert_eq!(
        store.flow(0, 0, |flow| {
            let mut rows = table.tx(flow);
            let mut members: Vec<_> = rows.iter().collect();
            members.sort_unstable();
            assert_eq!(members, [a, b, c, foreign]);
            assert!(rows.remove(a));
            rows.set(c, 30);
            assert_eq!(rows.get(a), None);
            assert_eq!(rows.get(foreign), Some(&4));
            Err::<(), _>(())
        }),
        Err(Failure::Refused(()))
    );
    store
        .flow(0, 0, |flow| {
            let rows = table.read(flow);
            let mut values: Vec<_> = rows.iter().filter_map(|id| rows.get(id)).copied().collect();
            values.sort_unstable();
            assert_eq!(values, [1, 2, 3, 4]);
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn allocation_defenses_return_an_unissued_identity() {
    let mut store = Store::new().unwrap();
    let mut other = Store::new().unwrap();
    let owned = table(&mut store, TableSource::Owned);
    let parameter = table(&mut store, TableSource::Parameter);

    assert_fault(
        other.flow(0, 0, |flow| {
            let mut tx = owned.tx(flow);
            let id = tx.add(1);
            assert!(id.is_unissued());
            assert_eq!(tx.get(id), None);
            Ok(())
        }),
        FaultKind::WrongStore,
    );
    assert_fault(
        store.flow(0, 0, |flow| {
            let mut tx = parameter.tx(flow);
            let id = tx.reserve();
            assert!(id.is_unissued());
            assert!(!tx.contains(id));
            Ok(())
        }),
        FaultKind::NoReservation,
    );
}

#[test]
fn inconsistent_order_edits_fault_the_flow_before_appending() {
    use crate::{
        persistence::{Block, BlockKind, Collection, MemoryJournal, SchemaDescription},
        wire::WireCx,
    };

    const BLOCK: &str = "Example.Things";
    let mut store = Store::new().unwrap();
    let things = table(&mut store, TableSource::Owned);
    let mut wire = WireCx::default();
    let origin = things.origin().unwrap();
    wire.register_origin(BLOCK, origin).unwrap();
    things.persist(&mut store, BLOCK);
    let schema = SchemaDescription {
        blocks: vec![Block {
            name: BLOCK.into(),
            kind: BlockKind::Owned(Collection::Seq),
            row: Default::default(),
        }],
        ..Default::default()
    };
    let journal = MemoryJournal::new().unwrap();
    let mut store = store
        .open_journal(Box::new(journal.clone()), &wire, schema, &[])
        .unwrap();
    let [a, b] = store
        .startup(0, 0, |flow| {
            let mut rows = things.tx(flow);
            Ok::<_, ()>([rows.add(1), rows.add(2)])
        })
        .unwrap();
    let durable = journal.replay().unwrap();

    for duplicate in [true, false] {
        let result = store.flow(0, 0, |flow| {
            let c = origin.allocate(flow).unwrap();
            things.put(flow, c, Some(Entry::Filled(3)), false);
            if duplicate {
                things.order.unwrap().append(flow, a);
            } else {
                things.put(flow, b, None, false);
            }
            Ok::<_, ()>(())
        });
        let Err(Failure::Fault(fault)) = result else {
            panic!("inconsistent order committed");
        };
        assert_eq!(fault.kind, FaultKind::Journal);
        assert!(matches!(
            fault.persistence_error(),
            Some(crate::persistence::LoadError::State { block, detail })
            if block == BLOCK && detail.contains(if duplicate { "absent member" } else { "row membership" })
        ));
        assert_eq!(journal.replay().unwrap(), durable);
        store
            .read(0, |flow| {
                let rows = things.read(flow);
                assert_eq!(rows.iter().collect::<Vec<_>>(), [a, b]);
                assert_eq!(rows.get(b), Some(&2));
                Ok::<_, ()>(())
            })
            .unwrap();
    }

    store
        .flow(0, 0, |flow| Ok::<_, ()>(things.tx(flow).add(4)))
        .unwrap();
    assert_eq!(journal.replay().unwrap().last_sequence, 2);
}
