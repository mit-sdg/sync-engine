//! Field names, type resolution, and collection modifiers.

mod common;

use common::{check, field_types, located, stage, subset_member, with_state};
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
fn a_field_cannot_hold_a_singleton() {
    let (schema, diagnostics) =
        check(&["a Limits", "a set of Notes with", "  a Limits", "  a Title"]);
    assert_eq!(diagnostics, ["12:5 SingletonFieldType"]);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![("title", Type::Value("Title".into()))]
    );
}

#[test]
fn a_subset_member_field_requires_a_known_subset() {
    let (schema, diagnostics) =
        check(&["a set of Users", "a set of Notes with", "  a Verified User"]);
    assert_eq!(diagnostics, ["12:5 UnknownSubsetMember"]);
    assert!(schema.sets[1].fields.is_empty());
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
fn an_explicit_collection_singular_must_match_the_sets_member_type() {
    let state = [
        "a set of Teams with",
        "  a set of People (Human)",
        "a set of People (Person)",
    ];
    let reading = spec::read(&with_state(&state));
    assert_eq!(located(&reading), ["11:22 CollectionSingularMismatch"]);
    assert!(reading.schema.unwrap().sets[0].fields.is_empty());
}

#[test]
fn a_collection_cannot_be_optional() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  an optional set of Tags"]);
    assert_eq!(diagnostics, ["11:5 OptionalCollection"]);
    assert!(!schema.sets[0].fields[0].optional);
}

#[test]
fn a_collection_cannot_be_unique() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  a unique entries seq of Item"]);
    assert_eq!(diagnostics, ["11:5 UniqueCollection"]);
    assert!(schema.sets[0].uniques.is_empty());
}

#[test]
fn only_set_fields_can_have_a_with_block() {
    let (schema, diagnostics) = check(&[
        "a set of Lists with",
        "  an items seq of Item with",
        "    junk here",
        "    a Bad Unknown Type",
        "    a Status is Active or Inactive",
        "    Rule: discarded sequence position",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:5 SeqFieldBlock",
            "12:7 UnexpectedIndent",
            "12:7 UnrecognizedLine"
        ]
    );
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![(
            "items",
            collection(
                Collection::Seq,
                Type::Member {
                    set: "Items".into()
                }
            )
        )]
    );
    assert!(schema.classifications.is_empty());
    assert!(schema.rules.is_empty());
}

#[test]
fn a_named_collection_uses_the_written_element_type() {
    let state = ["a set of Lists with", "  an items seq of Item (Other)"];
    let reading = spec::read(&with_state(&state));
    assert_eq!(located(&reading), ["11:27 NamedCollectionSingular"]);

    let (schema, diagnostics) = check(&[state[0], "  an items seq of Item"]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(reading.schema.unwrap(), schema);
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
    for (sets, field, rejection) in [
        (
            ["a set of Items", "a set of Posts (Item)"],
            "  a Trusted Item",
            "11:12 DuplicateMemberType",
        ),
        (
            ["a set of People", "a set of Accounts (People)"],
            "  a Trusted People",
            "10:12 MissingSetSingular",
        ),
    ] {
        let (schema, diagnostics) = check(&[sets[0], sets[1], "a set of Notes with", field]);
        assert_eq!(
            diagnostics,
            [rejection, "13:5 UnknownSubsetMember"],
            "{field}"
        );
        assert!(schema.sets[1].fields.is_empty());
    }
}

#[test]
fn a_member_type_owned_by_a_later_set_does_not_count_as_rejected() {
    for (rejected, kept, field, expected) in [
        (
            "a set of Items (Person)",
            "a set of Folks (Person)",
            "  a set of Person",
            "10:12 ParameterSetName",
        ),
        (
            "a set of People",
            "a set of Accounts (People)",
            "  a set of People",
            "10:12 MissingSetSingular",
        ),
    ] {
        let (schema, diagnostics) = check(&[rejected, kept, "a set of Notes with", field]);
        assert_eq!(diagnostics, [expected, "13:5 MissingCollectionSingular"]);
        assert!(schema.sets[1].fields.is_empty());
    }
}
