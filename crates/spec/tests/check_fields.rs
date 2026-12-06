//! Field names, type resolution, and collection modifiers.

mod common;

use common::{check, field_types, stage, subset_member};
use spec::schema::Type;
use spec::written::Collection;

fn collection(collection: Collection, element: Type) -> Type {
    Type::Collection {
        collection,
        element: Box::new(element),
        fields: vec![],
        uniques: vec![],
    }
}

#[test]
fn fields_resolve_members_subset_members_classifications_and_value_types() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  an Item",
        "  a Category",
        "  a Verified User",
        "  a reviewStatus Status",
        "  an optional Title",
        "  a Başlıq",
        "  a müəllif Müəllif",
        "a set of Categories (Category)",
        "a set of Users with",
        "  a Status is Verified or Banned",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    let fields = &schema.sets[0].fields;
    assert_eq!(
        field_types(fields),
        [
            (
                "item",
                Type::Member {
                    set: "Items".into()
                }
            ),
            (
                "category",
                Type::Member {
                    set: "Categories".into()
                }
            ),
            ("verifiedUser", subset_member("Users", "Verified")),
            ("reviewStatus", stage("Status")),
            ("title", Type::Value("Title".into())),
            ("başlıq", Type::Value("Başlıq".into())),
            ("müəllif", Type::Value("Müəllif".into())),
        ]
    );
    assert!(fields[4].optional);
}

#[test]
fn an_unresolved_field_name_still_counts_as_written() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  a draft Unknown Author",
        "  a draft Text",
        "a set of Published Items with",
        "  a draft Text",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:5 UnknownSubsetMember",
            "12:5 DuplicateField",
            "14:5 DuplicateField"
        ]
    );
    assert!(schema.sets[0].fields.is_empty());
    assert!(schema.subsets[0].fields.is_empty());
}

#[test]
fn a_subset_cannot_redeclare_an_inherited_field_even_before_its_set() {
    let (schema, diagnostics) = check(&[
        "a set of Published Items with",
        "  a title Text",
        "  a Share",
        "a set of Items with",
        "  a Title",
    ]);
    assert_eq!(diagnostics, ["11:5 DuplicateField"]);
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        vec![("share", Type::Value("Share".into()))]
    );
}

#[test]
fn unnamed_collection_fields_resolve_their_element_types() {
    for (line, declarations, name, element) in [
        (
            "  a set of Tags",
            &[][..],
            "tags",
            Type::Value("Tag".into()),
        ),
        (
            "  a set of Categories",
            &["a set of Categories (Category)"],
            "categories",
            Type::Member {
                set: "Categories".into(),
            },
        ),
        (
            "  a set of Verified People",
            &["a set of People (Person)", "a set of Verified People"],
            "verifiedPeople",
            subset_member("People", "Verified"),
        ),
        (
            "  a set of Verified People (Person)",
            &["a set of People (Person)", "a set of Verified People"],
            "verifiedPeople",
            subset_member("People", "Verified"),
        ),
        (
            "  a set of People (Person)",
            &[],
            "people",
            Type::Value("Person".into()),
        ),
    ] {
        let mut state = vec!["a set of Notes with", line];
        state.extend_from_slice(declarations);
        let (schema, diagnostics) = check(&state);
        assert_eq!(diagnostics, Vec::<String>::new(), "{line}");
        assert_eq!(
            field_types(&schema.sets[0].fields),
            [(name, collection(Collection::Set, element))],
            "{line}"
        );
    }
}

#[test]
fn field_errors_keep_only_resolved_fields_and_valid_modifiers() {
    let users = "a set of Users";
    let verified = "  a Verified User";
    let entries = collection(
        Collection::Seq,
        Type::Member {
            set: "Items".into(),
        },
    );
    let tags = collection(Collection::Set, Type::Value("Tag".into()));
    for (lines, expected, kept) in [
        (
            &["  a Limits", "  a Title", "a Limits"][..],
            "11:5 SingletonFieldType",
            Some(("title", Type::Value("Title".into()))),
        ),
        (&[verified, users], "11:5 UnknownSubsetMember", None),
        (
            &[
                verified,
                users,
                "a set of Accounts",
                "a set of Verified Accounts",
            ],
            "11:5 UnknownSubsetMember",
            None,
        ),
        (
            &["  a set of People (Human)", "a set of People (Person)"],
            "11:22 CollectionSingularMismatch",
            None,
        ),
        (
            &["  an optional set of Tags"],
            "11:5 OptionalCollection",
            Some(("tags", tags)),
        ),
        (
            &["  a unique entries seq of Item"],
            "11:5 UniqueCollection",
            Some(("entries", entries.clone())),
        ),
        (
            &["  an items seq of Item (Other)"],
            "11:27 NamedCollectionSingular",
            Some(("items", entries)),
        ),
    ] {
        let mut state = vec!["a set of Notes with"];
        state.extend_from_slice(lines);
        let (schema, diagnostics) = check(&state);
        assert_eq!(diagnostics, [expected], "{lines:?}");
        let notes = &schema.sets[0];
        assert_eq!(
            field_types(&notes.fields),
            Vec::from_iter(kept),
            "{lines:?}"
        );
        assert!(notes.uniques.is_empty());
        assert!(notes.fields.iter().all(|field| !field.optional));
    }
}

