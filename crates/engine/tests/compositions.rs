use engine::{
    Call, DispatchTrace, EntropyUnavailable, Failure, Fault, FaultKind, Flow, Key, KeyPart,
    Promise, Relations, Reply, RequestEnd, Store, Table, TableOrder, TableSource, TraceId,
};

const RUNS: Key = Key::new("AfterRuns");
const PENDING: Key = Key::within("Pending AfterRuns", "AfterRuns");
const UNIQUE: Key = Key::new("AfterRuns: unique name");

fn queue(store: &mut Store) -> (Relations, Table<&'static str>, Table<()>) {
    let relations = Relations::new(store, &[RUNS, PENDING]);
    let runs = Table::new(
        store,
        relations,
        RUNS,
        TableOrder::Seq,
        TableSource::Owned,
        |name, _, _, facts| facts.unique(UNIQUE, name),
    )
    .unwrap();
    let pending = Table::new(
        store,
        relations,
        PENDING,
        TableOrder::Seq,
        TableSource::Subset(runs.members()),
        |_, _, _, _| {},
    )
    .unwrap();
    (relations, runs, pending)
}

#[test]
fn a_handled_refusal_restores_rows_indexes_memberships_and_seq_order() {
    let mut store = Store::new().unwrap();
    let (_relations, runs, pending) = queue(&mut store);
    let unrelated = Relations::new(&mut store, &[]);
    let first = store
        .flow(0, 0, |flow| {
            let first = runs.tx(flow).add("First");
            pending.tx(flow).set(first, ());
            Ok::<_, ()>(first)
        })
        .unwrap();

    store
        .flow(0, 0, |flow| {
            let before_call = flow.savepoint();
            let child = runs.tx(flow).add("Child");
            pending.tx(flow).set(child, ());
            let mark = flow.savepoint();
            let leaked = runs.tx(flow).add("RefusedChild");
            let revision = flow.savepoint();
            assert!(runs.tx(flow).move_before(leaked, first));
            assert!(runs.tx(flow).remove(first));
            assert!(!pending.read(flow).contains(first));
            let result = if flow.faulted() {
                Call::<(), _>::Faulted
            } else {
                flow.undo_to(mark);
                Call::Refused("NotReady")
            };
            assert_eq!(result, Call::Refused("NotReady"));
            let end = flow.savepoint();
            #[cfg(debug_assertions)]
            {
                assert!(_relations.wrote_between(flow, before_call, end));
                assert!(!_relations.wrote_between(flow, mark, end));
                assert!(!unrelated.wrote_between(flow, before_call, end));
            }
            let _ = (before_call, end, unrelated);
            assert_eq!(runs.read(flow).iter().collect::<Vec<_>>(), [first, child]);
            assert_eq!(
                pending.read(flow).iter().collect::<Vec<_>>(),
                [first, child]
            );
            assert_eq!(
                runs.read(flow)
                    .find_parts(UNIQUE, vec![KeyPart::new(&"First")]),
                Some(first)
            );
            assert_eq!(
                runs.read(flow)
                    .find_parts(UNIQUE, vec![KeyPart::new(&"RefusedChild")]),
                None
            );
            let next = runs.tx(flow).add("Next");
            assert_ne!(next, leaked);
            #[cfg(debug_assertions)]
            let before_move = flow.savepoint();
            assert!(runs.tx(flow).move_before(next, first));
            #[cfg(debug_assertions)]
            assert!(_relations.wrote_between(flow, before_move, flow.savepoint()));
            flow.undo_to(revision); // A mark on the discarded branch is stale.
            assert_eq!(
                runs.read(flow).iter().collect::<Vec<_>>(),
                [next, first, child]
            );
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn an_ordinary_pending_seq_commits_in_order_and_rolls_back_a_failed_drain() {
    let mut store = Store::new().unwrap();
    let (_, runs, _) = queue(&mut store);
    const FAILED: Key = Key::new("FailedRuns");
    let failed_relations = Relations::new(&mut store, &[FAILED]);
    let failures = Table::new(
        &mut store,
        failed_relations,
        FAILED,
        TableOrder::Seq,
        TableSource::Owned,
        |_, _, _, _| {},
    )
    .unwrap();
    let reply = Reply::<(), _>::from_flow(
        store.flow(0, 0, |flow| {
            Ok(RequestEnd::CommitError([
                runs.tx(flow).add("Parent"),
                runs.tx(flow).add("Child"),
            ]))
        }),
        |_| panic!("unexpected fault"),
    );
    let Reply::CommittedError([parent, child]) = reply else {
        panic!("error did not commit")
    };
    let failed = store.flow(0, 0, |flow| {
        assert_eq!(runs.read(flow).iter().collect::<Vec<_>>(), [parent, child]);
        assert!(runs.tx(flow).remove(parent));
        Err("NotReady")
    });
    assert_eq!(
        Reply::from_flow(failed, |_| panic!("unexpected fault")),
        Reply::<(), _>::Failed("NotReady")
    );
    store
        .flow(0, 0, |flow| {
            assert_eq!(runs.read(flow).iter().collect::<Vec<_>>(), [parent, child]);
            assert!(runs.tx(flow).remove(parent));
            failures.tx(flow).add(TraceId(9));
            Ok::<_, ()>(())
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            let failed = failures.read(flow);
            assert_eq!(
                failed
                    .iter()
                    .filter_map(|id| failed.get(id))
                    .collect::<Vec<_>>(),
                [&TraceId(9)]
            );
            assert_eq!(runs.read(flow).iter().collect::<Vec<_>>(), [child]);
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn a_fault_survives_undo_and_the_first_trace_wins() {
    let mut store = Store::new().unwrap();
    let (_, runs, _) = queue(&mut store);
    let trace = DispatchTrace {
        action: "Mailing.queue",
        code: "NotReady",
        reaction_path: vec!["ListingNotice", "EmailNotice"],
    };
    let fault = store
        .flow(0, 0, |flow| {
            let mark = flow.savepoint();
            assert!(!flow.faulted());
            runs.tx(flow).add("Undone");
            flow.record_dispatch_fault(trace.clone());
            flow.undo_to(mark);
            assert!(flow.faulted());
            flow.record_dispatch_fault(DispatchTrace {
                action: "Logging.warn",
                code: "Denied",
                reaction_path: vec!["Log"],
            });
            Err::<(), _>("NotReady")
        })
        .unwrap_err();
    let Failure::Fault(fault) = fault else {
        panic!("refusal hid a fault")
    };
    assert_eq!(fault.kind, FaultKind::UnhandledRefusal);
    assert_eq!(fault.dispatch, Some(trace));
    store
        .flow(0, 0, |flow| {
            assert!(!flow.faulted());
            assert_eq!(runs.read(flow).iter().count(), 0);
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn both_successful_request_exits_can_be_overridden_by_a_commit_fault() {
    let mut store = Store::new().unwrap();
    let (_, runs, _) = queue(&mut store);
    for exit in [RequestEnd::Answer(42), RequestEnd::CommitError("TooLate")] {
        let mut recorded = None;
        let reply = Reply::from_flow(
            store.flow(0, 0, |flow| {
                runs.tx(flow).reserve();
                let mark = flow.savepoint();
                runs.tx(flow).add("Undone");
                flow.undo_to(mark);
                Ok(exit)
            }),
            |fault| {
                recorded = Some(fault);
                TraceId(3)
            },
        );
        assert_eq!(reply, Reply::Faulted(TraceId(3)));
        let fault = recorded.unwrap();
        assert_eq!(fault.kind, FaultKind::Promise(Promise::Required));
        assert_eq!(fault.declaration, "AfterRuns");
    }
    store
        .flow(0, 0, |flow| {
            assert_eq!(runs.read(flow).iter().count(), 0);
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn entropy_does_not_advance_replayable_randomness_or_rewind_at_a_savepoint() {
    let mut blocks = [[29; 4], [84; 4]].into_iter();
    let mut store = Store::with_entropy(move |bytes| {
        bytes.copy_from_slice(&blocks.next().ok_or(EntropyUnavailable)?);
        Ok(())
    })
    .unwrap();
    let draw = |flow: &mut Flow<'static>| Ok::<_, Fault>(flow.random());
    let first = store.flow(0, 42, draw).unwrap();
    store
        .flow(0, 42, |flow| {
            let mark = flow.savepoint();
            assert_eq!(flow.entropy::<4>(), [29; 4]);
            flow.undo_to(mark);
            assert_eq!(flow.entropy::<4>(), [84; 4]);
            assert_eq!(flow.random(), first);
            Ok::<_, ()>(())
        })
        .unwrap();
    let result = store.flow(0, 42, |flow| Ok::<_, ()>(flow.entropy::<4>()));
    assert!(
        matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::EntropyUnavailable)
    );
}

#[test]
fn finishing_a_refusal_undoes_only_its_writes_and_preserves_a_recorded_fault() {
    use engine::application::finish_action;
    let mut store = Store::new().unwrap();
    let (_, runs, _) = queue(&mut store);
    store
        .flow(0, 0, |flow| {
            let first = runs.tx(flow).add("First");
            let mark = flow.savepoint();
            let refused = runs.tx(flow).add("Refused");
            assert_eq!(
                finish_action(flow, mark, Err::<(), _>("No"), |code| code),
                Call::Refused("No")
            );
            assert!(runs.read(flow).contains(first));
            assert!(!runs.read(flow).contains(refused));
            Ok::<_, ()>(())
        })
        .unwrap();

    let result = store.flow(0, 0, |flow| {
        let mark = flow.savepoint();
        let _ = runs.tx(flow).add("Faulted");
        flow.record_fault(Fault::execution("first fault"));
        assert_eq!(
            finish_action(flow, mark, Err::<(), _>("No"), |code| code),
            Call::Faulted
        );
        Ok::<_, ()>(())
    });
    assert!(matches!(result, Err(Failure::Fault(fault)) if fault.declaration == "first fault"));
}

#[test]
fn shared_reads_have_independent_faults_and_respect_committed_time() {
    let mut store = Store::new().unwrap();
    store.flow(70, 0, |_| Ok::<_, ()>(())).unwrap();
    assert_eq!(
        store.flow(90, 0, |_| Err::<(), _>("Refused")),
        Err(Failure::Refused("Refused"))
    );
    let overlap = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let failed = scope.spawn(|| {
            store.read(50, |flow| {
                flow.record_fault(Fault::execution("read fault"));
                overlap.wait();
                assert_eq!(flow.now().0, 70);
                Ok::<_, ()>(())
            })
        });
        let answered = scope.spawn(|| {
            store.read(80, |flow| {
                overlap.wait();
                assert!(!flow.faulted());
                Ok::<_, ()>(flow.now().0)
            })
        });
        assert!(matches!(failed.join().unwrap(), Err(Failure::Fault(_))));
        assert_eq!(answered.join().unwrap(), Ok(80));
    });
}
