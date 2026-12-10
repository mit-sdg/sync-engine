use engine::{Failure, Fault, FaultKind, Promise, Store};

use super::{
    values::{Alias, Code, Step},
    *,
};

pub(super) fn task(priority: u64, next: Option<TaskId>) -> Task {
    Task {
        next,
        priority: Code(priority),
        alias: None,
        status: TaskStatus::Done {
            notes: engine::Sequence::new(),
        },
        trail: engine::Sequence::new(),
        parts: engine::Pairs::new(),
    }
}

fn fault<T>(result: Result<T, Failure<Fault>>, kind: FaultKind, declaration: &str) -> Fault {
    let Err(Failure::Fault(fault)) = result else {
        panic!("expected fault for {declaration}")
    };
    assert_eq!(fault.kind, kind);
    assert_eq!(fault.declaration, declaration);
    fault
}

#[test]
fn a_required_singleton_subset_faults_when_read_before_startup_sets_it() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    for _ in 0..2 {
        fault(
            store.flow(0, 0, |flow| {
                assert!(!state.tx(flow)?.root_task().is_set());
                let root = state.read_tx(flow)?.root_task().get();
                assert!(!state.read_tx(flow)?.tasks().contains(root));
                Ok(())
            }),
            FaultKind::UnsetAtStartup,
            "Root Task",
        );
    }
    store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().append(task(1, None));
            tx.root_task().set(root);
            assert_eq!(tx.root_task().get(), root);
            Ok::<_, Fault>(())
        })
        .unwrap();
    store.flow(0, 0, |_| Ok::<_, Fault>(())).unwrap();
}

#[test]
fn reservations_allow_cycles_and_a_failed_flow_does_not_publish_its_identity() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let labels = engine::Origin::new(&mut store).unwrap();
    let (one, two) = store
        .startup(0, 0, |flow| {
            let label = Label::bind(labels.allocate(flow)?);
            let mut tx = state.tx(flow)?;
            let badge = tx.badges().add();
            assert!(tx.badges().contains(badge));
            let marker = tx.markers().add(Marker { label });
            assert_eq!(*tx.markers().get(marker).unwrap().label(), label);
            assert!(tx.defaults().get().parts().is_empty());
            let one = tx.tasks().reserve();
            let two = tx.tasks().reserve();
            assert!(tx.tasks().get(one).is_none());
            tx.tasks().fill(one, task(1, Some(two)));
            tx.tasks().fill(two, task(2, Some(one)));
            tx.root_task().set(one);
            Ok::<_, Fault>((one, two))
        })
        .unwrap();

    let mut escaped = None;
    fault(
        store.flow(1, 0, |flow| {
            escaped = Some(state.tx(flow)?.tasks().reserve());
            Ok(())
        }),
        FaultKind::Promise(Promise::Required),
        "Tasks",
    );

    store
        .flow(2, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.tasks().get(escaped.unwrap()).is_none());
            let three = tx.tasks().append(task(3, None));
            assert_ne!(Some(three), escaped);
            assert!(tx.tasks().move_before(three, two));
            assert_eq!(tx.tasks().iter().collect::<Vec<_>>(), [one, three, two]);
            tx.tasks().set_alias(three, Some(Alias(3)));
            assert_eq!(tx.tasks().find_by_alias(&Alias(3)), Some(three));
            tx.task_trail(one).append(two);
            tx.task_trail(one).append(three);
            tx.task_trail(one).append(two);
            assert!(tx.task_trail(one).move_before(2, 0));
            assert_eq!(
                tx.task_trail(one).iter().copied().collect::<Vec<_>>(),
                [two, two, three]
            );
            assert_eq!(tx.task_trail(one).remove(0), Some(two));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[cfg(debug_assertions)]
