use engine::{Failure, Store, Time};
use forum::reacting::{
    Actions, Person, Queries, ReactRefusal, Reacting, State, Target, UnreactRefusal, values::Kind,
};

use super::{outside, run};

fn setup() -> (Store, State, [Person; 2], [Target; 2]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let people = outside(&mut store).map(Person::bind);
    let targets = outside(&mut store).map(Target::bind);
    (store, state, people, targets)
}

fn kind(name: &str) -> Kind {
    Kind(name.into())
}

#[test]
fn reaction_kinds_and_reactors_coexist_in_creation_order() {
    let (mut store, state, [mara, noah], [post, _]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = Reacting
            .react(&mut tx, noah, post, kind("up"), Time(20))
            .unwrap();
        let second = Reacting
            .react(&mut tx, mara, post, kind("up"), Time(5))
            .unwrap();
        let third = Reacting
            .react(&mut tx, mara, post, kind("heart"), Time(5))
            .unwrap();
        let read = state.read_tx(flow).unwrap();
        let rows: Vec<_> = Reacting
            .get_reactions_for_target(&read, post)
            .into_iter()
            .map(|row| (row.reaction, row.reactor, row.kind))
            .collect();
        assert_eq!(
            rows,
            [
                (first, noah, kind("up")),
                (second, mara, kind("up")),
                (third, mara, kind("heart"))
            ]
        );
    });
}

#[test]
fn repeated_reaction_is_refused() {
    let (mut store, state, [noah, _], [post, _]) = setup();
    run(&mut store, 0, |flow| {
        Reacting
            .react(
                &mut state.tx(flow).unwrap(),
                noah,
                post,
                kind("up"),
                Time(10),
            )
            .unwrap();
    });
    assert_eq!(
        store.flow(0, 0, |flow| Reacting.react(
            &mut state.tx(flow).unwrap(),
            noah,
            post,
            kind("up"),
            Time(20)
        )),
        Err(Failure::Refused(ReactRefusal::ReactionAlreadyExists))
    );
}

#[test]
fn unreact_removes_only_the_named_reaction_and_refuses_repetition() {
    let (mut store, state, [noah, _], [post, _]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let up = Reacting
            .react(&mut tx, noah, post, kind("up"), Time(10))
            .unwrap();
        Reacting
            .react(&mut tx, noah, post, kind("heart"), Time(10))
            .unwrap();
        assert_eq!(Reacting.unreact(&mut tx, noah, post, kind("up")), Ok(up));
        let read = state.read_tx(flow).unwrap();
        let kinds: Vec<_> = Reacting
            .get_reactions_for_target(&read, post)
            .into_iter()
            .map(|row| row.kind)
            .collect();
        assert_eq!(kinds, [kind("heart")]);
    });
    assert_eq!(
        store.flow(0, 0, |flow| Reacting.unreact(
            &mut state.tx(flow).unwrap(),
            noah,
            post,
            kind("up")
        )),
        Err(Failure::Refused(UnreactRefusal::ReactionNotFound))
    );
}

#[test]
fn clear_target_reaches_all_reactors_and_is_idempotent() {
    let (mut store, state, [noah, mara], [post, other]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for (person, target) in [(noah, post), (mara, post), (mara, other)] {
            Reacting
                .react(&mut tx, person, target, kind("up"), Time(10))
                .unwrap();
        }
        for _ in 0..2 {
            assert_eq!(
                Reacting.clear_target(&mut state.tx(flow).unwrap(), post),
                post
            );
            let read = state.read_tx(flow).unwrap();
            assert!(Reacting.get_reactions_for_target(&read, post).is_empty());
            assert!(Reacting.count_by_kind(&read, post).is_empty());
            assert_eq!(Reacting.get_reactions_for_target(&read, other).len(), 1);
        }
    });
}

#[test]
fn queries_answer_counts_in_first_occurrence_order_and_reactions_by_person() {
    let (mut store, state, [noah, mara], [post, other]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Reacting
            .react(&mut tx, noah, post, kind("up"), Time(10))
            .unwrap();
        let up = Reacting
            .react(&mut tx, mara, post, kind("up"), Time(10))
            .unwrap();
        let heart = Reacting
            .react(&mut tx, mara, post, kind("heart"), Time(10))
            .unwrap();
        let open = Reacting
            .react(&mut tx, mara, other, kind("anything"), Time(10))
            .unwrap();
        let read = state.read_tx(flow).unwrap();
        let counts: Vec<_> = Reacting
            .count_by_kind(&read, post)
            .into_iter()
            .map(|row| (row.kind, row.count))
            .collect();
        assert_eq!(counts, [(kind("up"), 2), (kind("heart"), 1)]);
        assert!(Reacting.has_reacted(&read, noah, post, kind("up")));
        assert!(!Reacting.has_reacted(&read, noah, post, kind("heart")));
        let rows: Vec<_> = Reacting
            .get_reactions_by_user(&read, mara)
            .into_iter()
            .map(|row| (row.reaction, row.target, row.kind))
            .collect();
        assert_eq!(
            rows,
            [
                (up, post, kind("up")),
                (heart, post, kind("heart")),
                (open, other, kind("anything"))
            ]
        );
    });
}
