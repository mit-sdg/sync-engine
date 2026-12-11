use engine::{Failure, FaultKind, Store, Time};
use forum::conversing::{
    Actions, Conversing, Item, Queries, RemoveRefusal, ReplyRefusal, StartRefusal, State,
};

use super::{outside, run};

#[test]
fn start_and_reply_place_items_with_their_parent_and_depth() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [question, answer, follow_up, unplaced] = outside(&mut store).map(Item::bind);

    let root = run(&mut store, 0, |flow| {
        Conversing
            .start(&mut state.tx(flow).unwrap(), question)
            .unwrap()
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let rows =
            Conversing.get_thread(&read, read.conversations().get(root.conversation).unwrap());
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].node, rows[0].item, rows[0].parent, rows[0].depth),
            (root.node, question, None, 0)
        );
        assert_eq!(
            Conversing.get_conversation(&read, read.nodes().get(root.node).unwrap()),
            Some(root.conversation)
        );
        assert_eq!(
            Conversing.get_node_by_item(&read, question),
            Some(root.node)
        );
        assert_eq!(Conversing.get_node_by_item(&read, unplaced), None);
        assert_eq!(
            Conversing.get_item(&read, read.nodes().get(root.node).unwrap()),
            question
        );
        assert_eq!(
            Conversing.parent_of(&read, read.nodes().get(root.node).unwrap()),
            None
        );
    });

    let (reply, nested) = run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let reply = Conversing.reply(&mut tx, answer, root.node).unwrap();
        let nested = Conversing.reply(&mut tx, follow_up, reply).unwrap();
        (reply, nested)
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Conversing
                .get_thread(&read, read.conversations().get(root.conversation).unwrap())
                .into_iter()
                .map(|row| (row.node, row.item, row.parent, row.depth))
                .collect::<Vec<_>>(),
            [
                (root.node, question, None, 0),
                (reply, answer, Some(root.node), 1),
                (nested, follow_up, Some(reply), 2)
            ]
        );
        assert_eq!(
            Conversing.parent_of(&read, read.nodes().get(reply).unwrap()),
            Some(root.node)
        );
        assert!(
            Conversing
                .has_children(&read, read.nodes().get(reply).unwrap())
                .0
        );
        assert!(
            !Conversing
                .has_children(&read, read.nodes().get(nested).unwrap())
                .0
        );
    });
}

#[test]
fn duplicate_placements_and_removing_a_parent_are_refused() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [question, answer] = outside(&mut store).map(Item::bind);
    let root = run(&mut store, 0, |flow| {
        Conversing
            .start(&mut state.tx(flow).unwrap(), question)
            .unwrap()
            .node
    });
    assert!(matches!(
        store.flow(0, 0, |flow| Conversing
            .start(&mut state.tx(flow).unwrap(), question)),
        Err(Failure::Refused(StartRefusal::ItemAlreadyInConversation))
    ));
    assert_eq!(
        store.flow(0, 0, |flow| Conversing.reply(
            &mut state.tx(flow).unwrap(),
            question,
            root
        )),
        Err(Failure::Refused(ReplyRefusal::ItemAlreadyInConversation))
    );
    run(&mut store, 0, |flow| {
        Conversing
            .reply(&mut state.tx(flow).unwrap(), answer, root)
            .unwrap()
    });
    assert_eq!(
        store.flow(0, 0, |flow| Conversing
            .remove(&mut state.tx(flow).unwrap(), root)),
        Err(Failure::Refused(RemoveRefusal::NodeHasChildren))
    );
}

