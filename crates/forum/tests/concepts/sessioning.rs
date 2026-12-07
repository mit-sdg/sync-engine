use engine::{
    Failure, FaultKind, Promise, Store,
    wire::{Value, Wire, WireCx},
};
use forum::sessioning::{
    Actions, EndRefusal, Queries, Sessioning, State, User,
    values::{Time, Token},
};

use super::{outside, run, store_with_test_entropy};

const START: u64 = 1_784_462_400_000;
const EXPIRY: u64 = START + 86_400_000;

#[test]
fn start_uses_flow_time_and_store_entropy() {
    let mut store = store_with_test_entropy();
    let state = State::new(&mut store).unwrap();
    let [maya] = outside(&mut store).map(User::bind);
    let started = run(&mut store, START, |flow| {
        Sessioning.start(&mut state.tx(flow).unwrap(), maya)
    });
    assert_eq!(started.expires_at, Time(EXPIRY));
    let wire = WireCx::default();
    assert_eq!(
        started.session.encode(&wire),
        Value::String("01".repeat(32))
    );
    assert_eq!(
        Token::decode(&started.session.encode(&wire), &wire).unwrap(),
        started.session
    );
    run(&mut store, EXPIRY - 1, |flow| {
        assert_eq!(
            Sessioning.get_user(&state.read_tx(flow).unwrap(), started.session),
            Some(maya)
        );
    });
}

#[test]
fn end_returns_the_token_and_removes_its_session() {
    let mut store = store_with_test_entropy();
    let state = State::new(&mut store).unwrap();
    let [maya] = outside(&mut store).map(User::bind);
    let token = run(&mut store, START, |flow| {
        Sessioning.start(&mut state.tx(flow).unwrap(), maya).session
    });
    let ended = store.flow(START + 1, 0, |flow| {
        Sessioning.end(&mut state.tx(flow).unwrap(), token.clone())
    });
    assert_eq!(ended, Ok(token.clone()));
    run(&mut store, EXPIRY - 1, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Sessioning.get_user(&read, token.clone()), None);
        assert!(!Sessioning.is_expired(&read, token.clone()));
    });
    assert_eq!(
        store.flow(EXPIRY - 1, 0, |flow| Sessioning
            .end(&mut state.tx(flow).unwrap(), token)),
        Err(Failure::Refused(EndRefusal::SessionNotFound)),
    );
}

#[test]
fn unknown_tokens_do_not_answer_or_count_as_expired_and_cannot_be_ended() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let unknown = Token("no-such-session".into());
    run(&mut store, EXPIRY, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Sessioning.get_user(&read, unknown.clone()), None);
        assert!(!Sessioning.is_expired(&read, unknown.clone()));
    });
    assert_eq!(
        store.flow(EXPIRY, 0, |flow| Sessioning
            .end(&mut state.tx(flow).unwrap(), unknown)),
        Err(Failure::Refused(EndRefusal::SessionNotFound)),
    );
}

#[test]
fn end_all_removes_only_the_users_sessions_and_is_idempotent() {
    let mut store = store_with_test_entropy();
    let state = State::new(&mut store).unwrap();
    let [maya, omar] = outside(&mut store).map(User::bind);
    let [a, b, other] = run(&mut store, START, |flow| {
        let mut tx = state.tx(flow).unwrap();
        [maya, maya, omar].map(|user| Sessioning.start(&mut tx, user).session)
    });
    assert_ne!(a, b);
    run(&mut store, START + 1, |flow| {
        assert_eq!(
            Sessioning.end_all_for_user(&mut state.tx(flow).unwrap(), maya),
            maya
        );
        let read = state.read_tx(flow).unwrap();
        assert_eq!(Sessioning.get_user(&read, a), None);
        assert_eq!(Sessioning.get_user(&read, b), None);
        assert_eq!(Sessioning.get_user(&read, other), Some(omar));
    });
    run(&mut store, START + 2, |flow| {
        assert_eq!(
            Sessioning.end_all_for_user(&mut state.tx(flow).unwrap(), maya),
            maya
        );
    });
}

#[test]
fn expiry_boundary_is_exclusive_even_with_a_fresh_implementation() {
    let mut store = store_with_test_entropy();
    let state = State::new(&mut store).unwrap();
    let [maya] = outside(&mut store).map(User::bind);
    let first = Sessioning;
    let token = run(&mut store, START, |flow| {
        first.start(&mut state.tx(flow).unwrap(), maya).session
    });
    let restarted = Sessioning;
    run(&mut store, EXPIRY - 1, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(restarted.get_user(&read, token.clone()), Some(maya));
        assert!(!restarted.is_expired(&read, token.clone()));
    });
    run(&mut store, EXPIRY, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(restarted.get_user(&read, token.clone()), None);
        assert!(restarted.is_expired(&read, token.clone()));
    });
    assert_eq!(
        store.flow(EXPIRY, 0, |flow| restarted
            .end(&mut state.tx(flow).unwrap(), token.clone())),
        Ok(token),
    );
}

#[test]
fn unavailable_token_entropy_does_not_commit_a_session() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [maya] = outside(&mut store).map(User::bind);
    let result = store.flow(START, 0, |flow| {
        Ok::<_, engine::Fault>(Sessioning.start(&mut state.tx(flow)?, maya))
    });
    assert!(
        matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::EntropyUnavailable)
    );
    run(&mut store, START, |flow| {
        assert_eq!(state.read_tx(flow).unwrap().sessions().iter().count(), 0);
    });
}

#[test]
fn repeating_entropy_cannot_issue_a_token_already_in_use() {
    let mut store = Store::with_entropy(|bytes| {
        bytes.fill(1);
        Ok(())
    })
    .unwrap();
    let state = State::new(&mut store).unwrap();
    let [maya, omar] = outside(&mut store).map(User::bind);
    let token = run(&mut store, START, |flow| {
        Sessioning.start(&mut state.tx(flow).unwrap(), maya).session
    });
    let result = store.flow(START, 0, |flow| {
        Ok::<_, engine::Fault>(Sessioning.start(&mut state.tx(flow)?, omar))
    });
    assert!(
        matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::Unique))
    );
    run(&mut store, START, |flow| {
        assert_eq!(
            Sessioning.get_user(&state.read_tx(flow).unwrap(), token),
            Some(maya)
        );
    });
}
