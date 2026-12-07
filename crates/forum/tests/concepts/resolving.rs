use engine::{Failure, Store, Time};
use forum::resolving::{Actions, Answer, ClearRefusal, Queries, Question, Resolving, State, User};

use super::{outside, run};

fn setup() -> (Store, State, [Question; 2], [Answer; 2], [User; 2]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let questions = outside(&mut store).map(Question::bind);
    let answers = outside(&mut store).map(Answer::bind);
    let users = outside(&mut store).map(User::bind);
    (store, state, questions, answers, users)
}

#[test]
fn acceptance_marks_the_answer_with_who_and_when() {
    let (mut store, state, [question, _], [answer, _], [lena, _]) = setup();
    run(&mut store, 0, |flow| {
        assert_eq!(
            Resolving.accept(
                &mut state.tx(flow).unwrap(),
                question,
                answer,
                lena,
                Time(10)
            ),
            question
        );
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Resolving.is_resolved(&read, question));
        let row = Resolving.get_resolution(&read, question).unwrap();
        assert_eq!(
            (row.answer, row.resolved_by, row.resolved_at),
            (answer, lena, Time(10))
        );
        assert_eq!(Resolving.get_questions_answered(&read, answer), [question]);
    });
}

#[test]
fn acceptance_replaces_the_previous_answer_and_updates_reverse_lookups() {
    let (mut store, state, [first, second], [old, new], [lena, bo]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Resolving.accept(&mut tx, second, old, lena, Time(10));
        Resolving.accept(&mut tx, first, new, lena, Time(10));
    });
    run(&mut store, 0, |flow| {
        assert_eq!(
            Resolving.accept(&mut state.tx(flow).unwrap(), second, new, bo, Time(20)),
            second
        );
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let row = Resolving.get_resolution(&read, second).unwrap();
        assert_eq!(
            (row.answer, row.resolved_by, row.resolved_at),
            (new, bo, Time(20))
        );
        assert!(Resolving.get_questions_answered(&read, old).is_empty());
        assert_eq!(
            Resolving.get_questions_answered(&read, new),
            [second, first]
        );
    });
}

#[test]
fn clear_removes_the_resolution_and_refuses_when_there_is_none() {
    let (mut store, state, [question, _], [answer, _], [lena, _]) = setup();
    run(&mut store, 0, |flow| {
        Resolving.accept(
            &mut state.tx(flow).unwrap(),
            question,
            answer,
            lena,
            Time(10),
        );
    });
    assert_eq!(
        store.flow(0, 0, |flow| Resolving
            .clear(&mut state.tx(flow).unwrap(), question)),
        Ok(question)
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(!Resolving.is_resolved(&read, question));
        assert!(Resolving.get_resolution(&read, question).is_none());
        assert!(Resolving.get_questions_answered(&read, answer).is_empty());
    });
    assert_eq!(
        store.flow(0, 0, |flow| Resolving
            .clear(&mut state.tx(flow).unwrap(), question)),
        Err(Failure::Refused(ClearRefusal::ResolutionNotFound))
    );
}
