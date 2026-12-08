use super::*;

concept!(old_tracking, "old", "tracking");
concept!(new_tracking, "new", "tracking");
concept!(old_registry, "old", "registry");
concept!(new_registry, "new", "registry");
concept!(old_enrolling, "old", "enrolling");
concept!(new_enrolling, "new", "enrolling");
concept!(old_noting, "old", "noting");
concept!(new_noting, "new", "noting");

#[test]
fn checkpoint_requires_a_commit_before_publishing_the_new_schema() {
    for instance in ["Catalog", "Listing"] {
        let directory = Directory::new();
        let (store, state) = install!(directory, old_listing, "Listing", &[]);
        let mut store = store.unwrap();
        assert!(matches!(
            store.checkpoint().unwrap_err().persistence_error(),
            Some(LoadError::CheckpointPendingCommit)
        ));
        store
            .startup(1, 0, |flow| {
                let mut tx = state.tx(flow)?;
                let id = tx.items().add(old_listing::Item { name: "Ada".into() });
                tx.listed_items().add(id);
                Ok::<_, Fault>(())
            })
            .unwrap();
        drop(store);

        let title = format!("{instance}.Items.title");
        let mut aliases = vec![Alias {
            original: "Listing.Items.name",
            current: &title,
        }];
        if instance != "Listing" {
            aliases.push(Alias {
                original: "Listing",
                current: instance,
            });
        }
        let aliases = aliases.as_slice();
        let (upgrade, _) = install!(directory, new_listing, instance, aliases);
        let mut upgrade = upgrade.unwrap();
        assert!(matches!(
            upgrade.checkpoint().unwrap_err().persistence_error(),
            Some(LoadError::CheckpointPendingCommit)
        ));
        drop(upgrade);

        let (reopened, state) = install!(directory, old_listing, "Listing", &[]);
        reopened
            .unwrap()
            .read(2, |flow| {
                let tx = state.read_tx(flow)?;
                let id = tx.listed_items().find_by_name(&"Ada".into()).unwrap();
                assert_eq!(tx.items().get(id).unwrap().name(), "Ada");
                Ok::<_, Fault>(())
            })
            .unwrap();

        let (upgrade, _) = install!(directory, new_listing, instance, aliases);
        let mut upgrade = upgrade.unwrap();
        upgrade.startup(3, 0, |_| Ok::<_, Fault>(())).unwrap();
        upgrade.checkpoint().unwrap();
        drop(upgrade);

        let (reopened, state) = install!(directory, new_listing, instance, &[]);
        reopened
            .unwrap()
            .read(4, |flow| {
                let tx = state.read_tx(flow)?;
                let id = tx.listed_items().find_by_title(&"Ada".into()).unwrap();
                assert_eq!(tx.items().get(id).unwrap().title(), "Ada");
                Ok::<_, Fault>(())
            })
            .unwrap();
    }
}

