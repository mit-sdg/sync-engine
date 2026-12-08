use engine::persistence::{
    Alias, Atom, Block, BlockKind, Collection, Field, Row, SchemaDescription, SchemaIssue,
};

fn field(name: &str, optional: bool) -> Field {
    Field {
        name: name.into(),
        optional,
        atom: Atom::Value("Topics.Text".into()),
        collection: None,
        pair: None,
        stages: Vec::new(),
    }
}

fn schema() -> SchemaDescription {
    SchemaDescription {
        concepts: vec![("Topics".into(), "Categorizing".into())],
        normalizations: vec![("Topics.Text".into(), 1)],
        blocks: vec![Block {
            name: "Topics.Categories".into(),
            kind: BlockKind::Owned(Collection::Set),
            row: Row {
                fields: vec![field("name", false)],
                unique: vec![],
            },
        }],
        ..SchemaDescription::default()
    }
}

#[test]
fn accepts_additive_concepts_sets_subsets_singletons_fields_and_unique_keys() {
    let stored = schema();
    let mut current = stored.clone();
    current.concepts.push(("Users".into(), "Profiling".into()));
    for (name, kind) in [
        ("Users.Profiles", BlockKind::Owned(Collection::Set)),
        (
            "Topics.Categories.Featured",
            BlockKind::Subset(Collection::Set),
        ),
        ("Topics.Settings", BlockKind::Singleton { required: true }),
    ] {
        current.blocks.push(Block {
            name: name.into(),
            kind,
            row: Row::default(),
        });
    }
    current.blocks[0]
        .row
        .fields
        .push(field("description", true));
    current.blocks[0]
        .row
        .unique
        .push(vec!["Topics.Categories.name".into()]);
    assert_eq!(current.compatibility(&stored, &[]), Ok(()));
}

#[test]
fn accepts_declared_renames_and_rejects_alias_collisions() {
    let mut stored = schema();
    stored.blocks[0].row.fields.push(field("description", true));
    let mut current = stored.clone();
    current.blocks[0].name = "Topics.Shelves".into();
    current.blocks[0].row.fields[0].name = "title".into();
    let aliases = [
        Alias {
            original: "Topics.Categories",
            current: "Topics.Shelves",
        },
        Alias {
            original: "Topics.Categories.name",
            current: "Topics.Shelves.title",
        },
    ];
    assert_eq!(current.compatibility(&stored, &aliases), Ok(()));
    let collision = Alias {
        original: "Topics.Categories.description",
        current: "Topics.Shelves.title",
    };
    assert_eq!(
        current.compatibility(&stored, &[aliases[0], aliases[1], collision]),
        Err(vec![SchemaIssue::InvalidAlias {
            original: "Topics.Categories.description".into(),
            current: "Topics.Shelves.title".into(),
        },])
    );
}

#[test]
fn refuses_incompatible_changes_with_the_stored_names() {
    let stored = schema();
    let check = |current: SchemaDescription, kind: SchemaIssue, message| {
        let issues = current.compatibility(&stored, &[]).unwrap_err();
        assert_eq!(issues, vec![kind]);
        assert_eq!(issues[0].to_string(), message);
    };
    let mut current = stored.clone();
    current.blocks.clear();
    check(
        current,
        SchemaIssue::RemovedBlock("Topics.Categories".into()),
        "Removed stored declaration Topics.Categories",
    );

    let mut current = stored.clone();
    current.blocks[0].row.fields.clear();
    check(
        current,
        SchemaIssue::RemovedField("Topics.Categories.name".into()),
        "Removed stored field Topics.Categories.name",
    );

    let mut current = stored.clone();
    current.blocks[0]
        .row
        .fields
        .push(field("description", false));
    check(
        current,
        SchemaIssue::RequiredField("Topics.Categories.description".into()),
        "New required field Topics.Categories.description",
    );

    let mut current = stored.clone();
    current.blocks[0].row.fields[0].atom = Atom::Identity("Users.People".into());
    check(
        current,
        SchemaIssue::ChangedType("Topics.Categories.name".into()),
        "Changed type of stored field Topics.Categories.name",
    );

    let mut current = stored.clone();
    current.blocks[0].row.fields[0].collection = Some(Collection::Seq);
    check(
        current,
        SchemaIssue::ChangedCollection("Topics.Categories.name".into()),
        "Changed collection of Topics.Categories.name",
    );

    let mut current = stored.clone();
    current.normalizations[0].1 = 2;
    check(
        current,
        SchemaIssue::ChangedValueNormalization("Topics.Text".into()),
        "Changed normalization of value type Topics.Text",
    );

    let mut current = stored.clone();
    current.blocks[0].kind = BlockKind::Owned(Collection::Seq);
    check(
        current,
        SchemaIssue::ChangedCollection("Topics.Categories".into()),
        "Changed collection of Topics.Categories",
    );
}

