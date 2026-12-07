use engine::{Failure, FaultKind, Promise, Store};
use forum::hosting::{Actions, Hosting, Queries, State};

use super::run;

#[test]
fn startup_must_establish_the_forum() {
    let mut store = Store::new().unwrap();
    let _uninitialized = State::new(&mut store).unwrap();
    assert!(matches!(
        store.startup(0, 0, |_| Ok::<_, ()>(())),
        Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::Required)
    ));
}

#[test]
fn startup_creates_one_forum_and_ensuring_it_again_keeps_its_identity() {
    let mut store = Store::new().unwrap();
    let state = started(&mut store);
    let hosting = Hosting;
    let forum = run(&mut store, 0, |flow| {
        hosting.forum(&state.read_tx(flow).unwrap())
    });
    store
        .startup(1, 0, |flow| {
            hosting.ensure_forum(&mut state.tx(flow)?);
            let read = state.read_tx(flow)?;
            assert_eq!(hosting.forum(&read), forum);
            assert_eq!(read.forums().iter().collect::<Vec<_>>(), [forum]);
            Ok::<_, engine::Fault>(())
        })
        .unwrap();
}

pub(super) fn started(store: &mut Store) -> State {
    let state = State::new(store).unwrap();
    store
        .startup(0, 0, |flow| {
            Hosting.ensure_forum(&mut state.tx(flow)?);
            Ok::<_, engine::Fault>(())
        })
        .unwrap();
    state
}

#[test]
fn an_early_read_returns_an_unissued_identity_and_faults() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let Err(Failure::Fault(fault)) = store.startup(0, 0, |flow| {
        let read = state.read_tx(flow)?;
        assert!(!read.hosted_forum().is_set());
        assert!(!read.forums().contains(Hosting.forum(&read)));
        assert!(flow.faulted());
        Ok::<_, engine::Fault>(())
    }) else {
        panic!("expected startup read to fault")
    };
    assert_eq!(fault.kind, FaultKind::UnsetAtStartup);
    assert_eq!(fault.declaration, "Hosted Forum");
}
