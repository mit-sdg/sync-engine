include!(concat!(env!("OUT_DIR"), "/containment_checks.rs"));

use engine::{Failure, Fault, FaultKind, Promise, Store};

#[test]
fn every_member_of_a_fieldless_set_must_stay_in_its_target() {
    let mut store = Store::new().unwrap();
    let mut state = State::new(&mut store).unwrap();
    let mut escaped = None;
    let missing_target = store.startup(0, 0, |flow| {
        escaped = Some(state.tx(flow)?.tasks().add()?);
        Ok::<_, Fault>(())
    });

    let task = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(!tx.tasks().contains(escaped.unwrap()));
            let task = tx.tasks().add()?;
            tx.done_tasks().add(task);
            Ok::<_, Fault>(task)
        })
        .unwrap();

    let leaves_target = store.flow(0, 0, |flow| {
        assert!(state.tx(flow)?.done_tasks().remove(task));
        Ok::<_, Fault>(())
    });
    for result in [missing_target, leaves_target] {
        let Err(Failure::Fault(fault)) = result else {
            panic!("committed without Done membership");
        };
        assert_eq!(fault.kind, FaultKind::Promise(Promise::Containment));
        assert_eq!(fault.declaration, "a Task is Done");
    }

    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.tasks().contains(task));
            assert!(tx.done_tasks().contains(task));
            Ok::<_, Fault>(())
        })
        .unwrap();
}
