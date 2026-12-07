use engine::{Failure, FaultKind, Store, Time};
use forum::posting::{
    Actions, Author, Posting, Queries, State,
    values::{Content, Handle},
};

use super::{outside, run};

#[test]
fn create_edit_and_delete_keep_the_authored_fields() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [author] = outside(&mut store).map(Author::bind);
    let post = run(&mut store, 100, |flow| {
        Posting.create(
            &mut state.tx(flow).unwrap(),
            author,
            Content("Hello all".into()),
            Time(1),
        )
    });
    run(&mut store, 101, |flow| {
        let row = Posting
            .get_post(&state.read_tx(flow).unwrap(), post)
            .unwrap();
        assert_eq!(row.author, author);
        assert_eq!(row.content.0, "Hello all");
        assert_eq!(row.created_at, Time(1));
        assert_eq!(row.edited_at, None);
    });
    run(&mut store, 102, |flow| {
        assert_eq!(
            Posting.edit(
                &mut state.tx(flow).unwrap(),
                post,
                Content("second".into()),
                Time(3)
            ),
            post
        );
        let row = Posting
            .get_post(&state.read_tx(flow).unwrap(), post)
            .unwrap();
        assert_eq!(row.author, author);
        assert_eq!(row.content.0, "second");
        assert_eq!(row.created_at, Time(1));
        assert_eq!(row.edited_at, Some(Time(3)));
    });
    run(&mut store, 103, |flow| {
        Posting.delete(&mut state.tx(flow).unwrap(), post);
        assert!(
            Posting
                .get_post(&state.read_tx(flow).unwrap(), post)
                .is_none()
        );
    });
    let edit = store.flow(104, 0, |flow| {
        Ok::<_, ()>(Posting.edit(
            &mut state.tx(flow).unwrap(),
            post,
            Content("x".into()),
            Time(5),
        ))
    });
    let delete = store.flow(105, 0, |flow| {
        Posting.delete(&mut state.tx(flow).unwrap(), post);
        Ok::<_, ()>(())
    });
    for result in [edit.map(|_| ()), delete] {
        assert!(
            matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::MissingMember)
        );
    }
}

#[test]
fn by_author_orders_by_time_then_later_record() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [amara, noah, empty] = outside(&mut store).map(Author::bind);
    let [one, two, three, four, backdated] = run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        [(amara, 1), (noah, 2), (amara, 3), (amara, 3), (amara, 0)]
            .map(|(author, at)| Posting.create(&mut tx, author, Content(String::new()), Time(at)))
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Posting.get_by_author(&read, amara),
            [four, three, one, backdated]
        );
        assert_eq!(Posting.get_by_author(&read, noah), [two]);
        assert!(Posting.get_by_author(&read, empty).is_empty());
    });
}

#[test]
fn mentions_are_distinct_case_sensitive_handles_in_first_appearance_order() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [author] = outside(&mut store).map(Author::bind);
    run(&mut store, 0, |flow| {
        let post = Posting.create(
            &mut state.tx(flow).unwrap(),
            author,
            Content("@Maya; x@noah_2 @Maya @_ @é @".into()),
            Time(0),
        );
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Posting.get_mentions(&read, post),
            ["Maya", "noah_2", "_"].map(|handle| Handle(handle.into()))
        );
        assert!(Posting.is_mentioned(&read, post, Handle("Maya".into())));
        assert!(!Posting.is_mentioned(&read, post, Handle("maya".into())));
        assert!(!Posting.is_mentioned(&read, post, Handle("noah".into())));
    });
}