#[test]
fn removal_keeps_the_conversation_until_the_last_node_and_missing_nodes_fault() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [question, answer] = outside(&mut store).map(Item::bind);
    let root = run(&mut store, 10, |flow| {
        Conversing
            .start(&mut state.tx(flow).unwrap(), question)
            .unwrap()
    });
    let reply = run(&mut store, 11, |flow| {
        Conversing
            .reply(&mut state.tx(flow).unwrap(), answer, root.node)
            .unwrap()
    });
    run(&mut store, 0, |flow| {
        assert_eq!(
            Conversing.remove(&mut state.tx(flow).unwrap(), reply),
            Ok(())
        );
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Conversing
                .get_thread(&read, read.conversations().get(root.conversation).unwrap())
                .len(),
            1
        );
        let rows = Conversing.get_conversations(&read, None);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].last_activity_at, Time(10));
    });
    run(&mut store, 0, |flow| {
        assert_eq!(
            Conversing.remove(&mut state.tx(flow).unwrap(), root.node),
            Ok(())
        );
        let read = state.read_tx(flow).unwrap();
        assert!(read.conversations().get(root.conversation).is_none());
        assert!(Conversing.get_conversations(&read, None).is_empty());
        assert!(read.nodes().get(root.node).is_none());
    });

    let unknown_parent = store.flow(0, 0, |flow| {
        Conversing.reply(&mut state.tx(flow).unwrap(), answer, root.node)
    });
    let unknown_node = store.flow(0, 0, |flow| {
        Conversing.remove(&mut state.tx(flow).unwrap(), root.node)
    });
    assert!(
        matches!(unknown_parent, Err(Failure::Fault(fault)) if fault.kind == FaultKind::MissingMember)
    );
    assert!(
        matches!(unknown_node, Err(Failure::Fault(fault)) if fault.kind == FaultKind::MissingMember)
    );
}

#[test]
fn conversation_lists_order_by_creation_or_last_activity() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [one, two, late] = outside(&mut store).map(Item::bind);
    let [first, second] = [(one, 10), (two, 20)].map(|(item, now)| {
        run(&mut store, now, |flow| {
            Conversing
                .start(&mut state.tx(flow).unwrap(), item)
                .unwrap()
        })
    });
    run(&mut store, 30, |flow| {
        Conversing
            .reply(&mut state.tx(flow).unwrap(), late, first.node)
            .unwrap();
    });

    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let created = Conversing.get_conversations(&read, None);
        assert_eq!(
            created
                .iter()
                .map(|r| (r.conversation, r.item))
                .collect::<Vec<_>>(),
            [(second.conversation, two), (first.conversation, one)]
        );
        let active = Conversing.get_conversations_by_last_activity(&read);
        assert_eq!(
            active.iter().map(|r| r.conversation).collect::<Vec<_>>(),
            [first.conversation, second.conversation]
        );
        assert_eq!(active[0].last_activity_at, Time(30));
    });
}

#[test]
fn thread_and_conversation_lists_break_time_ties_by_seq_order() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [one, two, tied, follow_up] = outside(&mut store).map(Item::bind);

    run(&mut store, 10, |flow| {
        let mut tx = state.tx(flow).unwrap();
        let first = Conversing.start(&mut tx, one).unwrap();
        let tied = Conversing.reply(&mut tx, tied, first.node).unwrap();
        let second = Conversing.start(&mut tx, two).unwrap();
        let later = Conversing.reply(&mut tx, follow_up, first.node).unwrap();

        let read = state.read_tx(flow).unwrap();
        let thread =
            Conversing.get_thread(&read, read.conversations().get(first.conversation).unwrap());
        assert_eq!(
            thread.iter().map(|r| r.node).collect::<Vec<_>>(),
            [first.node, tied, later]
        );
        let created = Conversing.get_conversations(&read, None);
        assert_eq!(created[0].conversation, second.conversation);
        let active = Conversing.get_conversations_by_last_activity(&read);
        assert_eq!(active[0].conversation, first.conversation);
        assert_eq!(active[0].last_activity_at, Time(10));

        let mut tx = state.tx(flow).unwrap();
        assert!(tx.nodes().move_before(later, tied));
        assert!(
            tx.conversations()
                .move_before(second.conversation, first.conversation)
        );

        let read = state.read_tx(flow).unwrap();
        let thread =
            Conversing.get_thread(&read, read.conversations().get(first.conversation).unwrap());
        assert_eq!(
            thread.iter().map(|row| row.node).collect::<Vec<_>>(),
            [first.node, later, tied]
        );
        assert_eq!(
            Conversing.get_conversations(&read, None)[0].conversation,
            first.conversation
        );
        assert_eq!(
            Conversing.get_conversations_by_last_activity(&read)[0].conversation,
            second.conversation
        );
    });
}