#[test]
fn only_set_fields_can_have_a_with_block() {
    for (seq, with, expected) in [
        (
            "  an items seq of Item with",
            true,
            &["11:5 SeqFieldBlock", "12:7 FieldTypeWordCount"][..],
        ),
        ("  an items seq of Item", false, &["12:1 IndentedTooFar"]),
    ] {
        let (schema, diagnostics) = check(&[
            "a set of Lists with",
            seq,
            "    a Bad Unknown Type",
            "    a Title",
            "    Rule: kept sequence position",
        ]);
        assert_eq!(diagnostics, expected);
        let list_fields = &schema.sets[0].fields;
        let Type::Collection {
            collection,
            element,
            fields,
            ..
        } = &list_fields[0].ty
        else {
            panic!("expected a seq field");
        };
        assert_eq!(*collection, Collection::Seq);
        assert_eq!(
            element.as_ref(),
            &Type::Member {
                set: "Items".into()
            }
        );
        let expected_title = [("title", Type::Value("Title".into()))];
        if with {
            // The block is checked for its own mistakes but is not part of the schema.
            assert!(fields.is_empty());
            assert_eq!(list_fields.len(), 1);
        } else {
            assert!(fields.is_empty());
            assert_eq!(field_types(&list_fields[1..]), expected_title);
        }
        assert_eq!(schema.rules, ["kept sequence position"]);
    }
}

#[test]
fn unique_on_a_singleton_is_checked_without_dropping_its_fields() {
    let (schema, diagnostics) = common::check(&[
        "a Settings with",
        "  a unique Code",
        "  a Theme",
        "  unique code",
    ]);
    assert_eq!(
        diagnostics,
        ["11:5 UniqueSingletonField", "13:5 UniqueSingletonLine"]
    );
    let fields = &schema.singletons[0].fields;
    assert_eq!(
        fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        ["code", "theme"]
    );
}

#[test]
fn a_seq_fields_rejected_block_does_not_make_its_unique_lines_misfit() {
    let (_, diagnostics) = check(&[
        "a set of Notes with",
        "  an items seq of Item with",
        "    a Title",
        "    unique title",
        "    unique missing",
    ]);
    assert_eq!(
        diagnostics,
        ["11:5 SeqFieldBlock", "14:14 UnknownUniqueField"]
    );
}

#[test]
fn value_types_are_collected_in_schema_order_including_collection_fields() {
    let (schema, diagnostics) = check(&[
        "a set of Pinned Notes with",
        "  a Share",
        "a Limits with",
        "  an Amount",
        "a set of Notes with",
        "  a Title",
        "  a set of Parts with",
        "    a Weight",
        "    a set of Tags with",
        "      an Amount",
        "  a Body",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(
        schema.value_types,
        ["Title", "Part", "Weight", "Tag", "Amount", "Body", "Share"]
    );
}

#[test]
fn a_failed_collection_block_is_checked_without_contributing_value_types() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a set of Produce with",
        "    a Title",
        "    a Catgory",
        "    unique missing",
        "  a Catgory",
        "a set of Categories (Category)",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:5 MissingCollectionSingular",
            "14:14 UnknownUniqueField",
            "15:5 NearValueType",
        ]
    );
    assert_eq!(
        field_types(&schema.sets[0].fields),
        [("catgory", Type::Value("Catgory".into()))]
    );
    assert_eq!(schema.value_types, ["Catgory"]);
}

#[test]
fn rule_text_keeps_source_order_across_blocks() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a set of Parts with",
        "    Rule: the amount is positive",
        "  Rule: a note has a part",
        "Rule: every note has a name",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(
        schema.rules,
        [
            "the amount is positive",
            "a note has a part",
            "every note has a name",
        ]
    );
}

#[test]
fn a_rejected_set_does_not_hide_an_unknown_subset_of_a_kept_set() {
    let (schema, diagnostics) = check(&[
        "a set of Items",
        "a set of Posts (Item)",
        "a set of Notes with",
        "  a Trusted Item",
    ]);
    assert_eq!(
        diagnostics,
        ["11:12 DuplicateMemberType", "13:5 UnknownSubsetMember"]
    );
    assert!(schema.sets[1].fields.is_empty());
}