#[test]
fn refuses_replaced_concepts_removed_constraints_and_changed_bindings() {
    let mut stored = schema();
    stored
        .parameters
        .push(("Topics.P".into(), vec!["Topics.Categories".into()]));
    stored.containments.push((
        "Topics.Categories".into(),
        "Topics.Categories.Visible".into(),
    ));
    stored.blocks[0]
        .row
        .unique
        .push(vec!["Topics.Categories.name".into()]);
    let mut current = stored.clone();
    current.concepts[0].1 = "Different".into();
    current.parameters.clear();
    current.blocks[0].row.unique.clear();
    current.normalizations.clear();
    current.containments.clear();
    assert_eq!(
        current.compatibility(&stored, &[]).unwrap_err(),
        [
            SchemaIssue::ChangedConcept("Topics".into()),
            SchemaIssue::RemovedUnique {
                block: "Topics.Categories".into(),
                fields: vec!["name".into()]
            },
            SchemaIssue::ChangedParameter("Topics.P".into()),
            SchemaIssue::ChangedValueNormalization("Topics.Text".into()),
            SchemaIssue::ChangedContainment {
                subject: "Topics.Categories".into(),
                target: "Topics.Categories.Visible".into(),
            },
        ]
    );

    let mut current = stored.clone();
    current.parameters[0].1[0] = "Other.Items".into();
    current.containments[0].1 = "Topics.Categories.Highlighted".into();
    assert!(matches!(
        current.compatibility(&stored, &[]).unwrap_err().as_slice(),
        [
            SchemaIssue::ChangedParameter(_),
            SchemaIssue::ChangedContainment { .. }
        ]
    ));
}

#[test]
fn aliases_rename_an_instance_and_its_unique_key_and_containment() {
    let mut stored = schema();
    stored
        .parameters
        .push(("Topics.P".into(), vec!["Topics.Categories".into()]));
    stored.containments.push((
        "Topics.Categories".into(),
        "Topics.Categories.Visible".into(),
    ));
    stored.blocks[0]
        .row
        .unique
        .push(vec!["Topics.Categories.name".into()]);
    stored.blocks.push(Block {
        name: "Topics.Categories.Visible".into(),
        kind: BlockKind::Subset(Collection::Set),
        row: Row::default(),
    });
    let mut current = stored.clone();
    current.blocks[1].name = "Sections.Categories.Public".into();
    current.concepts[0].0 = "Sections".into();
    current.normalizations[0].0 = "Sections.Text".into();
    current.parameters[0] = ("Sections.P".into(), vec!["Sections.Categories".into()]);
    current.containments[0] = (
        "Sections.Categories".into(),
        "Sections.Categories.Public".into(),
    );
    let block = &mut current.blocks[0];
    block.name = "Sections.Categories".into();
    block.row.fields[0].name = "title".into();
    block.row.fields[0].atom = Atom::Value("Sections.Text".into());
    block.row.unique[0][0] = "Sections.Categories.title".into();
    let aliases = [
        Alias {
            original: "Topics",
            current: "Sections",
        },
        Alias {
            original: "Topics.Categories.Visible",
            current: "Sections.Categories.Public",
        },
        Alias {
            original: "Topics.Categories.name",
            current: "Sections.Categories.title",
        },
    ];
    assert_eq!(current.compatibility(&stored, &aliases), Ok(()));
}

#[test]
fn accepts_more_classification_values_and_identity_origins() {
    let mut stored = schema();
    let block = &mut stored.blocks[0];
    block.row.fields.push(Field {
        atom: Atom::Classification {
            name: "Status".into(),
            values: vec!["Draft".into(), "Published".into()],
        },
        ..field("status", false)
    });
    block.row.fields.push(Field {
        atom: Atom::Identity("Topics.Targets".into()),
        ..field("target", false)
    });
    stored
        .parameters
        .push(("Topics.Target".into(), vec!["Posts.Items".into()]));
    let mut current = stored.clone();
    let Atom::Classification { values, .. } = &mut current.blocks[0].row.fields[1].atom else {
        panic!("expected classification");
    };
    values.push("Archived".into());
    current.parameters[0].1.push("Threads.Items".into());
    assert_eq!(current.compatibility(&stored, &[]), Ok(()));
    let issues = stored.compatibility(&current, &[]).unwrap_err();
    assert_eq!(
        issues,
        [
            SchemaIssue::ChangedClassificationValues("Topics.Categories.status".into()),
            SchemaIssue::ChangedParameter("Topics.Target".into()),
        ]
    );
    assert_eq!(
        issues[0].to_string(),
        "Changed classification values of stored field Topics.Categories.status"
    );
    assert_eq!(
        issues[1].to_string(),
        "Changed identity origins of parameter Topics.Target"
    );

    current.blocks[0].row.fields[2].atom = Atom::Identity("Topics.OtherTargets".into());
    let issues = current.compatibility(&stored, &[]).unwrap_err();
    assert_eq!(
        issues,
        [SchemaIssue::ChangedIdentityKinds(
            "Topics.Categories.target".into()
        )]
    );
    assert_eq!(
        issues[0].to_string(),
        "Changed identity kinds of stored field Topics.Categories.target"
    );
}

