use engine::{
    Failure, Store, Time,
    wire::{Value, Wire, WireCx},
};
use forum::flagging::{
    Actions, DismissRefusal, FlagId, FlagRefusal, Flagging, Queries, Stage, State, Target,
    UpholdRefusal, User, values::Reason,
};

use super::{outside, run};

fn setup() -> (Store, State, [User; 2], [Target; 3]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let users = outside(&mut store).map(User::bind);
    let targets = outside(&mut store).map(Target::bind);
    (store, state, users, targets)
}

fn flag(
    store: &mut Store,
    state: &State,
    reporter: User,
    target: Target,
    reason: &str,
    at: u64,
) -> FlagId {
    store
        .flow(at, 0, |flow| {
            Flagging.flag(
                &mut state.tx(flow).unwrap(),
                reporter,
                target,
                Reason(reason.into()),
            )
        })
        .unwrap()
}

#[test]
fn flags_read_in_sequence_order_and_queue_counts_busiest_first() {
    let (mut store, state, [sam, rita], [first, second, third]) = setup();
    let third_flag = flag(&mut store, &state, sam, third, "spam", 40);
    let id = flag(&mut store, &state, sam, first, "spam", 40);
    let next = flag(&mut store, &state, rita, first, "off-topic", 50);
    let second_flag = flag(&mut store, &state, sam, second, "spam", 60);
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let flags = Flagging
            .get_flags(&read, first)
            .into_iter()
            .map(|row| {
                (
                    row.flag,
                    row.reporter,
                    row.reason,
                    row.stage,
                    row.created_at,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            flags,
            [
                (id, sam, Reason("spam".into()), Stage::Open, Time(40)),
                (
                    next,
                    rita,
                    Reason("off-topic".into()),
                    Stage::Open,
                    Time(50)
                ),
            ]
        );
        let queue = Flagging
            .get_open_targets(&read)
            .into_iter()
            .map(|row| (row.target, row.count.0))
            .collect::<Vec<_>>();
        assert_eq!(queue, [(first, 2), (third, 1), (second, 1)]);
    });
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let mut flags = tx.flags();
        assert!(flags.move_before(second_flag, third_flag));
        assert!(flags.move_before(next, id));
        let read = state.read_tx(flow).unwrap();
        let flags: Vec<_> = Flagging
            .get_flags(&read, first)
            .into_iter()
            .map(|row| row.flag)
            .collect();
        assert_eq!(flags, [next, id]);
        let queue: Vec<_> = Flagging
            .get_open_targets(&read)
            .into_iter()
            .map(|row| (row.target, row.count.0))
            .collect();
        assert_eq!(queue, [(first, 2), (second, 1), (third, 1)]);
    });
}

#[test]
fn a_second_open_flag_by_the_same_reporter_is_refused() {
    let (mut store, state, [sam, _], [post, ..]) = setup();
    flag(&mut store, &state, sam, post, "spam", 10);
    assert_eq!(
        store.flow(0, 0, |flow| Flagging.flag(
            &mut state.tx(flow).unwrap(),
            sam,
            post,
            Reason("again".into())
        )),
        Err(Failure::Refused(FlagRefusal::FlagAlreadyExists))
    );
}

#[test]
fn settling_all_open_flags_and_the_reporter_can_flag_again() {
    let (mut store, state, [sam, rita], [post, ..]) = setup();
    let id = flag(&mut store, &state, sam, post, "spam", 10);
    flag(&mut store, &state, rita, post, "off-topic", 10);
    assert_eq!(
        store.flow(0, 0, |flow| Flagging
            .dismiss(&mut state.tx(flow).unwrap(), post)),
        Ok(())
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let stages = Flagging
            .get_flags(&read, post)
            .into_iter()
            .map(|row| row.stage)
            .collect::<Vec<_>>();
        assert_eq!(stages, [Stage::Dismissed, Stage::Dismissed]);
        assert!(Flagging.get_open_targets(&read).is_empty());
    });
    assert_ne!(flag(&mut store, &state, sam, post, "still spam", 20), id);
    assert_eq!(
        store.flow(0, 0, |flow| Flagging
            .uphold(&mut state.tx(flow).unwrap(), post)),
        Ok(())
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let stages = Flagging
            .get_flags(&read, post)
            .into_iter()
            .map(|row| row.stage)
            .collect::<Vec<_>>();
        assert_eq!(stages, [Stage::Dismissed, Stage::Dismissed, Stage::Upheld]);
        assert_eq!(
            stages[2].encode(&WireCx::default()),
            Value::String("Upheld".into())
        );
    });
}

#[test]
fn settling_refuses_targets_without_open_flags() {
    let (mut store, state, _, [empty, ..]) = setup();
    assert_eq!(
        store.flow(0, 0, |flow| Flagging
            .uphold(&mut state.tx(flow).unwrap(), empty)),
        Err(Failure::Refused(UpholdRefusal::NoOpenFlags))
    );
    assert_eq!(
        store.flow(0, 0, |flow| Flagging
            .dismiss(&mut state.tx(flow).unwrap(), empty)),
        Err(Failure::Refused(DismissRefusal::NoOpenFlags))
    );
}

#[test]
fn clearing_a_target_removes_its_open_and_closed_flags_and_is_idempotent() {
    let (mut store, state, [sam, rita], [post, other, _]) = setup();
    flag(&mut store, &state, sam, post, "spam", 10);
    store
        .flow(0, 0, |flow| {
            Flagging.dismiss(&mut state.tx(flow).unwrap(), post)
        })
        .unwrap();
    flag(&mut store, &state, rita, post, "off-topic", 10);
    flag(&mut store, &state, sam, other, "spam", 10);
    run(&mut store, 0, |flow| {
        Flagging.clear_target(&mut state.tx(flow).unwrap(), post);
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Flagging.get_flags(&read, post).is_empty());
        assert_eq!(Flagging.get_flags(&read, other).len(), 1);
    });
    run(&mut store, 0, |flow| {
        Flagging.clear_target(&mut state.tx(flow).unwrap(), post);
    });
}