#[test]
fn sets_follow_the_flow_seed_and_sequences_follow_their_stored_order() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let labels = engine::Origin::new(&mut store).unwrap();
    let (label, tasks, parts, markers) = store
        .startup(0, 0, |flow| {
            let label = Label::bind(labels.allocate(flow)?);
            let mut tx = state.tx(flow)?;
            let tasks = [1, 2].map(|priority| tx.tasks().append(task(priority, None)));
            let [first, second] = tasks;
            tx.root_task().set(first);
            assert!(tx.tasks().move_before(second, first));
            let parts = [1, 2].map(|code| {
                tx.parts().add(Part {
                    code: Code(code),
                    readiness: PartReadiness::Ready,
                })
            });
            for (index, (task, part)) in tasks.into_iter().zip(parts).enumerate() {
                tx.flagged_tasks().add(task);
                assert!(tx.defaults_parts().add(part));
                assert!(tx.task_parts(first).set(
                    part,
                    TaskPart {
                        step: Step(index as u64),
                    }
                ));
                tx.task_trail(first).append(task);
            }
            assert_eq!(tx.parts().iter().collect::<Vec<_>>(), [parts[1], parts[0]]);
            let markers = [0, 1].map(|_| tx.markers().add(Marker { label }));
            Ok::<_, Fault>((label, tasks, parts, markers))
        })
        .unwrap();

    let check = |flow: &engine::Flow<'_>, reverse: bool| {
        let read = state.read_tx(flow).unwrap();
        let [first, second] = tasks;
        let (mut expected_tasks, mut expected_parts, mut expected_markers) =
            (tasks, parts, markers);
        if reverse {
            expected_tasks.reverse();
            expected_parts.reverse();
            expected_markers.reverse();
        }
        assert_eq!(read.parts().iter().collect::<Vec<_>>(), expected_parts);
        assert_eq!(read.parts().ready().collect::<Vec<_>>(), expected_parts);
        assert_eq!(read.tasks().done().collect::<Vec<_>>(), [second, first]);
        assert_eq!(
            read.flagged_tasks().iter().collect::<Vec<_>>(),
            expected_tasks
        );
        assert_eq!(
            read.defaults_parts().iter().copied().collect::<Vec<_>>(),
            expected_parts
        );
        assert_eq!(
            read.task_parts(first)
                .iter()
                .map(|(&part, _)| part)
                .collect::<Vec<_>>(),
            expected_parts
        );
        assert_eq!(
            read.markers().by_label(label).collect::<Vec<_>>(),
            expected_markers
        );
        assert_eq!(read.tasks().iter().collect::<Vec<_>>(), [second, first]);
        assert_eq!(
            read.task_trail(first).iter().copied().collect::<Vec<_>>(),
            tasks
        );
    };

    let first_draw = store
        .flow(0, 0, |flow| {
            check(flow, true);
            Ok::<_, ()>(flow.random())
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            assert_eq!(flow.random(), first_draw);
            check(flow, true);
            Ok::<_, ()>(())
        })
        .unwrap();
    store
        .flow(0, 2, |flow| {
            check(flow, false);
            Ok::<_, ()>(())
        })
        .unwrap();
    store
        .read(1, |flow| {
            check(flow, true);
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn reverse_indexes_guard_a_referenced_set_member_and_stage() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let (root, child, review) = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().append(task(1, None));
            let child = tx.tasks().append(task(2, None));
            let review = tx.reviews().add(Review { done_task: child });
            tx.root_task().set(root);
            tx.featured_task().set(child);
            tx.done_task_notes(root).append(child);
            assert_eq!(tx.tasks().by_done_notes(child).collect::<Vec<_>>(), [root]);
            assert_eq!(
                tx.reviews().by_done_task(child).collect::<Vec<_>>(),
                [review]
            );
            Ok::<_, Fault>((root, child, review))
        })
        .unwrap();

    let problem = fault(
        store.flow(1, 0, |flow| {
            state.tx(flow)?.tasks().set_status(child, TaskStatus::Todo);
            Ok(())
        }),
        FaultKind::Promise(Promise::SubsetMember),
        "Reviews.doneTask",
    );
    assert_eq!(
        problem.to_string(),
        "Referenced member is not in its subset (Reviews.doneTask): Reviews#1: Tasks#2"
    );

    fault(
        store.flow(2, 0, |flow| {
            assert!(state.tx(flow)?.tasks().remove(child));
            Ok(())
        }),
        FaultKind::Promise(Promise::SetMember),
        "Done Tasks.notes",
    );

    store
        .flow(3, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert_eq!(tx.featured_task().get(), Some(child));
            assert!(tx.reviews().remove(review));
            tx.done_task_notes(root).remove(0);
            assert_eq!(tx.tasks().by_done_notes(child).next(), None);
            assert!(tx.tasks().remove(child));
            assert_eq!(tx.featured_task().get(), None);
            Ok::<_, Fault>(())
        })
        .unwrap();

    fault(
        store.flow(4, 0, |flow| {
            assert!(state.tx(flow)?.tasks().remove(root));
            Ok(())
        }),
        FaultKind::Promise(Promise::Required),
        "Root Task",
    );
}

