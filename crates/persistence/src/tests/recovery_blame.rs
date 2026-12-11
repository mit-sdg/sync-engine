use engine::{
    FaultKind, Key, Promise, Ref, Relations, Required, Store, Table, TableOrder, TableSource,
    persistence::{Atom, Block, BlockKind, Collection, Field, JournalLocation, Row},
    wire::{BadInput, Shape, Value, Wire, WireCx, object},
};

use super::*;

const ITEMS: &str = "Example.Items";
const TARGETS: &str = "Example.Targets";
const SETTINGS: &str = "Example.Settings";
const SELECTED: &str = "Example.Items.Selected";
const ELIGIBLE: &str = "Example.Targets.Eligible";
const ITEMS_KEY: Key = Key::new("Items");
const SELECTED_KEY: Key = Key::within("Selected Items", "Items");
const ELIGIBLE_KEY: Key = Key::within("Eligible Targets", "Targets");
const TARGETS_KEY: Key = Key::new("Targets");
const SETTINGS_KEY: Key = Key::new("Settings");
const TARGET: Key = Key::within("Example.Items.target", ITEMS);

#[derive(PartialEq)]
struct Item(Ref);

impl Wire for Item {
    fn shape() -> Shape {
        Shape::Row(vec![("target", Ref::shape())])
    }

    fn encode(&self, wire: &WireCx) -> Value {
        item(self.0.encode(wire))
    }

    fn decode(value: &Value, wire: &WireCx) -> Result<Self, BadInput> {
        Ref::decode(value.required_field("target")?, wire).map(Self)
    }
}

fn item(target: Value) -> Value {
    object(vec![("target", target)])
}

fn reference(number: u64) -> Value {
    item(Value::String(format!("Example.Targets~{number}")))
}

fn row(block: &str, number: u64, value: Value) -> Change {
    Change::Row {
        block: block.into(),
        id: format!("{block}~{number}"),
        value: Some(value),
    }
}

fn install() -> (Store, WireCx) {
    let mut store = Store::new().unwrap();
    let relations = Relations::new(
        &mut store,
        &[
            ITEMS_KEY,
            SELECTED_KEY,
            TARGETS_KEY,
            ELIGIBLE_KEY,
            SETTINGS_KEY,
        ],
    );
    let targets = Table::<()>::new(
        &mut store,
        relations,
        TARGETS_KEY,
        TableOrder::Set,
        TableSource::Owned,
        |_, _, _, _| {},
    )
    .unwrap();
    targets.persist(&mut store, TARGETS);
    let items = Table::<Item>::new(
        &mut store,
        relations,
        ITEMS_KEY,
        TableOrder::Set,
        TableSource::Owned,
        |item, _, _, facts| {
            facts.set_member(TARGETS_KEY, item.0, "Example.Items.target");
            facts.unique(TARGET, &item.0);
        },
    )
    .unwrap();
    items.persist(&mut store, ITEMS);
    Table::<Item>::subset(
        &mut store,
        items.members(),
        SELECTED_KEY,
        TableOrder::Set,
        |item, _, _, facts| facts.subset_member(ELIGIBLE_KEY, item.0, "Selected Items.target"),
    )
    .persist(&mut store, SELECTED);
    Table::<()>::subset(
        &mut store,
        targets.members(),
        ELIGIBLE_KEY,
        TableOrder::Set,
        |_, _, _, _| {},
    )
    .persist(&mut store, ELIGIBLE);
    Required::new(&mut store, relations, SETTINGS_KEY, (), |_, _| {}).persist(&mut store, SETTINGS);

    let mut wire = WireCx::default();
    wire.register_origin(ITEMS, items.origin().unwrap())
        .unwrap();
    wire.register_origin(TARGETS, targets.origin().unwrap())
        .unwrap();
    wire.set_kind::<Ref>(&[targets.origin().unwrap()]);
    (store, wire)
}

struct Fixture {
    dir: Directory,
    journal: Box<dyn Journal>,
    schema: SchemaDescription,
}

