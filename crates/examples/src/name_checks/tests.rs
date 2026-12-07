use engine::{Failure, Fault, FaultKind, Origin, Store as EngineStore};

use super::{values::Code, *};

fn done_later(later_code: u64) -> Task {
    Task {
        status: TaskStatus::Done {
            edit: engine::Sequence::new(),
            later_code: Code(later_code),
            phase: DoneTaskPhase::DoneLater {
                later_code_field: Code(7),
            },
        },
    }
}

fn new_state(store: &mut EngineStore) -> State {
    State::new(
        store,
        Initial {
            settings: Settings {
                code: Code(1),
                codes: engine::Set::new(),
            },
        },
    )
    .unwrap()
}

fn initialize(tx: &mut Tx<'_>) -> EntryId {
    let entry = tx.flow().add(Entry {
        code: Code(1),
        flow: Code(2),
        id: Code(3),
        row: Code(4),
        value: Code(5),
        facts: Code(6),
        outputs: engine::Pairs::new(),
    });
    tx.main_entry().set(
        entry,
        MainEntry {
            picks: engine::Set::new(),
        },
    );
    entry
}

#[test]
fn a_nested_stage_key_uses_both_enclosing_and_inner_fields() {
    let mut store = EngineStore::new().unwrap();
    let mut state = new_state(&mut store);
    let first = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            initialize(&mut tx);
            let mut tasks = tx.tasks();
            let first = tasks.add(done_later(1));
            assert_eq!(
                tasks.find_done_later_by_later_code_and_later_code_field(&Code(1), &Code(7)),
                Some(first)
            );
            Ok::<_, Fault>(first)
        })
        .unwrap();
    let Err(Failure::Fault(duplicate)) = store.flow(0, 0, |flow| {
        Ok::<_, Fault>(state.tx(flow)?.tasks().add(done_later(1)))
    }) else {
        panic!("a duplicate nested stage key committed");
    };
    assert_eq!(duplicate.kind, FaultKind::Promise(engine::Promise::Unique));

    let second = store
        .flow(0, 0, |flow| {
            Ok::<_, Fault>(state.tx(flow)?.tasks().add(done_later(2)))
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            tx.done_task_edit(second).append(Code(5));
            assert_eq!(
                tx.done_task_edit(second)
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                [Code(5)]
            );
            let mut tasks = tx.tasks();
            for (later_code, id) in [(1, first), (2, second)] {
                assert_eq!(
                    tasks.find_done_later_by_later_code_and_later_code_field(
                        &Code(later_code),
                        &Code(7)
                    ),
                    Some(id)
                );
            }
            assert_eq!(
                tasks.find_done_later_by_later_code_and_later_code_field(&Code(7), &Code(7)),
                None
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn generated_names_do_not_capture_fields_or_types() {
    let mut store = EngineStore::new().unwrap();
    let mut state = new_state(&mut store);
    let outputs = Origin::new(&mut store).unwrap();
    store
        .startup(0, 0, |flow| {
            let id = outputs.allocate(flow)?;
            let output = Output::bind(id);
            let user = User::bind(id);
            let mut tx = state.tx(flow)?;
            let entry = initialize(&mut tx);
            let mut posts = tx.posts();
            let post = posts.add(Post {
                user,
                state: StateType::bind(id),
                tx: TxType::bind(id),
                store: Store::bind(id),
                visibility: PostVisibility::ByUser { delegate: user },
            });
            assert_eq!(posts.by_user().collect::<Vec<_>>(), [post]);
            assert_eq!(posts.by_user_field(user).collect::<Vec<_>>(), [post]);
            assert_eq!(posts.by_by_user_delegate(user).collect::<Vec<_>>(), [post]);
            posts.set_visibility(post, PostVisibility::Everyone);
            assert_eq!(posts.by_by_user_delegate(user).next(), None);
            let item = tx.option().add(Item {
                code: Some(Code(9)),
            });
            assert_eq!(tx.option().get(item).unwrap().code(), &Some(Code(9)));
            tx.done_flow().add(entry);
            assert_eq!(tx.done_flow().find_by_code(&Code(1)), Some(entry));
            tx.outputs().set(output, OutputFields { code: Code(10) });
            {
                let mut pairs = tx.entry_outputs(entry);
                assert!(pairs.set(
                    output,
                    EntryOutput {
                        label: Code(11),
                        owner: Some(user)
                    }
                ));
            }
            assert_eq!(tx.flow().by_outputs(output).collect::<Vec<_>>(), [entry]);
            assert_eq!(
                tx.flow().by_outputs_owner(user).collect::<Vec<_>>(),
                [entry]
            );
            {
                let mut pairs = tx.entry_outputs(entry);
                assert!(!pairs.set(
                    output,
                    EntryOutput {
                        label: Code(12),
                        owner: None
                    }
                ));
                assert_eq!(pairs.get(output).unwrap().label(), &Code(12));
                assert_eq!(pairs.find_by_label(&Code(12)), Some(output));
                assert_eq!(pairs.find_by_label(&Code(11)), None);
                assert!(pairs.remove(output));
                assert!(!pairs.remove(output));
            }
            assert_eq!(tx.flow().by_outputs(output).next(), None);
            assert_eq!(tx.flow().by_outputs_owner(user).next(), None);
            assert_eq!(tx.picked_output_badges().iter().count(), 0);
            tx.picked_output().set(
                output,
                PickedOutput {
                    badges: engine::Set::new(),
                },
            );
            assert!(tx.picked_output_badges().add(Code(30)));
            assert_eq!(tx.picked_output().get(), Some(output));
            assert!(tx.outputs().remove(output));
            assert_eq!(tx.picked_output().get(), None);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn reading_an_unset_singleton_subset_before_setting_it_does_not_fault() {
    let mut store = EngineStore::new().unwrap();
    let mut state = new_state(&mut store);
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.main_entry().fields().is_none());
            assert_eq!(tx.main_entry_picks().iter().count(), 0);
            initialize(&mut tx);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn classifications_on_plain_and_singleton_subsets_follow_their_own_rows() {
    let mut store = EngineStore::new().unwrap();
    let mut state = new_state(&mut store);
    let (large, featured) = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            initialize(&mut tx);
            let large = tx.boxes().add(Box { code: Code(1) });
            let featured = tx.boxes().add(Box { code: Code(2) });
            tx.big_boxes().add(
                large,
                BigBox {
                    label: BigBoxLabel::Marked { mark: Code(3) },
                },
            );
            tx.featured_box().set(
                featured,
                FeaturedBox {
                    placement: FeaturedBoxPlacement::Shown { display: Code(4) },
                },
            );
            Ok::<_, Fault>((large, featured))
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert_eq!(tx.boxes().marked().collect::<Vec<_>>(), [large]);
            assert_eq!(tx.boxes().shown().collect::<Vec<_>>(), [featured]);
            assert_eq!(tx.boxes().find_marked_by_mark(&Code(3)), Some(large));
            tx.big_boxes().set_label(large, BigBoxLabel::Unmarked);
            tx.featured_box().clear();
            Ok::<_, Fault>(())
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.big_boxes().contains(large));
            assert!(tx.boxes().contains(featured));
            assert_eq!(tx.boxes().marked().next(), None);
            assert_eq!(tx.boxes().shown().next(), None);
            assert_eq!(tx.boxes().find_marked_by_mark(&Code(3)), None);
            Ok::<_, Fault>(())
        })
        .unwrap();
}
