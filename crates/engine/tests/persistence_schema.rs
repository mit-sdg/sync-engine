use engine::persistence::{
    Alias, Atom, Block, BlockKind, Collection, Field, Row, SchemaDescription, SchemaIssue,
};

fn field(name: &str, optional: bool) -> Field {
    Field {
        name: name.into(),
        optional,
        atom: Atom::Value("Text".into()),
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
    current.blocks[0].row.unique.push(vec!["name".into()]);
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
        SchemaIssue::ChangedType("Topics.Categories.name".into()),
        "Changed type of stored field Topics.Categories.name",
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
        SchemaIssue::ChangedBlock("Topics.Categories".into()),
        "Changed kind of stored declaration Topics.Categories",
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
    stored.blocks[0].row.unique.push(vec!["name".into()]);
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
    current.containments.push((
        "Topics.Categories.Highlighted".into(),
        "Topics.Categories.Visible".into(),
    ));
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
    stored.blocks[0].row.unique.push(vec!["name".into()]);
    let mut current = stored.clone();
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
    block.row.unique[0][0] = "title".into();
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
