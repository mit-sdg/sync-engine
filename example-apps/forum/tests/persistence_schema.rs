use std::{fs, path::PathBuf};

use engine::{
    Fault, FaultKind, Key, Promise, Relations, Store, Table, TableOrder, TableSource,
    persistence::{Alias, Block, BlockKind, Collection, LoadError, SchemaDescription},
    wire::WireCx,
};

mod values {
    pub type Text = String;
    pub type Label = String;
}

macro_rules! concept {
    ($module:ident, $edition:literal, $name:literal) => {
        #[allow(dead_code, reason = "the test uses part of the generated concept API")]
        mod $module {
            #[allow(unused_imports)]
            use super::values;
            include!(concat!(
                env!("OUT_DIR"),
                "/persistence_schema/",
                $edition,
                "/",
                $name,
                ".rs"
            ));
        }
    };
}

concept!(old_publishing, "old", "publishing");
concept!(new_publishing, "new", "publishing");
concept!(old_roles, "old", "roles");
concept!(new_roles, "new", "roles");
concept!(old_grading, "old", "grading");
concept!(new_grading, "new", "grading");
concept!(old_listing, "old", "listing");
concept!(new_listing, "new", "listing");

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "forum-schema-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn open(
        &self,
        store: Store,
        wire: &WireCx,
        schema: SchemaDescription,
        aliases: &[Alias<'_>],
    ) -> Result<Store, LoadError> {
        store.open_journal(
            persistence::open(&self.0, persistence::OpenMode::CreateIfMissing).unwrap(),
            wire,
            schema,
            aliases,
        )
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

macro_rules! install {
    ($directory:expr, $concept:ident, $name:expr, $aliases:expr $(, $describe:expr)?) => {{
        let mut store = Store::new().unwrap();
        let state = $concept::State::new(&mut store).unwrap();
        let mut wire = WireCx::default();
        for (set, origin) in state.wire_origins() {
            engine::application::register_origin(
                &mut wire,
                &format!("{}.{set}", $name),
                origin,
                &engine::application::Aliases {
                    origins: &[],
                    stored: $aliases,
                },
            )
            .unwrap();
        }
        state.persist(&mut store, $name);
        let mut schema = SchemaDescription::default();
        $concept::State::describe(&mut schema, $name);
        $( $describe(&mut schema); )?
        ($directory.open(store, &wire, schema, $aliases), state)
    }};
}

#[test]
fn moving_the_defining_field_cannot_change_a_stored_posts_stage() {
    let directory = Directory::new();
    let (store, state) = install!(directory, old_publishing, "Publishing", &[]);
    let mut store = store.unwrap();
    store
        .startup(1, 0, |flow| {
            state.tx(flow)?.posts().add(old_publishing::Post {
                prior: old_publishing::Status::Draft,
                workflow: old_publishing::PostStatus::Published,
            });
            Ok::<_, Fault>(())
        })
        .unwrap();
    assert_eq!(
        store
            .read(2, |flow| {
                Ok::<_, Fault>(state.read_tx(flow)?.posts().published().count())
            })
            .unwrap(),
        1
    );
    drop(store);

    let (upgrade, _) = install!(directory, new_publishing, "Publishing", &[]);
    assert!(
        upgrade
            .err()
            .unwrap()
            .to_string()
            .contains("Changed definition of stored stage Publishing.Posts.workflow.Published")
    );

    let (reopened, state) = install!(directory, old_publishing, "Publishing", &[]);
    assert_eq!(
        reopened
            .unwrap()
            .read(3, |flow| {
                Ok::<_, Fault>(state.read_tx(flow)?.posts().published().count())
            })
            .unwrap(),
        1
    );
}

macro_rules! install_school {
    ($directory:expr, $edition:ident) => {{
        const TEACHERS: Key = Key::new("Teachers");
        const STUDENTS: Key = Key::new("Students");
        let mut store = Store::new().unwrap();
        let relations = Relations::new(&mut store, &[TEACHERS, STUDENTS]);
        let state = $edition::State::new(&mut store).unwrap();
        let mut wire = WireCx::default();
        let mut schema = SchemaDescription::default();
        let [teachers, students] = [(TEACHERS, "School.Teachers"), (STUDENTS, "School.Students")]
            .map(|(key, name)| {
                let table = Table::<()>::new(
                    &mut store,
                    relations,
                    key,
                    TableOrder::Set,
                    TableSource::Owned,
                    |_, _, _, _| {},
                )
                .unwrap();
                table.persist(&mut store, name);
                wire.register_origin(name, table.origin().unwrap()).unwrap();
                schema.blocks.push(Block {
                    name: name.into(),
                    kind: BlockKind::Owned(Collection::Set),
                    row: Default::default(),
                });
                table
            });
        wire.set_kind::<$edition::Teacher>(&[teachers.origin().unwrap()]);
        wire.set_kind::<$edition::Student>(&[students.origin().unwrap()]);
        schema.parameters = vec![
            ("Roles.Teacher".into(), vec!["School.Teachers".into()]),
            ("Roles.Student".into(), vec!["School.Students".into()]),
        ];
        state.persist(&mut store, "Roles");
        $edition::State::describe(&mut schema, "Roles");
        (
            $directory.open(store, &wire, schema, &[]),
            state,
            (teachers, students),
            wire,
        )
    }};
}

macro_rules! install_roles {
    ($directory:expr, $edition:ident) => {{
        let (store, state, (teachers, _), wire) = install_school!($directory, $edition);
        (store, state, teachers, wire)
    }};
}

#[test]
fn swapping_parameter_sources_cannot_change_the_kind_of_a_stored_identity() {
    let directory = Directory::new();
    let (store, state, teachers, _) = install_roles!(directory, old_roles);
    let mut store = store.unwrap();
    store
        .startup(1, 0, |flow| {
            let id = old_roles::Teacher::bind(teachers.tx(flow).add(()));
            state
                .tx(flow)?
                .staff()
                .set(id, old_roles::TeacherFields { name: "Ada".into() });
            Ok::<_, Fault>(())
        })
        .unwrap();
    drop(store);

    let (upgrade, _, _, _) = install_roles!(directory, new_roles);
    assert!(
        upgrade
            .err()
            .unwrap()
            .to_string()
            .contains("Changed identity source of stored declaration Roles.Staff")
    );

    let (reopened, state, _, wire) = install_roles!(directory, old_roles);
    reopened
        .unwrap()
        .read(2, |flow| {
            let tx = state.read_tx(flow)?;
            let staff = tx.staff();
            let id: old_roles::Teacher = staff.iter().next().unwrap();
            assert!(wire.is_kind(id));
            assert!(wire.is_origin(id.into(), "School.Teachers"));
            assert_eq!(staff.get(id).unwrap().name(), "Ada");
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn new_containment_checks_existing_nested_stage_members() {
    for audited in [false, true] {
        let directory = Directory::new();
        let (store, state) = install!(directory, old_grading, "Grading", &[]);
        let mut store = store.unwrap();
        store
            .startup(1, 0, |flow| {
                let mut tx = state.tx(flow)?;
                let id = tx.grades().add(old_grading::Grade {
                    status: old_grading::GradeStatus::Released {
                        timeliness: old_grading::ReleasedGradeTimeliness::Late,
                    },
                });
                if audited {
                    tx.audited_grades().add(id);
                }
                Ok::<_, Fault>(())
            })
            .unwrap();
        drop(store);

        let (upgrade, _) = install!(directory, new_grading, "Grading", &[]);
        if audited {
            let mut store = upgrade.unwrap();
            store.startup(2, 0, |_| Ok::<_, Fault>(())).unwrap();
            drop(store);
            let (reopened, state) = install!(directory, new_grading, "Grading", &[]);
            reopened
                .unwrap()
                .read(3, |flow| {
                    let tx = state.read_tx(flow)?;
                    let late: Vec<_> = tx.grades().late().collect();
                    assert_eq!(late.len(), 1);
                    assert_eq!(tx.audited_grades().iter().collect::<Vec<_>>(), late);
                    Ok::<_, Fault>(())
                })
                .unwrap();
        } else {
            let LoadError::At { error, .. } = upgrade.err().unwrap() else {
                panic!("expected a located startup error");
            };
            let LoadError::Promises(faults) = *error else {
                panic!("expected a containment violation: {error}");
            };
            assert!(
                faults
                    .iter()
                    .any(|fault| fault.kind == FaultKind::Promise(Promise::Containment))
            );
            let (reopened, state) = install!(directory, old_grading, "Grading", &[]);
            reopened
                .unwrap()
                .read(3, |flow| {
                    let tx = state.read_tx(flow)?;
                    assert_eq!(tx.grades().late().count(), 1);
                    assert_eq!(tx.audited_grades().iter().count(), 0);
                    Ok::<_, Fault>(())
                })
                .unwrap();
        }
    }
}

#[test]
fn a_subsets_unique_key_follows_a_rename_of_its_inherited_field() {
    let directory = Directory::new();
    let (store, state) = install!(directory, old_listing, "Listing", &[]);
    let mut store = store.unwrap();
    store
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let id = tx.items().add(old_listing::Item { name: "Ada".into() });
            tx.listed_items().add(id);
            Ok::<_, Fault>(())
        })
        .unwrap();
    drop(store);
    let aliases = &[Alias {
        original: "Listing.Items.name",
        current: "Listing.Items.title",
    }];
    let (upgrade, _) = install!(directory, new_listing, "Listing", aliases);
    upgrade
        .unwrap()
        .startup(2, 0, |_| Ok::<_, Fault>(()))
        .unwrap();

    let (reopened, state) = install!(directory, new_listing, "Listing", aliases);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let listed = tx.listed_items();
            let id = listed.find_by_title(&"Ada".into()).unwrap();
            assert_eq!(tx.items().get(id).unwrap().title(), "Ada");
            assert_eq!(listed.iter().collect::<Vec<_>>(), [id]);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[path = "persistence_schema/review_four.rs"]
mod review_four;

#[path = "persistence_schema/review_five.rs"]
mod review_five;
