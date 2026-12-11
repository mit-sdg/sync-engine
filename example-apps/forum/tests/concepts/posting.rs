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
        )
    });
    run(&mut store, 101, |flow| {
        let read = state.read_tx(flow).unwrap();
        let row = Posting
            .get_post(&read, read.posts().get(post).unwrap())
            .unwrap();
        assert_eq!(row.author, author);
        assert_eq!(row.content.0, "Hello all");
        assert_eq!(row.created_at, Time(100));
        assert_eq!(row.edited_at, None);
    });
    run(&mut store, 102, |flow| {
        Posting.edit(&mut state.tx(flow).unwrap(), post, Content("second".into()));
        let read = state.read_tx(flow).unwrap();
        let row = Posting
            .get_post(&read, read.posts().get(post).unwrap())
            .unwrap();
        assert_eq!(row.author, author);
        assert_eq!(row.content.0, "second");
        assert_eq!(row.created_at, Time(100));
        assert_eq!(row.edited_at, Some(Time(102)));
    });
    run(&mut store, 103, |flow| {
        Posting.delete(&mut state.tx(flow).unwrap(), post);
        assert!(state.read_tx(flow).unwrap().posts().get(post).is_none());
    });
    let edit = store.flow(104, 0, |flow| {
        Posting.edit(&mut state.tx(flow).unwrap(), post, Content("x".into()));
        Ok::<_, ()>(())
    });
    let delete = store.flow(105, 0, |flow| {
        Posting.delete(&mut state.tx(flow).unwrap(), post);
        Ok::<_, ()>(())
    });
    for result in [edit, delete] {
        assert!(
            matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::MissingMember)
        );
    }
}

#[test]
fn by_author_orders_by_time_then_later_post_in_the_seq() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [amara, noah, empty] = outside(&mut store).map(Author::bind);
    let [first, one, two, three, four] =
        [(amara, 0), (amara, 1), (noah, 2), (amara, 3), (amara, 3)].map(|(author, at)| {
            run(&mut store, at, |flow| {
                Posting.create(&mut state.tx(flow).unwrap(), author, Content(String::new()))
            })
        });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Posting.get_by_author(&read, amara),
            [four, three, one, first]
        );
        assert_eq!(Posting.get_by_author(&read, noah), [two]);
        assert!(Posting.get_by_author(&read, empty).is_empty());

        assert!(state.tx(flow).unwrap().posts().move_before(four, three));
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Posting.get_by_author(&read, amara),
            [three, four, one, first]
        );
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
        );
        let read = state.read_tx(flow).unwrap();
        let posts = read.posts();
        let post = posts.get(post).unwrap();
        assert_eq!(
            Posting.get_mentions(&read, post),
            ["Maya", "noah_2", "_"].map(|handle| Handle(handle.into()))
        );
        assert!(Posting.is_mentioned(&read, post, Handle("Maya".into())).0);
        assert!(!Posting.is_mentioned(&read, post, Handle("maya".into())).0);
        assert!(!Posting.is_mentioned(&read, post, Handle("noah".into())).0);
    });
}
