use std::cell::RefCell;

use crate::{
    Key, Ref, Relations, RequestEnd, Store, Table, TableOrder, TableSource,
    application::{AfterQueue, RequestKey, Requesting, Traces},
    persistence::{
        AfterPayload, Atom, Block, Field, Journal, MemoryJournal, Row, Snapshot,
        migration::{Migration, Migrations, SchemaVersion, Step},
        oracle::{Boundary, assert_matches, difference, stored_snapshot},
    },
    wire::{Value, WireCx, after_envelope},
};

use super::*;

type Edit = Box<dyn FnOnce(&mut StateBuilder)>;

thread_local! {
    static EDIT: RefCell<Option<(Record, Edit)>> = const { RefCell::new(None) };
}

pub(super) fn inject(state: &mut StateBuilder, record: Record) {
    let edit = EDIT.with_borrow_mut(|pending| pending.take_if(|(at, _)| *at == record));
    if let Some((_, edit)) = edit {
        edit(state);
    }
}

const ITEMS: &str = "Example.Items";
const SELECTED: &str = "Example.Items.Selected";
const FINISH: &str = "finish";

crate::wire_fields! {
    #[derive(Clone, Debug, PartialEq)]
    struct Item {
        note: Option<String> => optional("note"),
    }
}

struct Fixture {
    store: Store,
    items: Table<Item>,
    selected: Table<()>,
    after: AfterQueue<Value>,
    requesting: Requesting,
    wire: WireCx,
    schema: SchemaDescription,
    journal: MemoryJournal,
}