#[test]
fn pair_keys_are_scoped_to_the_owner_and_plain_subset_keys_track_base_fields() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let (one, two, bolts, wire) = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let one = tx.tasks().append(task(1, None));
            let two = tx.tasks().append(task(2, None));
            tx.root_task().set(one);
            let bolts = tx.parts().add(Part {
                code: Code(11),
                readiness: PartReadiness::Ready,
            });
            let wire = tx.parts().add(Part {
                code: Code(12),
                readiness: PartReadiness::Waiting,
            });
            assert!(tx.task_parts(one).set(bolts, TaskPart { step: Step(1) }));
            assert!(tx.task_parts(two).set(wire, TaskPart { step: Step(1) }));
            tx.flagged_tasks().add(one);
            tx.flagged_tasks().add(two);
            Ok::<_, Fault>((one, two, bolts, wire))
        })
        .unwrap();

    fault(
        store.flow(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.task_parts(one).set(wire, TaskPart { step: Step(1) }));
            Ok(())
        }),
        FaultKind::Promise(Promise::Unique),
        "Tasks.parts: unique step",
    );

    fault(
        store.flow(2, 0, |flow| {
            let mut tx = state.tx(flow)?;
            tx.tasks().set_priority(two, Code(1));
            Ok(())
        }),
        FaultKind::Promise(Promise::Unique),
        "Flagged Tasks: unique priority",
    );

    store
        .flow(3, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert_eq!(tx.task_parts(one).find_by_step(&Step(1)), Some(bolts));
            assert_eq!(tx.task_parts(two).find_by_step(&Step(1)), Some(wire));
            assert!(tx.task_parts(one).get(wire).is_none());
            assert_eq!(tx.flagged_tasks().find_by_priority(&Code(2)), Some(two));
            assert!(tx.tasks().remove(two));
            assert!(!tx.flagged_tasks().contains(two));
            assert!(tx.parts().remove(wire));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn nested_pair_keys_are_scoped_to_each_parent_pair() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().append(task(1, None));
            tx.root_task().set(root);
            for (code, step) in [(Code(1), Step(10)), (Code(2), Step(20))] {
                assert!(tx.defaults_codes().set(
                    code.clone(),
                    DefaultsCode {
                        steps: engine::Pairs::new(),
                    },
                ));
                assert!(
                    tx.defaults_code_steps(code)
                        .set(step, DefaultsCodeStep { owner: Code(3) })
                );
            }
            Ok::<_, Fault>(())
        })
        .unwrap();
    fault(
        store.flow(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(
                tx.defaults_code_steps(Code(1))
                    .set(Step(11), DefaultsCodeStep { owner: Code(3) })
            );
            Ok(())
        }),
        FaultKind::Promise(Promise::Unique),
        "Defaults.codes.steps: unique owner",
    );
    store
        .flow(2, 0, |flow| {
            let read = state.read_tx(flow)?;
            let first = read.defaults_code_steps(Code(1));
            assert_eq!(first.find_by_owner(&Code(3)), Some(Step(10)));
            assert_eq!(first.get(Step(10)).unwrap().owner(), &Code(3));
            assert_eq!(
                read.defaults_code_steps(Code(2)).find_by_owner(&Code(3)),
                Some(Step(20))
            );

            let mut tx = state.tx(flow)?;
            assert!(tx.defaults_codes().remove(Code(1)));
            assert_eq!(
                tx.defaults_code_steps(Code(1)).find_by_owner(&Code(3)),
                None
            );
            assert_eq!(
                tx.defaults_code_steps(Code(2)).find_by_owner(&Code(3)),
                Some(Step(20))
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_flow_rolls_back_more_than_one_concept() {
    let mut store = Store::new().unwrap();
    let first = State::new(&mut store).unwrap();
    let second = State::new(&mut store).unwrap();
    let (one, two) = store
        .startup(0, 0, |flow| {
            let mut a = first.tx(flow)?;
            let one = a.tasks().append(task(1, None));
            a.root_task().set(one);
            let mut b = second.tx(flow)?;
            let two = b.tasks().append(task(2, None));
            b.root_task().set(two);
            Ok::<_, Fault>((one, two))
        })
        .unwrap();
    fault(
        store.flow(1, 0, |flow| {
            first.tx(flow)?.tasks().set_priority(one, Code(3));
            // Membership is per instance even when identity types match.
            second.tx(flow)?.tasks().set_next(two, Some(one));
            Ok(())
        }),
        FaultKind::Promise(Promise::SetMember),
        "Tasks.next",
    );
    store
        .flow(2, 0, |flow| {
            assert_eq!(
                first.tx(flow)?.tasks().get(one).unwrap().priority(),
                &Code(1)
            );
            assert_eq!(second.tx(flow)?.tasks().get(two).unwrap().next(), &None);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_collection_write_outside_its_stage_faults() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let (root, child) = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().append(task(1, None));
            let child = tx.tasks().append(task(2, None));
            tx.root_task().set(root);
            Ok::<_, Fault>((root, child))
        })
        .unwrap();

    for remove in [false, true] {
        let problem = fault(
            store.flow(0, 0, |flow| {
                let mut tx = state.tx(flow)?;
                if remove {
                    assert!(tx.tasks().remove(child));
                } else {
                    tx.tasks().set_status(child, TaskStatus::Todo);
                }
                tx.done_task_notes(child).append(root);
                Ok(())
            }),
            FaultKind::MissingMember,
            "Tasks",
        );
        assert_eq!(
            problem.to_string(),
            "No such member to change (Tasks): Tasks#2"
        );
    }
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(tx.tasks().done().any(|id| id == child));
            assert_eq!(tx.done_task_notes(child).iter().count(), 0);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_field_seq_uses_pre_move_indices_and_rolls_back_a_refused_move() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let (one, two, three) = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let one = tx.tasks().append(task(1, None));
            let two = tx.tasks().append(task(2, None));
            let three = tx.tasks().append(task(3, None));
            tx.root_task().set(one);
            let mut trail = tx.task_trail(one);
            for id in [one, two, three, two] {
                trail.append(id);
            }
            assert!(trail.move_before(0, 3));
            assert_eq!(
                trail.iter().copied().collect::<Vec<_>>(),
                [two, three, one, two]
            );
            assert!(trail.move_before(2, 0));
            assert!(trail.move_before(1, 1));
            assert!(!trail.move_before(0, 4));
            assert_eq!(
                trail.iter().copied().collect::<Vec<_>>(),
                [one, two, three, two]
            );
            let tasks = tx.tasks();
            for id in [one, two, three] {
                assert_eq!(tasks.by_trail(id).collect::<Vec<_>>(), [one]);
            }
            Ok::<_, Fault>((one, two, three))
        })
        .unwrap();

    assert_eq!(
        store.flow(0, 0, |flow| {
            let mut tx = state.tx(flow).unwrap();
            assert!(tx.task_trail(one).move_before(3, 0));
            Err::<(), _>("refused")
        }),
        Err(Failure::Refused("refused"))
    );
    store
        .flow(0, 0, |flow| {
            assert_eq!(
                state
                    .tx(flow)?
                    .task_trail(one)
                    .iter()
                    .copied()
                    .collect::<Vec<_>>(),
                [one, two, three, two]
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_panicking_action_rolls_back_and_leaves_the_store_usable() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn action(tx: &mut Tx<'_>, id: TaskId) {
        tx.tasks().set_priority(id, Code(99));
        tx.task_trail(id).append(id);
        panic!("action panic");
    }

    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let id = store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let id = tx.tasks().append(task(1, None));
            tx.root_task().set(id);
            tx.flagged_tasks().add(id);
            Ok::<_, Fault>(id)
        })
        .unwrap();

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        store.flow(0, 0, |flow| {
            action(&mut state.tx(flow)?, id);
            Ok::<_, Fault>(())
        })
    }));
    assert!(panicked.is_err());
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert_eq!(tx.tasks().get(id).unwrap().priority(), &Code(1));
            assert_eq!(tx.task_trail(id).iter().count(), 0);
            assert_eq!(tx.flagged_tasks().find_by_priority(&Code(99)), None);
            assert_eq!(tx.flagged_tasks().find_by_priority(&Code(1)), Some(id));
            tx.tasks().set_priority(id, Code(2));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn read_flows_supply_time_without_checking_or_consuming_startup_promises() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    assert_eq!(
        store.read(19, |flow| {
            assert!(!state.read_tx(flow)?.root_task().is_set());
            Ok::<_, Fault>(flow.now())
        }),
        Ok(engine::Time(19))
    );
    fault(
        store.startup(20, 0, |_| Ok(())),
        FaultKind::Promise(Promise::Required),
        "Root Task",
    );
}
