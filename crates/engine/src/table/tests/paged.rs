use super::*;
use crate::{
    persistence::{Change, Snapshot},
    wire::{Value, WireCx},
};

#[test]
fn one_million_insertions_and_removals_keep_at_most_two_pages_live() {
    const LIVE: u64 = 300;
    const TOTAL: u64 = 1_000_000;
    let first = Ref {
        namespace: 1,
        origin: 1,
        number: 1,
    };
    let mut rows = Rows::new(Some(first));
    for number in 1..=TOTAL {
        assert!(
            rows.replace(Ref { number, ..first }, Some(Entry::Filled(number)))
                .is_none()
        );
        if number > LIVE {
            let number = number - LIVE;
            let removed = rows.replace(Ref { number, ..first }, None);
            assert!(matches!(removed, Some(Entry::Filled(row)) if row == number));
        }
        if number % 1024 == 1 || number % 1024 == LIVE {
            assert!(rows.allocated_pages() <= 2);
        }
    }
    assert_eq!(rows.ids().len(), LIVE as usize);
    for id in rows.ids() {
        rows.replace(id, None);
    }
    assert_eq!(rows.allocated_pages(), 0);
    assert!(rows.is_empty());
}

#[test]
fn freed_outside_pages_keep_the_sparse_cutoff_and_count_reservations() {
    let first = Ref {
        namespace: 1,
        origin: 1,
        number: 1023,
    };
    let reserved = Ref {
        number: 1024,
        ..first
    };
    let near = Ref {
        number: 2048,
        ..first
    };
    let far = Ref {
        number: 2049,
        ..first
    };
    let mut rows = Rows::new(None);
    rows.replace(first, Some(Entry::Filled(1)));
    rows.replace(reserved, Some(Entry::Reserved));
    rows.replace(first, None);
    assert_eq!(rows.allocated_pages(), 1);
    assert!(!rows.is_empty());
    assert!(matches!(rows.get(reserved), Some(Entry::Reserved)));
    assert!(matches!(
        rows.replace(reserved, Some(Entry::Filled(2))),
        Some(Entry::Reserved)
    ));
    rows.replace(reserved, None);
    assert_eq!(rows.allocated_pages(), 0);

    rows.replace(far, Some(Entry::Filled(4)));
    assert_eq!(rows.allocated_pages(), 0);
    rows.replace(near, Some(Entry::Filled(3)));
    assert_eq!(rows.allocated_pages(), 1);
    assert_eq!(rows.ids(), [near, far]);
    assert!(matches!(rows.get(far), Some(Entry::Filled(4))));
    rows.replace(near, None);
    assert_eq!(rows.allocated_pages(), 0);
    assert!(!rows.is_empty());
    rows.replace(far, None);
    assert!(rows.is_empty());
}

#[test]
fn removing_a_page_preserves_members_and_snapshot_order_after_rollback() {
    const BLOCK: &str = "Example.Things";
    let mut store = Store::new().unwrap();
    let relations = Relations::new(&mut store, &[THINGS]);
    let things = Table::new(
        &mut store,
        relations,
        THINGS,
        TableOrder::Set,
        TableSource::Owned,
        |_, _, _, _| {},
    )
    .unwrap();
    let origin = things.origin().unwrap();
    let mut wire = WireCx::default();
    wire.register_origin(BLOCK, origin).unwrap();
    things.persist(&mut store, BLOCK);

    let [first, middle, last] = store
        .flow(0, 0, |flow| {
            let first = things.tx(flow).add(1_u64);
            for _ in 0..1023 {
                origin.allocate(flow)?;
            }
            let middle = things.tx(flow).add(2);
            for _ in 0..1023 {
                origin.allocate(flow)?;
            }
            let last = things.tx(flow).add(3);
            Ok::<_, Fault>([first, middle, last])
        })
        .unwrap();

    let read = |flow: &Flow, members: &[Ref], middle_value, pages| {
        let rows = things.read(flow);
        assert_eq!(rows.get(first), Some(&1));
        assert_eq!(rows.get(middle).copied(), middle_value);
        assert_eq!(rows.get(last), Some(&3));
        let mut actual: Vec<_> = rows.iter().collect();
        actual.sort_unstable();
        assert_eq!(actual, members);
        assert_eq!(flow.slot(things.rows).unwrap().allocated_pages(), pages);
    };
    let change = |number, value| Change::Row {
        block: BLOCK.into(),
        id: format!("{BLOCK}~{number}"),
        value: Some(Value::Integer(value)),
    };
    let mut expected = Snapshot {
        state: vec![
            Change::Counter {
                block: BLOCK.into(),
                last: 2049,
            },
            change(1, 1),
            change(1025, 2),
            change(2049, 3),
        ],
    };
    assert_eq!(store.snapshot(&wire).unwrap(), expected);

    assert_eq!(
        store.flow(0, 0, |flow| {
            assert!(things.tx(flow).remove(middle));
            read(flow, &[first, last], None, 2);
            Err::<(), _>(())
        }),
        Err(Failure::Refused(()))
    );
    store
        .read(0, |flow| {
            read(flow, &[first, middle, last], Some(2), 3);
            Ok::<_, ()>(())
        })
        .unwrap();
    assert_eq!(store.snapshot(&wire).unwrap(), expected);

    store
        .flow(0, 0, |flow| {
            assert!(things.tx(flow).remove(middle));
            Ok::<_, ()>(())
        })
        .unwrap();
    store
        .read(0, |flow| {
            read(flow, &[first, last], None, 2);
            Ok::<_, ()>(())
        })
        .unwrap();
    expected.state.remove(2);
    assert_eq!(store.snapshot(&wire).unwrap(), expected);
}
