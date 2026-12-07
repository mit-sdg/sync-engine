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
    let (state, hosting) = Hosting::install(&mut store).unwrap();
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
