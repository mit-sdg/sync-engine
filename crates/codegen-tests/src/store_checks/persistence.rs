use engine::{
    Failure, Fault, FaultKind, Promise, Store,
    persistence::{
        Alias, Change, Journal, LoadError, MemoryJournal, OrderEdit, Replay, SchemaDescription,
    },
    wire::{Value, Wire, WireCx},
};

use super::{State, TaskId, TaskStatus, tests::task, values};

fn installed() -> (Store, State, WireCx, SchemaDescription) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let mut wire = WireCx::default();
    for (name, origin) in state.wire_origins() {
        wire.register_origin(&format!("Work.{name}"), origin)
            .unwrap();
    }
    wire.set_named_kind::<super::TaskId>(&["Work.Tasks"])
        .unwrap();
    wire.set_named_kind::<super::PartId>(&["Work.Parts"])
        .unwrap();
    state.persist(&mut store, "Work");
    let mut schema = SchemaDescription::default();
    State::describe(&mut schema, "Work");
    (store, state, wire, schema)
}

#[test]
fn surviving_rows_subsets_singletons_order_and_counters_replay() {
    let (store, state, wire, schema) = installed();
    let journal = MemoryJournal::new().unwrap();
    let mut store = store
        .open_journal(Box::new(journal.clone()), &wire, schema, &[])
        .unwrap();
    let (one, two) = store
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let one = tx.tasks().append(task(1, None));
            let two = tx.tasks().append(task(2, Some(one)));
            tx.root_task().set(one);
            tx.featured_task().set(two);
            tx.flagged_tasks().add(two);
            Ok::<_, Fault>((one, two))
        })
        .unwrap();
    let creation = journal.replay().unwrap();
    let (fresh, _, fresh_wire, schema) = installed();
    let restored = fresh
        .restore(&fresh_wire, &schema, creation.clone(), &[])
        .unwrap();
    assert_eq!(
        restored.snapshot(&fresh_wire).unwrap(),
        store.snapshot(&wire).unwrap()
    );

    let refused = store.flow(2, 0, |flow| {
        state.tx(flow).unwrap().tasks().append(task(99, None));
        Err::<(), _>("refused")
    });
    assert_eq!(refused, Err(Failure::Refused("refused")));
    assert_eq!(journal.replay(), Some(creation.clone()));
    let (fresh, _, fresh_wire, schema) = installed();
    let before_commit = fresh
        .restore(&fresh_wire, &schema, creation.clone(), &[])
        .unwrap()
        .snapshot(&fresh_wire)
        .unwrap();
    let live = store.snapshot(&wire).unwrap();
    assert_ne!(before_commit, live);
    assert_eq!(
        live.state[0],
        Change::Counter {
            block: "Work.Tasks".into(),
            last: 3
        }
    );

    store.flow(2, 0, |_| Ok::<_, Fault>(())).unwrap();
    let counter_commit = journal.replay().unwrap();
    assert_eq!(counter_commit.changes[1].changes, [live.state[0].clone()]);
    let (fresh, _, fresh_wire, schema) = installed();
    let rebuilt = fresh
        .restore(&fresh_wire, &schema, counter_commit.clone(), &[])
        .unwrap();
    assert_eq!(rebuilt.snapshot(&fresh_wire).unwrap(), live);

    let broken = store.flow(2, 0, |flow| {
        state.tx(flow)?.tasks().reserve();
        Ok::<_, Fault>(())
    });
    assert!(
        matches!(broken, Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::Required))
    );
    assert_eq!(journal.replay(), Some(counter_commit));

    let four = store
        .named_flow("Move tasks", 3, 0, |flow| {
            let mark = flow.savepoint();
            state.tx(flow)?.tasks().set_priority(one, values::Code(999));
            flow.undo_to(mark);

            let mut tx = state.tx(flow)?;
            let four = tx.tasks().append(task(4, None));
            let six = tx.tasks().append(task(5, None));
            assert!(tx.tasks().remove(six));
            assert!(tx.tasks().move_before(four, one));
            tx.tasks().set_status(two, TaskStatus::Todo);
            assert!(tx.flagged_tasks().remove(two));
            tx.featured_task().set(four);
            let part = tx.parts().add(super::Part {
                code: values::Code(1),
                readiness: super::PartReadiness::Ready,
            });
            assert!(tx.defaults_parts().add(part));
            Ok::<_, Fault>(four)
        })
        .unwrap();

    let replay = journal.replay().unwrap();
    let update = &replay.changes[2];
    assert_eq!(
        (&*update.request, update.now, update.trace.0),
        ("Move tasks", 3, 2)
    );
    assert!(update.changes.contains(&Change::Counter {
        block: "Work.Tasks".into(),
        last: 6
    }));
    assert!(update.changes.contains(&Change::Row {
        block: "Work.Tasks".into(),
        id: "Work.Tasks~6".into(),
        value: None
    }));
    assert!(update.changes.contains(&Change::Row {
        block: "Work.Tasks.Flagged".into(),
        id: "Work.Tasks~2".into(),
        value: None
    }));
    assert!(update.changes.contains(&Change::OrderEdits {
        block: "Work.Tasks".into(),
        edits: vec![
            OrderEdit::Append {
                id: "Work.Tasks~5".into()
            },
            OrderEdit::Append {
                id: "Work.Tasks~6".into()
            },
            OrderEdit::Remove {
                id: "Work.Tasks~6".into()
            },
            OrderEdit::Move {
                id: "Work.Tasks~5".into(),
                before: Some("Work.Tasks~1".into()),
            },
        ],
    }));
    let updated = update
        .changes
        .iter()
        .find_map(|change| match change {
            Change::Row { block, id, value } if block == "Work.Tasks" && id == "Work.Tasks~2" => {
                value.as_ref()
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        updated
            .required_field("status")
            .unwrap()
            .required_field("kind")
            .unwrap(),
        &Value::String("Todo".into())
    );
    assert!(!update.changes.iter().any(|change| matches!(change,
        Change::Row { block, id, .. } if block == "Work.Tasks" && id == "Work.Tasks~1"
    )));
    assert!(update.changes.iter().any(|change| matches!(change,
        Change::Singleton { block, value: Some(Value::List(fields)) }
          if block == "Work.Tasks.Featured" && fields.first() == Some(&four.encode(&wire))
    )));

    assert!(update.changes.iter().any(|change| matches!(change,
        Change::Singleton { block, value: Some(row) }
          if block == "Work.Defaults" && row.field("parts").unwrap() == Some(&Value::List(vec![Value::String("Work.Parts~1".into())]))
    )));

    let (fresh, restored, fresh_wire, schema) = installed();
    let mut fresh = fresh.restore(&fresh_wire, &schema, replay, &[]).unwrap();
    assert_eq!(
        fresh.snapshot(&fresh_wire).unwrap(),
        store.snapshot(&wire).unwrap()
    );
    fresh
        .flow(4, 0, |flow| {
            let mut tx = restored.tx(flow)?;
            let next = tx.tasks().append(task(6, None));
            assert_eq!(
                next.encode(&fresh_wire),
                Value::String("Work.Tasks~7".into())
            );
            let one =
                super::TaskId::decode(&Value::String("Work.Tasks~1".into()), &fresh_wire).unwrap();
            assert_eq!(*tx.tasks().get(one).unwrap().priority(), values::Code(1));
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn sequence_lookups_keep_their_order_through_retagging_rollback_and_recovery() {
    let (store, state, wire, schema) = installed();
    let journal = MemoryJournal::new().unwrap();
    let mut store = store
        .open_journal(Box::new(journal.clone()), &wire, schema, &[])
        .unwrap();
    let (first, last) = store
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let first = tx.tasks().append(task(1, None));
            let last = tx.tasks().append(task(2, Some(first)));
            tx.tasks().set_status(last, TaskStatus::Todo);
            tx.root_task().set(first);
            Ok::<_, Fault>((first, last))
        })
        .unwrap();

    let moved = store
        .flow(2, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let mut tasks = tx.tasks();
            let moved: Vec<_> = (3..=34)
                .map(|priority| {
                    let id = tasks.append(task(priority, Some(first)));
                    assert!(tasks.move_before(id, last));
                    id
                })
                .collect();
            assert!(tasks.move_before(first, last));
            assert!(tasks.by_next(first).eq(moved.iter().copied().chain([last])));
            assert!(tasks.done().eq(moved.iter().copied().chain([first])));
            Ok::<_, Fault>(moved)
        })
        .unwrap();
    let log = journal.replay().unwrap();
    assert!(log.snapshot.is_none());
    assert!(
        log.changes[1].changes.contains(&Change::OrderEdits {
            block: "Work.Tasks".into(),
            edits: (3..=34)
                .flat_map(|number| {
                    let id = format!("Work.Tasks~{number}");
                    [
                        OrderEdit::Append { id: id.clone() },
                        OrderEdit::Move {
                            id,
                            before: Some("Work.Tasks~2".into()),
                        },
                    ]
                })
                .chain([OrderEdit::Move {
                    id: "Work.Tasks~1".into(),
                    before: Some("Work.Tasks~2".into())
                }])
                .collect(),
        })
    );

    assert_eq!(
        store.flow(3, 0, |flow| {
            let mut tx = state.tx(flow).unwrap();
            let mut tasks = tx.tasks();
            let earliest = moved[0];
            assert!(tasks.move_before(last, earliest));
            let added = tasks.append(task(35, Some(first)));
            assert!(tasks.remove(earliest));
            assert_eq!(tasks.by_next(first).next(), Some(last));
            assert_eq!(tasks.done().last(), Some(added));
            for member in [moved[1], moved[2]].into_iter().cycle().take(128) {
                assert!(tasks.move_before(member, first));
            }
            Err::<(), _>("refused")
        }),
        Err(Failure::Refused("refused"))
    );
    assert_eq!(journal.replay(), Some(log.clone()));

    let check_order = |store: &Store, state: State| {
        store
            .read(10, |flow| {
                let tx = state.read_tx(flow)?;
                let tasks = tx.tasks();
                let priorities = |ids: Vec<TaskId>| {
                    ids.into_iter()
                        .map(|id| tasks.get(id).unwrap().priority().0)
                };
                assert!(priorities(tasks.iter().collect()).eq((3..=34).chain([1, 2])));
                assert!(
                    priorities(tasks.by_next(tx.root_task().get()).collect())
                        .eq((3..=34).chain([2]))
                );
                assert!(priorities(tasks.done().collect()).eq((3..=34).chain([1])));
                Ok::<_, Fault>(())
            })
            .unwrap();
    };
    check_order(&store, state);
    let restore = |replay| {
        let (fresh, state, wire, schema) = installed();
        let fresh = fresh.restore(&wire, &schema, replay, &[]).unwrap();
        check_order(&fresh, state);
    };
    restore(log);
    store.checkpoint().unwrap();
    let snapshot = journal.replay().unwrap();
    assert!(snapshot.snapshot.is_some() && snapshot.changes.is_empty());
    restore(snapshot);
}

#[test]
fn loading_reports_every_broken_promise_in_declaration_order() {
    let (mut store, state, wire, schema) = installed();
    store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().append(task(1, None));
            let child = tx.tasks().append(task(2, None));
            tx.root_task().set(root);
            tx.flagged_tasks().add(root);
            tx.flagged_tasks().add(child);
            tx.reviews().add(super::Review { done_task: child });
            Ok::<_, Fault>(())
        })
        .unwrap();
    let mut snapshot = store.snapshot(&wire).unwrap();
    for change in &mut snapshot.state {
        match change {
            Change::Row {
                block,
                id,
                value: Some(Value::Object(fields)),
            } if block == "Work.Tasks" && id == "Work.Tasks~2" => {
                for (key, value) in fields {
                    match key.as_str() {
                        "priority" => *value = Value::Integer(1),
                        "next" => *value = Value::String("Work.Tasks~9".into()),
                        "status" => {
                            *value = engine::wire::object(vec![
                                ("kind", Value::String("Todo".into())),
                                ("fields", Value::Object(vec![])),
                            ])
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let mut stored_schema = schema.clone();
    stored_schema
        .blocks
        .iter_mut()
        .find(|block| block.name == "Work.Tasks.Flagged")
        .unwrap()
        .row
        .unique
        .clear();
    let (fresh, _, wire, _) = installed();
    let Err(LoadError::Promises(faults)) = fresh.restore(
        &wire,
        &schema,
        Replay {
            schema: stored_schema,
            snapshot: Some(snapshot),
            changes: vec![],
            last_sequence: 1,
            committed_now: 0,
            last_trace: engine::TraceId(0),
            source: None,
        },
        &[],
    ) else {
        panic!("expected broken promises")
    };
    assert_eq!(
        faults.iter().map(|fault| fault.kind).collect::<Vec<_>>(),
        [
            FaultKind::Promise(Promise::Unique),
            FaultKind::Promise(Promise::SetMember),
            FaultKind::Promise(Promise::SubsetMember),
        ]
    );
}

#[test]
fn renamed_rows_and_nested_fields_load_and_checkpoint() {
    let (mut store, state, wire, schema) = installed();
    store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let one = tx.tasks().append(task(1, None));
            tx.root_task().set(one);
            tx.done_task_notes(one).append(one);
            Ok::<_, Fault>(())
        })
        .unwrap();

    let mut snapshot = store.snapshot(&wire).unwrap();
    let mut old_schema = schema.clone();
    for block in &mut old_schema.blocks {
        if block.name == "Work.Tasks" {
            block.name = "Work.Jobs".into();
            block.row.fields.retain(|field| field.name != "alias");
            let status = block
                .row
                .fields
                .iter_mut()
                .find(|field| field.name == "status")
                .unwrap();
            status
                .stages
                .iter_mut()
                .find(|stage| stage.name == "Done")
                .unwrap()
                .row
                .fields[0]
                .name = "remarks".into();
        } else if let Some(suffix) = block.name.strip_prefix("Work.Tasks.") {
            block.name = format!("Work.Jobs.{suffix}");
        }
    }
    // The former name also appeared in identity field declarations.
    fn old_references(row: &mut engine::persistence::Row) {
        for field in &mut row.fields {
            if let engine::persistence::Atom::Identity(name) = &mut field.atom
                && let Some(suffix) = name.strip_prefix("Work.Tasks")
            {
                *name = format!("Work.Jobs{suffix}");
            }
            for stage in &mut field.stages {
                old_references(&mut stage.row);
            }
            if let Some(pair) = &mut field.pair {
                old_references(pair);
            }
        }
    }
    for block in &mut old_schema.blocks {
        old_references(&mut block.row);
    }
    fn old_identity(id: &mut String) {
        if let Some(number) = id.strip_prefix("Work.Tasks~") {
            *id = format!("Work.Jobs~{number}");
        }
    }
    fn old_identities(value: &mut Value) {
        match value {
            Value::String(id) => old_identity(id),
            Value::List(items) => items.iter_mut().for_each(old_identities),
            Value::Object(fields) => fields
                .iter_mut()
                .for_each(|(_, value)| old_identities(value)),
            _ => {}
        }
    }
    for change in &mut snapshot.state {
        let block = match change {
            Change::Counter { block, .. }
            | Change::Row { block, .. }
            | Change::Singleton { block, .. }
            | Change::Order { block, .. } => block,
            Change::OrderEdits { .. } => panic!("snapshot contains order edits"),
        };
        if let Some(suffix) = block.strip_prefix("Work.Tasks") {
            *block = format!("Work.Jobs{suffix}");
        }
        match change {
            Change::Row { id, value, .. } => {
                old_identity(id);
                value.iter_mut().for_each(old_identities);
            }
            Change::Singleton { value, .. } => value.iter_mut().for_each(old_identities),
            Change::Order { members, .. } => members.iter_mut().for_each(old_identity),
            Change::Counter { .. } => {}
            Change::OrderEdits { .. } => panic!("snapshot contains order edits"),
        }
        if let Change::Row {
            block,
            value: Some(Value::Object(fields)),
            ..
        } = change
            && block == "Work.Jobs"
        {
            fields.retain(|(key, _)| key != "alias");
            let (_, Value::Object(stage)) =
                fields.iter_mut().find(|(key, _)| key == "status").unwrap()
            else {
                panic!("expected stage");
            };
            let (_, Value::Object(notes)) =
                stage.iter_mut().find(|(key, _)| key == "fields").unwrap()
            else {
                panic!("expected stage fields");
            };
            notes[0].0 = "remarks".into();
        }
    }
    let mut journal = MemoryJournal::new().unwrap();
    journal
        .append(
            1,
            &old_schema,
            &engine::persistence::ChangeSet {
                request: "startup".into(),
                now: 0,
                trace: engine::TraceId(0),
                changes: Vec::new(),
            },
            Some(&snapshot),
        )
        .unwrap();
    journal.sync().unwrap();
    let aliases = [
        Alias {
            original: "Work.Jobs",
            current: "Work.Tasks",
        },
        Alias {
            original: "Work.Jobs.status.Done.remarks",
            current: "Work.Tasks.status.Done.notes",
        },
    ];
    let (fresh, state, mut fresh_wire, _) = installed();
    let (_, origin) = state
        .wire_origins()
        .into_iter()
        .find(|(name, _)| *name == "Tasks")
        .unwrap();
    fresh_wire.register_origin("Work.Jobs", origin).unwrap();
    let mut fresh = fresh
        .open_journal(
            Box::new(journal.clone()),
            &fresh_wire,
            schema.clone(),
            &aliases,
        )
        .unwrap();
    fresh.startup(1, 0, |_| Ok::<_, Fault>(())).unwrap();
    let checkpoint = journal.replay().unwrap();
    assert_eq!(checkpoint.schema, schema);
    assert!(checkpoint.changes.is_empty());
    assert_eq!(checkpoint.snapshot, Some(store.snapshot(&wire).unwrap()));
}

#[test]
fn a_new_required_singleton_subset_must_be_set_by_startup() {
    let (mut store, state, wire, current) = installed();
    store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().append(task(1, None));
            tx.root_task().set(root);
            Ok::<_, Fault>(())
        })
        .unwrap();
    let mut former = current.clone();
    former
        .blocks
        .retain(|block| block.name != "Work.Tasks.Root");
    let mut snapshot = store.snapshot(&wire).unwrap();
    snapshot.state.retain(|change| {
        !matches!(change,
            Change::Singleton { block, .. } if block == "Work.Tasks.Root"
        )
    });
    let mut journal = MemoryJournal::new().unwrap();
    journal
        .append(
            1,
            &former,
            &engine::persistence::ChangeSet {
                request: "startup".into(),
                now: 0,
                trace: engine::TraceId(0),
                changes: Vec::new(),
            },
            Some(&snapshot),
        )
        .unwrap();
    journal.sync().unwrap();

    let restart = || {
        let (fresh, state, wire, _) = installed();
        let fresh = fresh
            .open_journal(Box::new(journal.clone()), &wire, current.clone(), &[])
            .unwrap();
        (fresh, state, wire)
    };
    let (mut failed, _, _) = restart();
    assert!(matches!(failed.startup(1, 0, |_| Ok::<_, Fault>(())),
        Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::Required)));
    assert_eq!(journal.replay().unwrap().schema, former);

    let (mut fresh, state, fresh_wire) = restart();
    fresh
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let root = tx.tasks().iter().next().unwrap();
            tx.root_task().set(root);
            Ok::<_, Fault>(())
        })
        .unwrap();
    let checkpoint = journal.replay().unwrap();
    assert_eq!(checkpoint.schema, current);
    assert_eq!(
        checkpoint.snapshot,
        Some(fresh.snapshot(&fresh_wire).unwrap())
    );
}
