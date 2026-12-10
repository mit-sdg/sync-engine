use super::*;
use engine::persistence::{BlockState, Stage, StoredState};

const LISTS: &str = "Example.Lists";
const TARGETS: &str = "Example.Targets";
const POSTS: &str = "Posting.Posts";

fn identity(name: &str, block: &str) -> Field {
    Field {
        name: name.into(),
        atom: Atom::Identity(block.into()),
        optional: false,
        collection: None,
        pair: None,
        stages: vec![],
    }
}

fn migrate_lists(state: &mut StoredState, target: &SchemaDescription) -> Result<bool> {
    let old_json = state.schema.to_json().unwrap();
    let new_json = target.to_json().unwrap();
    let migrations = Migrations::new(
        &[
            SchemaVersion {
                version: "0001",
                json: &old_json,
            },
            SchemaVersion {
                version: "0002",
                json: &new_json,
            },
        ],
        &[Step {
            from: "0001",
            to: "0002",
            run: |m| m.move_rows(LISTS, TARGETS, "target", |_, new| new.set("note", "moved")),
        }],
        target,
    )?;
    migrations.migrate(state, target, &[], 0)
}

fn lists() -> (StoredState, SchemaDescription) {
    let mut posting = schema("content", "Content");
    posting.blocks[0].name = POSTS.into();
    let mut target = posting;
    target
        .parameters
        .push(("Example.Target".into(), vec![POSTS.into()]));
    target.blocks.push(Block {
        name: TARGETS.into(),
        kind: BlockKind::Parameter {
            collection: Collection::Set,
            parameter: "Example.Target".into(),
        },
        row: Row::default(),
    });
    let mut old = target.clone();
    old.blocks.push(Block {
        name: LISTS.into(),
        kind: BlockKind::Owned(Collection::Set),
        row: Row {
            fields: vec![identity("target", TARGETS)],
            unique: vec![vec![format!("{LISTS}.target")]],
        },
    });
    target.blocks[1].row.fields.push(Field {
        name: "note".into(),
        atom: Atom::Value("Example.Note".into()),
        optional: false,
        collection: None,
        pair: None,
        stages: vec![],
    });
    let state = StoredState {
        schema: old,
        blocks: [(
            POSTS.into(),
            BlockState {
                counter: Some(1),
                ..BlockState::default()
            },
        )]
        .into(),
    };
    (state, target)
}

#[test]
fn move_refuses_a_stored_reference_to_the_owned_set_even_when_empty() {
    for referent in [LISTS, "Example.Lists.Open"] {
        let (mut state, target) = lists();
        state.schema.blocks[2].row.fields.push(Field {
            name: "stage".into(),
            atom: Atom::Classification {
                name: "Example.Stage".into(),
                values: vec!["Open".into()],
            },
            optional: false,
            collection: None,
            pair: None,
            stages: vec![Stage {
                name: "Open".into(),
                row: Row::default(),
            }],
        });
        let mut reference = identity("members", POSTS);
        reference.collection = Some(Collection::Set);
        reference.pair = Some(Row {
            fields: vec![identity("list", referent)],
            unique: vec![],
        });
        state.schema.blocks[0].row.fields.push(reference);
        let error = migrate_lists(&mut state, &target).unwrap_err().to_string();
        assert!(error.contains(LISTS), "{error}");
        assert!(error.contains("Posting.Posts.members.list"), "{error}");
    }
}

#[test]
fn move_refuses_duplicate_keys_and_names_both_the_offending_row_and_key() {
    let (mut state, target) = lists();
    let post = "Posting.Posts~1";
    state.blocks.insert(
        LISTS.into(),
        BlockState {
            counter: Some(2),
            rows: [1, 2]
                .map(|n| {
                    (
                        format!("{LISTS}~{n}"),
                        object(vec![("target", Value::String(post.into()))]),
                    )
                })
                .into(),
            ..BlockState::default()
        },
    );
    let error = migrate_lists(&mut state, &target).unwrap_err().to_string();
    assert!(error.contains("Example.Lists~2"), "{error}");
    assert!(
        error.contains("Duplicate move key target: Posting.Posts~1"),
        "{error}"
    );
    assert_eq!(state.blocks[LISTS].rows.len(), 2);
    assert_eq!(state.blocks[TARGETS].rows[post], Value::Null);
}
