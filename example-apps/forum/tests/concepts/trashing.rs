use engine::{Failure, Store, Time};
use forum::trashing::{
    Actions, Item, PurgeRefusal, Queries, RestoreRefusal, State, TrashRefusal, Trashing, User,
};

use super::{outside, run};

#[test]
fn trash_records_who_and_when_then_restore_and_purge_remove_the_record() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [maya] = outside(&mut store).map(User::bind);
    let [draft] = outside(&mut store).map(Item::bind);
    run(&mut store, 1, |flow| {
        assert_eq!(
            Trashing.trash(&mut state.tx(flow).unwrap(), draft, maya),
            Ok(())
        );
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Trashing.is_trashed(&read, draft).0);
        let rows = Trashing.get_trashed(&read);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].item, rows[0].trashed_by, rows[0].trashed_at),
            (draft, maya, Time(1))
        );
    });
    assert_eq!(
        store.flow(0, 0, |flow| Trashing.trash(
            &mut state.tx(flow).unwrap(),
            draft,
            maya
        )),
        Err(Failure::Refused(TrashRefusal::ItemAlreadyTrashed))
    );
    run(&mut store, 0, |flow| {
        assert_eq!(
            Trashing.restore(&mut state.tx(flow).unwrap(), draft),
            Ok(())
        );
        assert!(!Trashing.is_trashed(&state.read_tx(flow).unwrap(), draft).0);
        assert_eq!(
            Trashing.trash(&mut state.tx(flow).unwrap(), draft, maya),
            Ok(())
        );
        assert_eq!(Trashing.purge(&mut state.tx(flow).unwrap(), draft), Ok(()));
        assert!(
            Trashing
                .get_trashed(&state.read_tx(flow).unwrap())
                .is_empty()
        );
    });
    assert_eq!(
        store.flow(0, 0, |flow| Trashing
            .restore(&mut state.tx(flow).unwrap(), draft)),
        Err(Failure::Refused(RestoreRefusal::ItemNotTrashed))
    );
    assert_eq!(
        store.flow(0, 0, |flow| Trashing
            .purge(&mut state.tx(flow).unwrap(), draft)),
        Err(Failure::Refused(PurgeRefusal::ItemNotTrashed))
    );
}

#[test]
fn trash_order_follows_entry_even_at_the_same_time() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [user] = outside(&mut store).map(User::bind);
    let [one, two] = outside(&mut store).map(Item::bind);
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Trashing.trash(&mut tx, two, user).unwrap();
        Trashing.trash(&mut tx, one, user).unwrap();
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Trashing
                .get_trashed(&read)
                .iter()
                .map(|r| r.item)
                .collect::<Vec<_>>(),
            [two, one]
        );
        let mut tx = state.tx(flow).unwrap();
        Trashing.restore(&mut tx, two).unwrap();
        Trashing.trash(&mut tx, two, user).unwrap();
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Trashing
                .get_trashed(&read)
                .iter()
                .map(|r| r.item)
                .collect::<Vec<_>>(),
            [one, two]
        );
    });
}
