use engine::{
    Fault, FaultKind, Promise, Store,
    persistence::{Alias, Journal, LoadError, MemoryJournal, SchemaDescription},
    wire::WireCx,
};

mod values {
    pub type Text = String;
}

#[allow(dead_code, reason = "the test uses part of the generated concept API")]
mod old {
    use super::values;
    include!(concat!(env!("OUT_DIR"), "/persistence/old/review.rs"));
}

#[allow(dead_code, reason = "the test uses part of the generated concept API")]
mod new {
    use super::values;
    include!(concat!(env!("OUT_DIR"), "/persistence/new/review.rs"));
}

#[allow(dead_code, reason = "the test uses part of the generated concept API")]
mod audit {
    include!(concat!(env!("OUT_DIR"), "/persistence/new/audit.rs"));
}

const ALIASES: &[Alias<'_>] = &[
    Alias {
        original: "Review.Items",
        current: "Review.Entries",
    },
    Alias {
        original: "Review.Items.title",
        current: "Review.Entries.label",
    },
];

fn write_old_build(labels: &[&str]) -> MemoryJournal {
    let journal = MemoryJournal::default();
    let mut store = Store::new().unwrap();
    let state = old::State::new(&mut store).unwrap();
    state.persist(&mut store, "Review");
    let mut wire = WireCx::default();
    for (name, origin) in state.wire_origins() {
        wire.register_origin(&format!("Review.{name}"), origin)
            .unwrap();
    }
    wire.set_named_kind::<old::ItemId>(&["Review.Items"])
        .unwrap();
    wire.set_named_kind::<old::TagId>(&["Review.Tags"]).unwrap();
    let mut schema = SchemaDescription::default();
    old::State::describe(&mut schema, "Review");
    let mut store = store
        .open_journal(Box::new(journal.clone()), &wire, schema, &[])
        .unwrap();
    store
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let tag = tx.tags().add();
            for label in labels {
                let mut tags = engine::Set::new();
                tags.insert(tag);
                tx.items().add(old::Item {
                    title: (*label).into(),
                    status: old::ItemStatus::Closed,
                    tags,
                });
            }
            tx.flag().set();
            Ok::<_, Fault>(())
        })
        .unwrap();
    journal
}

fn open_new_build(journal: MemoryJournal) -> Result<(Store, new::State, WireCx), LoadError> {
    open_new_build_with_aliases(journal, ALIASES)
}

fn open_new_build_with_aliases(
    journal: MemoryJournal,
    aliases: &[Alias<'_>],
) -> Result<(Store, new::State, WireCx), LoadError> {
    let mut store = Store::new().unwrap();
    let state = new::State::new(&mut store).unwrap();
    let audit = audit::State::new(&mut store).unwrap();
    state.persist(&mut store, "Review");
    audit.persist(&mut store, "Audit");
    let mut wire = WireCx::default();
    for (instance, sets) in [
        ("Review", state.wire_origins().collect::<Vec<_>>()),
        ("Audit", audit.wire_origins().collect()),
    ] {
        for (name, origin) in sets {
            engine::application::register_origin(
                &mut wire,
                &format!("{instance}.{name}"),
                origin,
                &engine::application::Aliases {
                    origins: &[],
                    stored: aliases,
                },
            )
            .unwrap();
        }
    }
    wire.set_named_kind::<new::EntryId>(&["Review.Entries"])
        .unwrap();
    wire.set_named_kind::<new::TagId>(&["Review.Tags"]).unwrap();
    let mut schema = SchemaDescription::default();
    new::State::describe(&mut schema, "Review");
    audit::State::describe(&mut schema, "Audit");
    let store = store.open_journal(Box::new(journal), &wire, schema, aliases)?;
    Ok((store, state, wire))
}

#[test]
fn a_new_generated_build_opens_and_checkpoints_additive_changes_and_aliases() {
    let mut journal = write_old_build(&["One"]);
    let (mut store, state, wire) = open_new_build(journal.clone()).unwrap();
    store
        .startup(2, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let id = tx.entries().find_by_label(&"One".into()).unwrap();
            let entries = tx.entries();
            let row = entries.get(id).unwrap();
            assert_eq!(row.label(), "One");
            assert_eq!(row.note(), &None);
            assert!(matches!(
                row.status(),
                new::EntryStatus::Closed { reason: None }
            ));
            assert_eq!(row.tags().iter().count(), 1);
            assert_eq!(row.tags().iter().next().unwrap().1.weight, None);
            assert_eq!(tx.flag().get().unwrap().note(), &None);
            assert_eq!(tx.marker().get(), None);
            assert_eq!(tx.extras().iter().count(), 0);
            assert_eq!(tx.featured_entries().iter().count(), 0);
            tx.extras().add();
            tx.marker().set();
            tx.featured_entries().add(id);
            tx.entries().set_status(
                id,
                new::EntryStatus::Archived {
                    archive_note: "Filed".into(),
                },
            );
            Ok::<_, Fault>(())
        })
        .unwrap();

    let expected = store.snapshot(&wire).unwrap();
    let replay = journal.load().unwrap().unwrap();
    assert_eq!(replay.snapshot.as_ref(), Some(&expected));
    assert!(replay.changes.is_empty());
    assert!(
        replay
            .schema
            .concepts
            .iter()
            .any(|(instance, _)| instance == "Audit")
    );
    let (reopened, _, wire) = open_new_build(journal).unwrap();
    assert_eq!(reopened.snapshot(&wire).unwrap(), expected);
}

#[test]
fn the_new_generated_unique_key_checks_rows_written_by_the_old_build() {
    let result = open_new_build(write_old_build(&["Same", "Same"]));
    let Err(LoadError::Promises(faults)) = result else {
        panic!("expected a unique key violation");
    };
    assert!(
        faults
            .iter()
            .any(|fault| fault.kind == FaultKind::Promise(Promise::Unique))
    );
}

#[test]
fn reopening_an_unchanged_schema_uses_its_current_names() {
    let journal = MemoryJournal::default();
    let (mut store, state, _) = open_new_build(journal.clone()).unwrap();
    store
        .startup(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            tx.entries().add(new::Entry {
                label: "First".into(),
                note: None,
                status: new::EntryStatus::Open,
                tags: Default::default(),
            });
            Ok::<_, Fault>(())
        })
        .unwrap();
    drop(store);
    let use_only_for_a_rename = engine::persistence::Alias {
        original: "Review.Entries.label",
        current: "Review.Entries.note",
    };
    let (mut store, state, _) =
        open_new_build_with_aliases(journal, &[use_only_for_a_rename]).unwrap();
    store
        .flow(1, 0, |flow| {
            assert!(
                state
                    .tx(flow)?
                    .entries()
                    .find_by_label(&"First".into())
                    .is_some()
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}
