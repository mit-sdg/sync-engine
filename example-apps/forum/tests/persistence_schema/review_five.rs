use super::*;
use engine::{
    Failure, TraceId,
    application::AfterQueue,
    persistence::{AfterPayload, Change, ChangeSet},
    wire::{BadInput, Shape, Value, Wire},
};

concept!(old_enrolling, "old", "enrolling");
concept!(new_enrolling, "new", "enrolling");

#[test]
fn materializing_an_implicit_set_keeps_members_referenced_by_fields() {
    let directory = Directory::new();
    let (store, state, (teachers, students), _) = install_school!(directory, old_enrolling);
    store
        .unwrap()
        .startup(1, 0, |flow| {
            let mentor = old_enrolling::Teacher::bind(teachers.tx(flow).add(()));
            teachers.tx(flow).add(());
            let student = old_enrolling::Student::bind(students.tx(flow).add(()));
            state.tx(flow)?.people().set(
                student,
                old_enrolling::StudentFields {
                    name: "Ada".into(),
                    mentor: Some(mentor),
                },
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
    let (upgrade, _, _, _) = install_school!(directory, new_enrolling);
    upgrade
        .unwrap()
        .startup(2, 0, |_| Ok::<_, Fault>(()))
        .unwrap();

    let (reopened, state, _, wire) = install_school!(directory, new_enrolling);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let people = tx.people();
            let person = people.get(people.iter().next().unwrap()).unwrap();
            assert_eq!(person.name(), "Ada");
            let mentor = person.mentor().unwrap();
            assert!(wire.is_origin(mentor.into(), "School.Teachers"));
            assert_eq!(tx.teachers().iter().collect::<Vec<_>>(), [mentor]);
            assert_eq!(tx.teachers().get(mentor).unwrap().name(), &None);
            assert_eq!(tx.active_teachers().iter().count(), 0);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn an_implicit_subset_checks_its_parent_origin_at_commit_and_load() {
    let directory = Directory::new();
    let (store, state, (teachers, students), _) = install_school!(directory, old_enrolling);
    let mut store = store.unwrap();
    let student = store
        .startup(1, 0, |flow| {
            let teacher = old_enrolling::Teacher::bind(teachers.tx(flow).add(()));
            state.tx(flow)?.active_teachers().add(teacher);
            Ok::<_, Fault>(students.tx(flow).add(()))
        })
        .unwrap();
    let Failure::Fault(error) = store
        .flow(2, 0, |flow| {
            state
                .tx(flow)?
                .active_teachers()
                .add(old_enrolling::Teacher::bind(student));
            Ok::<_, Fault>(())
        })
        .unwrap_err()
    else {
        panic!("expected a journal fault")
    };
    let error = error.to_string();
    assert!(
        error.contains("Roles.Teachers.Active") && error.contains("School.Students~1"),
        "{error}"
    );
    drop(store);

    let (reopened, state, _, wire) = install_school!(directory, old_enrolling);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let active: Vec<_> = tx.active_teachers().iter().collect();
            assert_eq!(active.len(), 1);
            assert!(wire.is_origin(active[0].into(), "School.Teachers"));
            Ok::<_, Fault>(())
        })
        .unwrap();

    let mut journal = persistence::open(&directory.0, persistence::OpenMode::Existing).unwrap();
    let loaded = journal.load_state().unwrap().unwrap();
    journal
        .append(
            loaded.last_sequence + 1,
            &loaded.state.schema,
            &ChangeSet {
                request: "old writer".into(),
                now: 4,
                trace: TraceId(loaded.last_trace.0 + 1),
                changes: vec![Change::Row {
                    block: "Roles.Teachers.Active".into(),
                    id: "School.Students~1".into(),
                    value: Some(Value::Null),
                }],
            },
            None,
        )
        .unwrap();
    journal.sync().unwrap();
    drop(journal);

    let (reopened, _, _, _) = install_school!(directory, old_enrolling);
    let error = reopened.err().unwrap().to_string();
    assert!(
        error.contains("Roles.Teachers.Active")
            && error.contains("School.Students~1")
            && error.contains("outside its parameter"),
        "{error}"
    );
}

#[allow(dead_code)]
mod normalizing_listing {
    mod values {
        pub use super::super::Name as Text;
    }
    include!(concat!(
        env!("OUT_DIR"),
        "/persistence_schema/old/listing.rs"
    ));
}

#[test]
fn a_row_that_compares_equal_but_would_normalize_faults_before_acknowledgement() {
    let directory = Directory::new();
    let (store, state) = install!(directory, normalizing_listing, "Listing", &[]);
    let mut store = store.unwrap();
    store
        .startup(1, 0, |flow| {
            state.tx(flow)?.items().add(normalizing_listing::Item {
                name: Name("ada".into()),
            });
            Ok::<_, Fault>(())
        })
        .unwrap();
    let Failure::Fault(error) = store
        .flow(2, 0, |flow| {
            state.tx(flow)?.items().add(normalizing_listing::Item {
                name: Name("Ada".into()),
            });
            Ok::<_, Fault>(())
        })
        .unwrap_err()
    else {
        panic!("expected a journal fault")
    };
    let error = error.to_string();
    assert!(
        error.contains("Listing.Items") && error.contains("name") && error.contains("Name"),
        "{error}"
    );
    drop(store);

    let (reopened, state) = install!(directory, normalizing_listing, "Listing", &[]);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let items = tx.items();
            assert_eq!(
                items
                    .iter()
                    .map(|id| &items.get(id).unwrap().name().0)
                    .collect::<Vec<_>>(),
                ["ada"]
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[derive(Clone, Debug)]
pub struct Name(String);

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Name {}

impl std::hash::Hash for Name {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_ascii_lowercase().hash(state);
    }
}

impl Wire for Name {
    const NORMALIZATION_VERSION: u64 = 2;

    fn shape() -> Shape {
        Shape::Text
    }

    fn encode(&self, wire: &WireCx) -> Value {
        self.0.encode(wire)
    }

    fn decode(value: &Value, wire: &WireCx) -> Result<Self, BadInput> {
        String::decode(value, wire).map(|name| Self(name.to_ascii_lowercase()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Label(String);

impl Wire for Label {
    fn shape() -> Shape {
        Shape::Text
    }

    fn encode(&self, wire: &WireCx) -> Value {
        self.0.to_ascii_lowercase().encode(wire)
    }

    fn decode(value: &Value, wire: &WireCx) -> Result<Self, BadInput> {
        String::decode(value, wire).map(Self)
    }
}

#[allow(dead_code)]
mod encoding_listing {
    mod values {
        pub use super::super::Label as Text;
    }
    include!(concat!(
        env!("OUT_DIR"),
        "/persistence_schema/old/listing.rs"
    ));
}

#[test]
fn a_row_whose_encoder_changes_its_value_faults_before_acknowledgement() {
    let directory = Directory::new();
    let (store, state) = install!(directory, encoding_listing, "Listing", &[]);
    let mut store = store.unwrap();
    store
        .startup(1, 0, |flow| {
            state.tx(flow)?.items().add(encoding_listing::Item {
                name: Label("ada".into()),
            });
            Ok::<_, Fault>(())
        })
        .unwrap();
    let Failure::Fault(error) = store
        .flow(2, 0, |flow| {
            state.tx(flow)?.items().add(encoding_listing::Item {
                name: Label("Ada".into()),
            });
            Ok::<_, Fault>(())
        })
        .unwrap_err()
    else {
        panic!("expected a journal fault")
    };
    let error = error.to_string();
    assert!(
        error.contains("Listing.Items") && error.contains("name") && error.contains("Label"),
        "{error}"
    );
    drop(store);

    let (reopened, state) = install!(directory, encoding_listing, "Listing", &[]);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let items = tx.items();
            assert_eq!(
                items
                    .iter()
                    .map(|id| items.get(id).unwrap().name().0.as_str())
                    .collect::<Vec<_>>(),
                ["ada"]
            );
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Run<T>(T);

impl<T: Wire + PartialEq> Wire for Run<T> {
    fn shape() -> Shape {
        Shape::Any
    }

    fn encode(&self, wire: &WireCx) -> Value {
        engine::wire::after_envelope("Deliver", 1, [("label", self.0.encode(wire))])
    }

    fn decode(value: &Value, wire: &WireCx) -> Result<Self, BadInput> {
        let (reaction, fields) = engine::wire::read_after_envelope(value, wire, 1)?;
        if reaction != "Deliver" {
            return Err(BadInput::Expected("Deliver reaction"));
        }
        engine::wire::stored_field(
            engine::wire::required(&fields, wire, "label"),
            wire,
            "label",
        )
        .map(Self)
    }

    fn changed_on_reload(&self, reloaded: &Self, wire: &WireCx) -> Option<BadInput>
    where
        Self: PartialEq,
    {
        self.0
            .changed_on_reload(&reloaded.0, wire)
            .map(|error| BadInput::StoredField("label", Box::new(error)))
    }
}

fn delivery_schema<T: Wire>() -> Vec<AfterPayload> {
    vec![AfterPayload {
        reaction: "Deliver".into(),
        version: 1,
        fields: vec![(
            "label".into(),
            Value::List(vec![
                Value::String("value".into()),
                Value::String("Name".into()),
                Value::Integer(T::NORMALIZATION_VERSION.into()),
            ]),
        )],
    }]
}

fn delivery_queue<T: Wire + Clone + PartialEq + 'static>(
    directory: &Directory,
) -> (Result<Store, LoadError>, AfterQueue<Run<T>>) {
    delivery_queue_with_schema(directory, delivery_schema::<T>())
}

fn delivery_queue_with_schema<T: Wire + Clone + PartialEq + 'static>(
    directory: &Directory,
    payloads: Vec<AfterPayload>,
) -> (Result<Store, LoadError>, AfterQueue<Run<T>>) {
    let mut store = Store::new().unwrap();
    let queue = AfterQueue::new(&mut store).unwrap();
    let mut wire = WireCx::default();
    queue.persist(&mut store, &mut wire).unwrap();
    let mut schema = SchemaDescription::default();
    AfterQueue::<Run<T>>::describe(&mut schema, payloads);
    (directory.open(store, &wire, schema, &[]), queue)
}

#[test]
fn a_pending_value_type_normalization_cannot_change_on_upgrade() {
    let directory = Directory::new();
    let (store, queue) = delivery_queue::<String>(&directory);
    store
        .unwrap()
        .startup(1, 0, |flow| {
            assert!(queue.enqueue(flow, Run("Ada".into())));
            Ok::<_, Fault>(())
        })
        .unwrap();

    let (upgrade, _) = delivery_queue::<Name>(&directory);
    let error = upgrade.err().unwrap().to_string();
    assert!(
        error.contains("normalization") && error.contains("Deliver.label"),
        "{error}"
    );

    let (reopened, queue) = delivery_queue::<String>(&directory);
    let pending = queue.pending(&mut reopened.unwrap()).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].0, "Ada");
}

#[test]
fn singleton_and_pending_writes_that_would_normalize_are_rolled_back() {
    check_singleton_and_pending(Name, |name| &name.0, "Name");
    check_singleton_and_pending(Label, |label| &label.0, "Label");
}

fn check_singleton_and_pending<T: Wire + Clone + PartialEq + 'static>(
    value: fn(String) -> T,
    text: fn(&T) -> &str,
    type_name: &str,
) {
    use engine::Single;

    let directory = Directory::new();
    let install = || {
        const LATEST: Key = Key::new("Latest");
        let mut store = Store::new().unwrap();
        let relations = Relations::new(&mut store, &[LATEST]);
        let latest = Single::<Run<T>>::new(&mut store, relations, LATEST, |_, _| {});
        latest.persist(&mut store, "Latest");
        let queue = AfterQueue::<Run<T>>::new(&mut store).unwrap();
        let mut wire = WireCx::default();
        queue.persist(&mut store, &mut wire).unwrap();
        let mut schema = SchemaDescription::default();
        schema.blocks.push(Block {
            name: "Latest".into(),
            kind: BlockKind::Singleton { required: false },
            row: Default::default(),
        });
        AfterQueue::<Run<T>>::describe(&mut schema, delivery_schema::<T>());
        (
            directory.open(store, &wire, schema, &[]).unwrap(),
            latest,
            queue,
        )
    };
    let delivery = |label: &str| Run(value(label.into()));
    let (mut store, latest, queue) = install();
    store
        .startup(1, 0, |flow| {
            latest.tx(flow).set(delivery("ada"));
            queue.enqueue(flow, delivery("ada"));
            Ok::<_, Fault>(())
        })
        .unwrap();
    for (block, write_singleton) in [("Latest", true), ("$after.pending", false)] {
        let Failure::Fault(error) = store
            .flow(2, 0, |flow| {
                if write_singleton {
                    latest.tx(flow).set(delivery("Ada"));
                } else {
                    queue.enqueue(flow, delivery("Ada"));
                }
                Ok::<_, Fault>(())
            })
            .unwrap_err()
        else {
            panic!("expected a journal fault")
        };
        let error = error.to_string();
        assert!(
            error.contains(block) && error.contains("label") && error.contains(type_name),
            "{error}"
        );
    }
    drop(store);

    let (mut reopened, latest, queue) = install();
    reopened
        .read(3, |flow| {
            assert_eq!(text(&latest.read(flow).get().unwrap().0), "ada");
            Ok::<_, Fault>(())
        })
        .unwrap();
    let pending = queue.pending(&mut reopened).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(text(&pending[0].0), "ada");
}

#[test]
fn pending_classifications_can_gain_values_at_any_depth() {
    let text = |name: &str| Value::String(name.into());
    for (wrap_type, payload) in [
        (false, text("Draft")),
        (
            true,
            Value::List(vec![Value::Object(vec![("status".into(), text("Draft"))])]),
        ),
    ] {
        let directory = Directory::new();
        let open = |variants: &[&str]| {
            let classification = Value::List(vec![
                text("classification"),
                text("Listing"),
                text("Status"),
                Value::List(variants.iter().map(|name| text(name)).collect()),
            ]);
            let field_type = if wrap_type {
                let row = Value::List(vec![
                    text("row"),
                    Value::List(vec![Value::List(vec![text("status"), classification])]),
                ]);
                Value::List(vec![text("optional"), Value::List(vec![text("seq"), row])])
            } else {
                classification
            };
            let mut payloads = delivery_schema::<Value>();
            payloads[0].fields[0].1 = field_type;
            delivery_queue_with_schema::<Value>(&directory, payloads)
        };

        let (stored, queue) = open(&["Draft", "Sent"]);
        stored
            .unwrap()
            .startup(1, 0, |flow| {
                assert!(queue.enqueue(flow, Run(payload.clone())));
                Ok::<_, Fault>(())
            })
            .unwrap();

        assert!(open(&["Draft", "Archived"]).0.is_err());
        let (upgrade, queue) = open(&["Draft", "Sent", "Archived"]);
        let mut upgrade = upgrade.unwrap();
        assert_eq!(queue.pending(&mut upgrade).unwrap(), [Run(payload.clone())]);
        upgrade.startup(2, 0, |_| Ok::<_, Fault>(())).unwrap();
        drop(upgrade);

        let (reopened, queue) = open(&["Draft", "Sent", "Archived"]);
        assert_eq!(
            queue.pending(&mut reopened.unwrap()).unwrap(),
            [Run(payload)]
        );
    }
}

#[test]
fn pending_identity_origins_can_grow_but_cannot_narrow() {
    let directory = Directory::new();
    let text = |name: &str| Value::String(name.into());
    let open = |origins: &[&str]| {
        let mut payloads = delivery_schema::<Value>();
        let identity = Value::List(vec![
            text("identity"),
            Value::List(origins.iter().map(|name| text(name)).collect()),
        ]);
        payloads[0].fields[0].1 = Value::List(vec![text("optional"), identity]);
        delivery_queue_with_schema::<Value>(&directory, payloads)
    };
    let original = ["$after.pending"];
    let extended = ["$after.pending", "School.Students"];
    let pending = Run(text("$after.pending~1"));
    let (stored, queue) = open(&original);
    stored
        .unwrap()
        .startup(1, 0, |flow| {
            assert!(queue.enqueue(flow, pending.clone()));
            Ok::<_, Fault>(())
        })
        .unwrap();

    let (upgrade, _) = open(&extended);
    upgrade
        .unwrap()
        .startup(2, 0, |_| Ok::<_, Fault>(()))
        .unwrap();

    let error = open(&original).0.err().unwrap().to_string();
    assert!(error.contains("pending field Deliver.label"), "{error}");

    let (reopened, queue) = open(&extended);
    assert_eq!(queue.pending(&mut reopened.unwrap()).unwrap(), [pending]);
}