#[test]
fn refuses_optional_relaxations_and_names_removed_instances() {
    let mut stored = schema();
    stored.blocks.push(Block {
        name: "Topics.Settings".into(),
        kind: BlockKind::Singleton { required: true },
        row: Row::default(),
    });
    let mut current = stored.clone();
    current.concepts.clear();
    current.blocks[0].row.fields[0].optional = true;
    current.blocks[1].kind = BlockKind::Singleton { required: false };
    let issues = current.compatibility(&stored, &[]).unwrap_err();
    assert_eq!(
        issues,
        [
            SchemaIssue::RemovedConcept("Topics".into()),
            SchemaIssue::ChangedOptionality("Topics.Categories.name".into()),
            SchemaIssue::ChangedOptionality("Topics.Settings".into()),
        ]
    );
    assert_eq!(issues[0].to_string(), "Removed stored instance Topics");
    assert_eq!(
        issues[1].to_string(),
        "Changed optionality of Topics.Categories.name"
    );
    assert_eq!(
        issues[2].to_string(),
        "Changed optionality of Topics.Settings"
    );
}

#[test]
fn refuses_a_field_rename_that_reuses_the_original_name() {
    let mut stored = schema();
    stored.blocks[0].row.fields[0].name = "title".into();
    let mut current = stored.clone();
    current.blocks[0].row.fields[0].name = "label".into();
    current.blocks[0].row.fields.push(field("title", true));
    let aliases = [Alias {
        original: "Topics.Categories.title",
        current: "Topics.Categories.label",
    }];
    assert_eq!(
        current.compatibility(&stored, &aliases),
        Err(vec![SchemaIssue::InvalidAlias {
            original: "Topics.Categories.title".into(),
            current: "Topics.Categories.label".into(),
        }]),
    );
}

#[test]
fn aliases_cannot_merge_two_parameters_with_the_same_origins() {
    let mut stored = schema();
    let origins = vec!["Topics.Categories".into()];
    stored.parameters = vec![
        ("Topics.First".into(), origins.clone()),
        ("Topics.Second".into(), origins.clone()),
    ];
    let mut current = stored.clone();
    current.parameters = vec![("Topics.Combined".into(), origins)];
    let aliases = [
        Alias {
            original: "Topics.First",
            current: "Topics.Combined",
        },
        Alias {
            original: "Topics.Second",
            current: "Topics.Combined",
        },
    ];
    assert_eq!(
        current.compatibility(&stored, &aliases),
        Err(vec![SchemaIssue::InvalidAlias {
            original: "Topics.Second".into(),
            current: "Topics.Combined".into(),
        }])
    );
}

#[test]
fn accepts_containment_between_new_subsets_in_an_existing_instance() {
    let stored = schema();
    let mut current = stored.clone();
    for (name, kind) in [
        ("Topics.Files", BlockKind::Owned(Collection::Set)),
        ("Topics.Files.Active", BlockKind::Subset(Collection::Set)),
        ("Topics.Files.Selected", BlockKind::Subset(Collection::Set)),
    ] {
        current.blocks.push(Block {
            name: name.into(),
            kind,
            row: Row::default(),
        });
    }
    current
        .containments
        .push(("Topics.Files.Selected".into(), "Topics.Files.Active".into()));
    assert_eq!(current.compatibility(&stored, &[]), Ok(()));
}

#[test]
fn accepts_new_containment_of_an_existing_classification_subset() {
    let mut stored = schema();
    stored.blocks[0].row.fields.push(Field {
        atom: Atom::Classification {
            name: "Status".into(),
            values: vec!["Draft".into(), "Published".into()],
        },
        ..field("status", false)
    });
    let mut current = stored.clone();
    current.blocks.push(Block {
        name: "Topics.Categories.Shared".into(),
        kind: BlockKind::Subset(Collection::Set),
        row: Row::default(),
    });
    let subject = "Topics.Categories.Published".to_owned();
    let target = "Topics.Categories.Shared".to_owned();
    current.containments.push((subject, target));
    assert_eq!(current.compatibility(&stored, &[]), Ok(()));
}

#[test]
fn an_input_only_normalization_version_can_change() {
    let mut stored = schema();
    stored.normalizations.push(("Topics.Label".into(), 1));
    let mut current = stored.clone();
    current.normalizations[1].1 = 2;
    assert_eq!(current.compatibility(&stored, &[]), Ok(()));
}