impl Fixture {
    fn new(item: Value) -> Self {
        let target = |block: &str| Field {
            name: "target".into(),
            atom: Atom::Identity(block.into()),
            optional: false,
            collection: None,
            pair: None,
            stages: vec![],
        };
        let schema = SchemaDescription {
            blocks: vec![
                Block {
                    name: TARGETS.into(),
                    kind: BlockKind::Owned(Collection::Set),
                    row: Row::default(),
                },
                Block {
                    name: ITEMS.into(),
                    kind: BlockKind::Owned(Collection::Set),
                    row: Row {
                        fields: vec![target(TARGETS)],
                        unique: vec![vec!["target".into()]],
                    },
                },
                Block {
                    name: SELECTED.into(),
                    kind: BlockKind::Subset(Collection::Set),
                    row: Row {
                        fields: vec![target(ELIGIBLE)],
                        unique: vec![],
                    },
                },
                Block {
                    name: ELIGIBLE.into(),
                    kind: BlockKind::Subset(Collection::Set),
                    row: Row::default(),
                },
                Block {
                    name: SETTINGS.into(),
                    kind: BlockKind::Singleton { required: true },
                    row: Row::default(),
                },
            ],
            ..Default::default()
        };
        let dir = Directory::new();
        let mut journal = dir.journal();
        assert!(journal.load_state().unwrap().is_none());
        let state = vec![
            Change::Counter {
                block: TARGETS.into(),
                last: 3,
            },
            Change::Counter {
                block: ITEMS.into(),
                last: 2,
            },
            row(TARGETS, 1, Value::Null),
            row(TARGETS, 2, Value::Null),
            row(ITEMS, 1, item),
            Change::Singleton {
                block: SETTINGS.into(),
                value: Some(Value::Null),
            },
        ];
        journal
            .append(
                1,
                &schema,
                &ChangeSet {
                    changes: state.clone(),
                    ..commit(1)
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
        journal.checkpoint(&Snapshot { state }).unwrap();
        Self {
            dir,
            journal,
            schema,
        }
    }

    fn append(&mut self, sequence: u64, change: Change) -> JournalLocation {
        let file = self.dir.0.join("log-2");
        let offset = fs::metadata(&file).unwrap().len();
        self.journal
            .append(
                sequence,
                &self.schema,
                &ChangeSet {
                    changes: vec![change],
                    ..commit(sequence)
                },
                None,
            )
            .unwrap();
        self.journal.sync().unwrap();
        JournalLocation {
            file,
            offset,
            sequence,
        }
    }

    fn recover(self) -> Result<(), LoadError> {
        drop(self.journal);
        let (store, wire) = install();
        store
            .open_journal(self.dir.journal(), &wire, self.schema, &[])
            .map(drop)
    }

    fn failure(self, expected: JournalLocation) -> LoadError {
        let error = self.recover().expect_err("invalid stored state loaded");
        let LoadError::At { location, error } = error else {
            panic!("expected a journal location in {error}");
        };
        assert_eq!(location, expected);
        *error
    }
}

#[test]
fn cleared_required_singleton_names_the_last_write() {
    let mut fixture = Fixture::new(reference(1));
    let at = fixture.append(
        2,
        Change::Singleton {
            block: SETTINGS.into(),
            value: None,
        },
    );
    assert_eq!(
        fixture.failure(at).to_string(),
        "Cannot load Example.Settings: Expected a required singleton row",
    );
}

#[test]
fn dangling_reference_names_its_write_before_an_unrelated_record() {
    let mut fixture = Fixture::new(reference(1));
    let at = fixture.append(2, row(ITEMS, 1, reference(3)));
    fixture.append(3, row(TARGETS, 2, Value::Null));
    let LoadError::Promises(faults) = fixture.failure(at) else {
        panic!("expected a broken promise");
    };
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].kind, FaultKind::Promise(Promise::SetMember));
}

#[test]
fn malformed_row_names_its_write_before_an_unrelated_record() {
    let mut fixture = Fixture::new(reference(1));
    let at = fixture.append(2, row(ITEMS, 1, item(Value::Bool(false))));
    fixture.append(3, row(TARGETS, 2, Value::Null));
    assert!(matches!(
        fixture.failure(at),
        LoadError::State { block, detail }
            if block == ITEMS && detail.starts_with("Example.Items~1: ")
    ));
}

#[test]
fn an_untouched_row_names_the_snapshot() {
    let mut fixture = Fixture::new(reference(3));
    fixture.append(2, row(TARGETS, 2, Value::Null));
    let file = fixture.dir.0.join("snap-1");
    let offset = frame::read(&fs::read(&file).unwrap()).unwrap().size as u64;
    let at = JournalLocation {
        file,
        offset,
        sequence: 1,
    };
    assert!(matches!(fixture.failure(at), LoadError::Promises(_)));
}

#[test]
fn uniqueness_names_the_later_write_even_if_its_row_sorts_first() {
    let mut fixture = Fixture::new(reference(1));
    fixture.append(2, row(ITEMS, 2, reference(2)));
    let at = fixture.append(3, row(ITEMS, 1, reference(2)));
    fixture.append(4, row(TARGETS, 2, Value::Null));
    let LoadError::Promises(faults) = fixture.failure(at) else {
        panic!("expected a broken promise");
    };
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].kind, FaultKind::Promise(Promise::Unique));
}

#[test]
fn only_the_final_row_values_are_checked() {
    let mut fixture = Fixture::new(reference(1));
    fixture.append(2, row(ITEMS, 1, item(Value::Bool(false))));
    fixture.append(3, row(ITEMS, 1, reference(2)));
    assert!(fixture.recover().is_ok());
}

#[test]
fn promises_from_different_records_each_name_their_write() {
    let mut fixture = Fixture::new(reference(1));
    let dangling = fixture.append(2, row(ITEMS, 1, reference(3)));
    let collision = fixture.append(3, row(ITEMS, 2, reference(3)));
    let error = fixture.recover().unwrap_err();
    let LoadError::Promises(faults) = &error else {
        panic!("expected broken promises");
    };
    assert_eq!(faults.len(), 3);
    let mut faults = faults.iter();
    assert!(
        faults
            .next()
            .unwrap()
            .to_string()
            .starts_with(&dangling.to_string())
    );
    assert!(faults.all(|fault| fault.to_string().starts_with(&collision.to_string())));
}

#[test]
fn subset_field_names_the_subset_row_write() {
    let mut fixture = Fixture::new(reference(1));
    let mut change = row(ITEMS, 1, reference(2));
    if let Change::Row { block, .. } = &mut change {
        *block = SELECTED.into();
    }
    let at = fixture.append(2, change);
    fixture.append(3, row(ITEMS, 1, reference(2)));
    let LoadError::Promises(faults) = fixture.failure(at) else {
        panic!("expected a broken promise");
    };
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].kind, FaultKind::Promise(Promise::SubsetMember));
}
