use engine::{Failure, Store, Time};
use forum::locking::{Actions, LockRefusal, Locking, Queries, State, Target, UnlockRefusal};

use super::{outside, run};

#[test]
fn locking_keeps_time_and_lock_order_and_refuses_a_duplicate() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [first, second] = outside(&mut store).map(Target::bind);
    for (target, at) in [(second, Time(30)), (first, Time(20))] {
        assert_eq!(
            store.flow(0, 0, |flow| Locking.lock(
                &mut state.tx(flow).unwrap(),
                target,
                at
            )),
            Ok(target)
        );
    }
    assert_eq!(
        store.flow(0, 0, |flow| Locking.lock(
            &mut state.tx(flow).unwrap(),
            second,
            Time(40)
        )),
        Err(Failure::Refused(LockRefusal::TargetAlreadyLocked))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Locking.is_locked(&read, second));
        let locks = Locking
            .get_locked(&read)
            .into_iter()
            .map(|row| (row.target, row.locked_at))
            .collect::<Vec<_>>();
        assert_eq!(locks, [(second, Time(30)), (first, Time(20))]);
    });
}

#[test]
fn unlock_releases_the_hold_and_refuses_when_there_is_no_lock() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [target] = outside(&mut store).map(Target::bind);
    store
        .flow(0, 0, |flow| {
            Locking.lock(&mut state.tx(flow).unwrap(), target, Time(30))
        })
        .unwrap();
    assert_eq!(
        store.flow(0, 0, |flow| Locking
            .unlock(&mut state.tx(flow).unwrap(), target)),
        Ok(target)
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(!Locking.is_locked(&read, target));
        assert!(Locking.get_locked(&read).is_empty());
    });
    assert_eq!(
        store.flow(0, 0, |flow| Locking
            .unlock(&mut state.tx(flow).unwrap(), target)),
        Err(Failure::Refused(UnlockRefusal::TargetNotLocked))
    );
}
