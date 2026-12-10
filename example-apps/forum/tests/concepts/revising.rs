use engine::{Store, Time};
use forum::revising::{Actions, Item, Queries, Revising, State, values::Content};

use super::{outside, run};

#[test]
fn interleaved_items_number_independently_and_queries_find_revisions() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [one, two, ghost] = outside(&mut store).map(Item::bind);
    let [a1, b1, a2, b2, a3] = [
        (one, "a1", 10),
        (two, "b1", 12),
        (one, "a2", 13),
        (two, "b2", 13),
        (one, "a3", 14),
    ]
    .map(|(item, content, at)| {
        run(&mut store, at, |flow| {
            Revising.record(&mut state.tx(flow).unwrap(), item, Content(content.into()))
        })
    });
    assert_eq!(
        [a1.number, b1.number, a2.number, b2.number, a3.number],
        [1, 1, 2, 2, 3]
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let rows = Revising.get_revisions(&read, one);
        assert_eq!(
            rows.iter()
                .map(|r| (r.revision, r.number, r.content.0.as_str(), r.saved_at))
                .collect::<Vec<_>>(),
            [
                (a1.revision, 1, "a1", Time(10)),
                (a2.revision, 2, "a2", Time(13)),
                (a3.revision, 3, "a3", Time(14))
            ]
        );
        assert_eq!(
            Revising
                .get_revisions(&read, two)
                .iter()
                .map(|r| r.number)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(Revising.get_latest(&read, one).unwrap().content.0, "a3");
        assert_eq!(Revising.get_latest(&read, two).unwrap().content.0, "b2");
        assert_eq!(
            Revising.get_revision(&read, one, 2).unwrap().content.0,
            "a2"
        );
        assert!(Revising.get_revision(&read, one, 9).is_none());
        assert!(Revising.get_revision(&read, ghost, 1).is_none());
        assert!(Revising.get_revisions(&read, ghost).is_empty());
        assert!(Revising.get_latest(&read, ghost).is_none());
    });
}

#[test]
fn clear_item_removes_only_that_history_and_is_idempotent() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [one, two, never] = outside(&mut store).map(Item::bind);
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (item, content) in [(one, "v1"), (one, "v2"), (two, "keep")] {
            Revising.record(&mut tx, item, Content(content.into()));
        }
        Revising.clear_item(&mut tx, one);
        let read = state.read_tx(flow).unwrap();
        assert!(Revising.get_revisions(&read, one).is_empty());
        assert_eq!(Revising.get_revisions(&read, two).len(), 1);
        let mut tx = state.tx(flow).unwrap();
        Revising.clear_item(&mut tx, one);
        Revising.clear_item(&mut tx, never);
        assert_eq!(
            Revising
                .record(&mut tx, one, Content("restart".into()))
                .number,
            1
        );
    });
}
