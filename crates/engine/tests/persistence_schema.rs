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
        normalizations: vec![("Text".into(), 1)],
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
        SchemaIssue::ChangedValueNormalization("Text".into()),
        "Changed normalization of value type Text",
    );

    let mut current = stored.clone();
    current.blocks[0].kind = BlockKind::Owned(Collection::Seq);
    check(
        current,
        SchemaIssue::ChangedBlock("Topics.Categories".into()),
        "Changed kind of stored declaration Topics.Categories",
    );
}