impl Fixture {
    fn install() -> Self {
        let mut store = Store::new().unwrap();
        let mut wire = WireCx::default();
        const ITEMS_KEY: Key = Key::new(ITEMS);
        const SELECTED_KEY: Key = Key::new(SELECTED);
        let relations = Relations::new(&mut store, &[ITEMS_KEY, SELECTED_KEY]);
        let items = Table::new(
            &mut store,
            relations,
            ITEMS_KEY,
            TableOrder::Seq,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let selected = Table::subset(
            &mut store,
            items.members(),
            SELECTED_KEY,
            TableOrder::Set,
            |_, _, _, _| {},
        );
        items.persist(&mut store, ITEMS);
        selected.persist(&mut store, SELECTED);
        wire.register_origin(ITEMS, items.origin().unwrap())
            .unwrap();
        let after = AfterQueue::new(&mut store).unwrap();
        after.persist(&mut store, &mut wire).unwrap();
        let requesting = Requesting::new(&mut store, &mut wire).unwrap();
        let mut schema = SchemaDescription {
            blocks: vec![
                Block {
                    name: ITEMS.into(),
                    kind: BlockKind::Owned(Collection::Seq),
                    row: Row {
                        fields: vec![Field {
                            name: "note".into(),
                            atom: Atom::Value("Example.Text".into()),
                            optional: true,
                            collection: None,
                            pair: None,
                            stages: vec![],
                        }],
                        unique: vec![],
                    },
                },
                Block {
                    name: SELECTED.into(),
                    kind: BlockKind::Subset(Collection::Set),
                    row: Row::default(),
                },
            ],
            ..SchemaDescription::default()
        };
        AfterQueue::<Value>::describe(
            &mut schema,
            vec![AfterPayload {
                reaction: FINISH.into(),
                version: 1,
                fields: vec![],
            }],
        );
        Requesting::describe(&mut schema);
        Self {
            store,
            items,
            selected,
            after,
            requesting,
            wire,
            schema,
            journal: MemoryJournal::new().unwrap(),
        }
    }

    fn start() -> Self {
        let mut fixture = Self::install();
        fixture.store = fixture
            .store
            .open_journal(
                Box::new(fixture.journal.clone()),
                &fixture.wire,
                fixture.schema.clone(),
                &[],
            )
            .unwrap();
        fixture
    }

    fn capture(&self) -> (Boundary, Snapshot) {
        let loaded = self.journal.clone().load_state().unwrap().unwrap();
        let boundary = Boundary {
            store: self.store.store_id().unwrap(),
            sequence: self.store.sequences().durable,
            trace: crate::TraceId(self.store.sequences().durable - 1),
            now: self.store.committed_now(),
            schema: self.schema.clone(),
        };
        assert_eq!(
            boundary,
            Boundary::loaded(self.journal.store_id().unwrap(), &loaded)
        );
        (boundary, self.store.snapshot(&self.wire).unwrap())
    }

    fn check(&self) -> (Boundary, Snapshot) {
        let (boundary, live) = self.capture();
        let (loaded, restored) = self.restore();
        assert_matches(&boundary, &live, &loaded, "journal");
        assert_matches(&boundary, &live, &restored, "restored store");
        (boundary, live)
    }

    fn restore(&self) -> (Snapshot, Snapshot) {
        let fresh = Self::install();
        let loaded = self.journal.clone().load_state().unwrap().unwrap();
        let restored = fresh
            .store
            .snapshot_from_loaded(&fresh.wire, &self.schema, loaded)
            .unwrap();
        let loaded = self.journal.clone().load_state().unwrap().unwrap();
        (stored_snapshot(&loaded), restored)
    }

    fn checkpoint(&self) {
        let (_, live) = self.check();
        self.journal.clone().checkpoint(&live).unwrap();
    }

    fn catches(
        &self,
        record: Record,
        edit: impl FnOnce(&mut StateBuilder) + 'static,
        expected: &str,
    ) {
        let (_, live) = self.check();
        let fresh = Self::install();
        EDIT.with_borrow_mut(|pending| *pending = Some((record, Box::new(edit))));
        let loaded = self.journal.clone().load_state().unwrap().unwrap();
        assert!(EDIT.with_borrow(|pending| pending.is_none()));
        let restored = fresh
            .store
            .snapshot_from_loaded(&fresh.wire, &self.schema, loaded)
            .unwrap();
        assert_eq!(
            difference(&live, &restored, &self.schema).as_deref(),
            Some(expected)
        );
    }

    fn flow<T>(&mut self, run: impl FnOnce(&mut crate::Flow<'static>) -> T) -> T {
        self.store
            .flow(10, 0, |flow| Ok::<_, ()>(run(flow)))
            .unwrap()
    }
}

fn item(note: &str) -> Item {
    Item {
        note: Some(note.into()),
    }
}

fn identity(number: u64) -> String {
    format!("{ITEMS}~{number}")
}

fn two_items(fixture: &mut Fixture) -> (Ref, Ref) {
    let items = fixture.items;
    fixture.flow(|flow| {
        let mut rows = items.tx(flow);
        (rows.add(item("first")), rows.add(item("second")))
    })
}

#[test]
fn swapped_members_after_a_sequence_edit() {
    let mut fixture = Fixture::start();
    let (a, b) = two_items(&mut fixture);
    fixture.checkpoint();
    let items = fixture.items;
    assert!(fixture.flow(|flow| items.tx(flow).move_before(b, a)));
    fixture.catches(
        Record::Commit,
        |state| {
            let order = state.blocks.get_mut(ITEMS).unwrap().order.as_mut().unwrap();
            order
                .apply(&crate::persistence::OrderEdit::Move {
                    id: identity(1),
                    before: Some(identity(2)),
                })
                .unwrap();
        },
        "Example.Items identity Example.Items~2 (sequence position 0)",
    );
}

#[test]
fn reverted_optional_field() {
    let mut fixture = Fixture::start();
    let (a, _) = two_items(&mut fixture);
    fixture.checkpoint();
    let items = fixture.items;
    fixture.flow(|flow| items.tx(flow).set(a, item("updated")));
    fixture.catches(
        Record::Commit,
        |state| set_note(state, "first"),
        "Example.Items identity Example.Items~1 (row or membership)",
    );
}

fn set_note(state: &mut StateBuilder, note: &str) {
    use crate::wire::Wire;
    state
        .blocks
        .get_mut(ITEMS)
        .unwrap()
        .rows
        .insert(identity(1), (item(note).encode(&WireCx::default()), None));
}

#[test]
fn dropped_plain_subset_membership() {
    let mut fixture = Fixture::start();
    let (a, _) = two_items(&mut fixture);
    fixture.checkpoint();
    let selected = fixture.selected;
    fixture.flow(|flow| selected.tx(flow).set(a, ()));
    fixture.catches(
        Record::Commit,
        |state| {
            assert_eq!(
                state
                    .blocks
                    .get_mut(SELECTED)
                    .unwrap()
                    .rows
                    .remove(&identity(1)),
                Some((Value::Null, None))
            );
        },
        "Example.Items.Selected identity Example.Items~1 (row or membership)",
    );
}

#[test]
fn allocator_ahead_or_behind_with_all_live_rows_in_range() {
    let mut fixture = Fixture::start();
    two_items(&mut fixture);
    fixture.checkpoint();
    let items = fixture.items;
    fixture.flow(|flow| {
        let mut rows = items.tx(flow);
        let deleted = rows.add(item("deleted"));
        assert!(rows.remove(deleted));
    });
    for counter in [2, 4] {
        fixture.catches(
            Record::Commit,
            move |state| {
                state.blocks.get_mut(ITEMS).unwrap().counter = Some(counter);
            },
            "Example.Items identity Example.Items~3 (identity counter)",
        );
    }
}

#[test]
fn finished_after_run_stays_pending() {
    use crate::application::AfterOutcome;

    let mut fixture = Fixture::start();
    let run = after_envelope(FINISH, 1, []);
    fixture
        .store
        .flow(10, 0, |flow| {
            Ok::<_, ()>(fixture.after.enqueue(flow, run.clone()))
        })
        .unwrap();
    fixture.checkpoint();
    assert!(matches!(
        fixture
            .after
            .drain(
                &mut fixture.store,
                &Traces::default(),
                (11, 0),
                &fixture.wire,
                |_| FINISH,
                |_, _| Ok(())
            )
            .as_slice(),
        [AfterOutcome::Done { .. }]
    ));
    fixture.catches(
        Record::Commit,
        move |state| {
            let pending = state.blocks.get_mut("$after.pending").unwrap();
            let id = "$after.pending~1".to_owned();
            pending.rows.insert(id.clone(), (run, None));
            pending
                .order
                .as_mut()
                .unwrap()
                .apply(&crate::persistence::OrderEdit::Append { id })
                .unwrap();
        },
        "$after.pending identity $after.pending~1 (row or membership)",
    );
}

#[test]
fn replay_applies_a_write_undone_by_a_nested_savepoint() {
    let mut fixture = Fixture::start();
    let (a, b) = two_items(&mut fixture);
    fixture.checkpoint();
    let items = fixture.items;
    fixture.flow(|flow| {
        let outer = flow.savepoint();
        items.tx(flow).set(b, item("outer"));
        let inner = flow.savepoint();
        items.tx(flow).set(a, item("undone"));
        flow.undo_to(inner);
        assert_eq!(items.get(flow, b), Some(&item("outer")));
        flow.undo_to(outer);
        items.tx(flow).set(b, item("committed"));
    });
    fixture.catches(
        Record::Commit,
        |state| set_note(state, "undone"),
        "Example.Items identity Example.Items~1 (row or membership)",
    );
}

#[test]
fn pruned_request_key_survives_replay() {
    let mut fixture = Fixture::start();
    for now in [10, 30] {
        let key = RequestKey::parse(&format!("{now}.{now:032x}"), now, 10, None, false).unwrap();
        fixture.requesting.run(
            &mut fixture.store,
            "request",
            (now, 0),
            key,
            "fingerprint".into(),
            |_| Ok(RequestEnd::Answer(Value::Null)),
        );
        if now == 10 {
            fixture.checkpoint();
        }
    }
    let saved = fixture
        .journal
        .replay()
        .unwrap()
        .snapshot
        .unwrap()
        .state
        .into_iter()
        .find_map(|change| match change {
            Change::Row {
                block,
                id,
                value: Some(value),
            } if block == "$requesting.records" => Some((id, value)),
            _ => None,
        })
        .unwrap();
    fixture.catches(
        Record::Commit,
        |state| {
            state
                .blocks
                .get_mut("$requesting.records")
                .unwrap()
                .rows
                .insert(saved.0, (saved.1, None));
        },
        "$requesting.records identity $requesting.records~1 (row or membership)",
    );
}

#[test]
fn migration_checkpoint_changes_a_valid_migrated_value() {
    fn rename(migration: &mut Migration<'_>) -> crate::persistence::migration::Result<()> {
        migration.rows(ITEMS, |old, new| {
            old.drop("previous")?;
            new.set("note", old.get("previous").unwrap())
        })
    }
    let mut source = Fixture::start();
    two_items(&mut source);
    let (_, mut old) = source.check();
    let mut old_schema = source.schema.clone();
    old_schema.blocks[0].row.fields[0].name = "previous".into();
    for change in &mut old.state {
        if let Change::Row {
            block,
            value: Some(Value::Object(fields)),
            ..
        } = change
            && block == ITEMS
        {
            fields[0].0 = "previous".into();
        }
    }
    let mut journal = source.journal.clone();
    journal
        .append(
            2,
            &old_schema,
            &crate::persistence::ChangeSet {
                request: "old release".into(),
                trace: crate::TraceId(1),
                now: 10,
                changes: vec![],
            },
            Some(&old),
        )
        .unwrap();
    journal.sync().unwrap();

    let mut target = Fixture::install();
    target.journal = journal;
    let versions = [
        old_schema.to_json().unwrap(),
        target.schema.to_json().unwrap(),
    ];
    let history = [
        SchemaVersion {
            version: "1",
            json: &versions[0],
        },
        SchemaVersion {
            version: "2",
            json: &versions[1],
        },
    ];
    let steps = [Step {
        from: "1",
        to: "2",
        run: rename,
    }];
    let migrations = Migrations::new(&history, &steps, &target.schema).unwrap();
    target.store = target
        .store
        .open_journal_with_migrations(
            Box::new(target.journal.clone()),
            &target.wire,
            target.schema.clone(),
            &[],
            Some(&migrations),
        )
        .unwrap();
    assert_eq!(target.store.sequences().durable, 3);
    target.catches(
        Record::Snapshot,
        |state| set_note(state, "wrong migration"),
        "Example.Items identity Example.Items~1 (row or membership)",
    );
}

#[test]
fn writer_changes_a_row_without_recording_it() {
    let mut fixture = Fixture::start();
    let (a, b) = two_items(&mut fixture);
    fixture.checkpoint();
    let items = fixture.items;
    fixture.flow(|flow| {
        items.replace_unrecorded(flow, a, item("unrecorded"));
        items.tx(flow).set(b, item("recorded"));
    });
    let (_, live) = fixture.capture();
    let (_, restored) = fixture.restore();
    assert_eq!(
        difference(&live, &restored, &fixture.schema).as_deref(),
        Some("Example.Items identity Example.Items~1 (row or membership)")
    );
}