#[test]
fn a_surviving_stage_cannot_be_aliased_to_rebind_containment() {
    let directory = Directory::new();
    let (store, state) = install!(
        directory,
        old_tracking,
        "Tracking",
        &[],
        |schema: &mut SchemaDescription| {
            schema.containments[0].0 = "Tracking.Grades.Late".into();
        }
    );
    store
        .unwrap()
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let id = tx.grades().add(old_tracking::Grade {
                status: old_tracking::GradeStatus::Released {
                    timeliness: old_tracking::ReleasedGradeTimeliness::Late,
                },
            });
            tx.audited_grades().add(id);
            Ok::<_, Fault>(())
        })
        .unwrap();
    let aliases = &[Alias {
        original: "Tracking.Grades.Late",
        current: "Tracking.Grades.Punctual",
    }];
    let (upgrade, _) = install!(directory, new_tracking, "Tracking", aliases);
    let error = upgrade.err().unwrap().to_string();
    assert!(
        error.contains("Invalid stored name alias Tracking.Grades.Late"),
        "{error}"
    );

    let (reopened, state) = install!(directory, old_tracking, "Tracking", &[]);
    reopened
        .unwrap()
        .read(2, |flow| {
            let tx = state.read_tx(flow)?;
            let late: Vec<_> = tx.grades().late().collect();
            assert_eq!(late.len(), 1);
            assert_eq!(tx.audited_grades().iter().collect::<Vec<_>>(), late);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn a_teacher_cannot_be_committed_as_a_student_row() {
    let directory = Directory::new();
    let (store, state, teachers, _) = install_roles!(directory, old_roles);
    let mut store = store.unwrap();
    let teacher = store
        .startup(1, 0, |flow| {
            let teacher = teachers.tx(flow).add(());
            state.tx(flow)?.staff().set(
                old_roles::Teacher::bind(teacher),
                old_roles::TeacherFields { name: "Ada".into() },
            );
            Ok::<_, Fault>(teacher)
        })
        .unwrap();
    let error = store
        .flow(2, 0, |flow| {
            state.tx(flow)?.people().set(
                old_roles::Student::bind(teacher),
                old_roles::StudentFields { name: "Ada".into() },
            );
            Ok::<_, Fault>(())
        })
        .unwrap_err();
    let engine::Failure::Fault(fault) = error else {
        panic!("expected a persistence fault");
    };
    assert!(
        fault.to_string().contains("origin outside its parameter"),
        "{fault}"
    );
    drop(store);

    let (reopened, state, _, wire) = install_roles!(directory, old_roles);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            assert_eq!(tx.people().iter().count(), 0);
            let staff = tx.staff();
            let id = staff.iter().next().unwrap();
            assert!(wire.is_origin(id.into(), "School.Teachers"));
            assert_eq!(staff.get(id).unwrap().name(), "Ada");
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn the_specific_origin_alias_wins_over_the_instance_alias() {
    let directory = Directory::new();
    let (store, state) = install!(directory, old_registry, "Shelf", &[]);
    store
        .unwrap()
        .startup(1, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let id = tx.items().add(old_registry::Item { name: "Ada".into() });
            tx.listed_items().add(id);
            Ok::<_, Fault>(())
        })
        .unwrap();

    let aliases = &[
        Alias {
            original: "Shelf",
            current: "Catalog",
        },
        Alias {
            original: "Shelf.Items",
            current: "Catalog.Books",
        },
    ];
    let (upgrade, _) = install!(directory, new_registry, "Catalog", aliases);
    upgrade
        .unwrap()
        .startup(2, 0, |_| Ok::<_, Fault>(()))
        .unwrap();

    let (reopened, state) = install!(directory, new_registry, "Catalog", &[]);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let id = tx.listed_books().find_by_name(&"Ada".into()).unwrap();
            assert_eq!(tx.books().get(id).unwrap().name(), "Ada");
            assert_eq!(tx.items().iter().count(), 0);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn materializing_an_implicit_parameter_set_keeps_its_memberships() {
    let directory = Directory::new();
    let (store, state, teachers, _) = install_roles!(directory, old_enrolling);
    store
        .unwrap()
        .startup(1, 0, |flow| {
            let id = old_enrolling::Teacher::bind(teachers.tx(flow).add(()));
            teachers.tx(flow).add(());
            state.tx(flow)?.active_teachers().add(id);
            Ok::<_, Fault>(())
        })
        .unwrap();
    let (upgrade, _, _, _) = install_roles!(directory, new_enrolling);
    upgrade
        .unwrap()
        .startup(2, 0, |_| Ok::<_, Fault>(()))
        .unwrap();

    let (reopened, state, _, wire) = install_roles!(directory, new_enrolling);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let base = tx.teachers();
            let id = tx.active_teachers().iter().next().unwrap();
            assert!(wire.is_origin(id.into(), "School.Teachers"));
            assert_eq!(base.iter().collect::<Vec<_>>(), [id]);
            assert_eq!(base.get(id).unwrap().name(), &None);
            Ok::<_, Fault>(())
        })
        .unwrap();
}

#[test]
fn dropping_an_action_input_and_adding_collections_preserves_stored_rows() {
    let directory = Directory::new();
    let (store, state) = install!(
        directory,
        old_noting,
        "Noting",
        &[],
        |schema: &mut SchemaDescription| {
            assert_eq!(
                schema
                    .normalizations
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>(),
                ["Noting.Text"]
            );
            // Earlier builds included the input-only type in the journal header.
            schema.normalizations.push(("Noting.Label".into(), 1));
        }
    );
    store
        .unwrap()
        .startup(1, 0, |flow| {
            state
                .tx(flow)?
                .notes()
                .add(old_noting::Note { body: "hi".into() });
            Ok::<_, Fault>(())
        })
        .unwrap();

    let (upgrade, _) = install!(directory, new_noting, "Noting", &[]);
    upgrade
        .unwrap()
        .startup(2, 0, |_| Ok::<_, Fault>(()))
        .unwrap();

    let (reopened, state) = install!(directory, new_noting, "Noting", &[]);
    reopened
        .unwrap()
        .read(3, |flow| {
            let tx = state.read_tx(flow)?;
            let notes = tx.notes();
            let id = notes.iter().next().unwrap();
            let note = notes.get(id).unwrap();
            assert_eq!(note.body(), "hi");
            assert_eq!(note.labels().iter().count(), 0);
            assert_eq!(note.history().iter().count(), 0);
            Ok::<_, Fault>(())
        })
        .unwrap();
}
