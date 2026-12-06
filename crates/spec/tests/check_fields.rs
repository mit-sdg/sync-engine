//! Field names, type resolution, and collection modifiers.

mod common;

use common::{check, field_types, kinds, with_state};
use spec::Kind;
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
fn fields_resolve_parameter_and_set_members() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  an Item",
        "  a Category",
        "a set of Categories (Category)",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![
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
        ]
    );
}

#[test]
fn a_subset_member_field_uses_a_camel_case_name() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a Verified User",
        "a set of Users with",
        "  a Status is Verified or Banned",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![(
            "verifiedUser",
            Type::SubsetMember {
                set: "Users".into(),
                qualifier: "Verified".into(),
            }
        )]
    );
}

#[test]
fn a_field_can_reference_a_classification_type_defined_later() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a reviewStatus Status",
        "a set of Users with",
        "  a Status is Verified or Banned",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![("reviewStatus", Type::Classification("Status".into()))]
    );
}

#[test]
fn an_unrecognized_single_word_type_is_an_opaque_value_type() {
    let (schema, diagnostics) =
        check(&["a set of Notes with", "  an optional Title", "  a Başlıq"]);
    assert_eq!(diagnostics, []);
    let fields = &schema.sets[0].fields;
    assert_eq!(
        field_types(fields),
        vec![
            ("title", Type::Value("Title".into())),
            ("başlıq", Type::Value("Başlıq".into()))
        ]
    );
    assert!(fields[0].optional);
}

#[test]
fn a_field_cannot_hold_a_singleton() {
    let (schema, diagnostics) =
        check(&["a Limits", "a set of Notes with", "  a Limits", "  a Title"]);
    assert_eq!(diagnostics, [Kind::SingletonFieldType]);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![("title", Type::Value("Title".into()))]
    );
}

#[test]
fn a_subset_member_field_requires_a_known_subset() {
    let (schema, diagnostics) =
        check(&["a set of Users", "a set of Notes with", "  a Verified User"]);
    assert_eq!(diagnostics, [Kind::UnknownSubsetMember]);
    assert!(schema.sets[1].fields.is_empty());
}

#[test]
fn a_field_type_takes_at_most_two_words() {
    let (_, diagnostics) = check(&["a set of Notes with", "  a Trusted Verified User"]);
    assert_eq!(diagnostics, [Kind::FieldTypeWordCount]);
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
            Kind::UnknownSubsetMember,
            Kind::DuplicateField,
            Kind::DuplicateField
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
    assert_eq!(diagnostics, [Kind::DuplicateField]);
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        vec![("share", Type::Value("Share".into()))]
    );
}

#[test]
fn fields_of_a_set_field_must_have_distinct_names() {
    let (_, diagnostics) = check(&[
        "a set of Items with",
        "  a set of Tags with",
        "    a Title",
        "    a title Text",
    ]);
    assert_eq!(diagnostics, [Kind::DuplicateField]);
}

#[test]
fn an_unnamed_collection_field_can_drop_a_final_s() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  a set of Tags"]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![(
            "tags",
            collection(Collection::Set, Type::Value("Tag".into()))
        )]
    );
}

#[test]
fn an_unnamed_collection_uses_the_declared_member_type() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a set of Categories",
        "a set of Categories (Category)",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![(
            "categories",
            collection(
                Collection::Set,
                Type::Member {
                    set: "Categories".into()
                }
            )
        )]
    );
}

#[test]
fn a_qualified_collection_keeps_its_qualifier_with_or_without_a_singular() {
    for line in [
        "  a set of Verified People (Person)",
        "  a set of Verified People",
    ] {
        let (schema, diagnostics) = check(&[
            "a set of Teams with",
            line,
            "a set of People (Person)",
            "a set of Verified People",
        ]);
        assert_eq!(diagnostics, [], "{line}");
        assert_eq!(
            field_types(&schema.sets[0].fields),
            vec![(
                "verifiedPeople",
                collection(
                    Collection::Set,
                    Type::SubsetMember {
                        set: "People".into(),
                        qualifier: "Verified".into(),
                    }
                )
            )],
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
    assert_eq!(kinds(&reading), [Kind::CollectionSingularMismatch]);
    assert_eq!(reading.diagnostics[0].at.line, common::FIRST_STATE_LINE + 1);
    assert_eq!(
        reading.diagnostics[0].at.column,
        state[1].find("Human").unwrap() + 3
    );
    assert!(reading.schema.unwrap().sets[0].fields.is_empty());
}

#[test]
fn an_unnamed_collection_needs_a_singular_if_one_cannot_be_derived() {
    let (_, diagnostics) = check(&["a set of Notes with", "  a set of People"]);
    assert_eq!(diagnostics, [Kind::MissingCollectionSingular]);
}

#[test]
fn a_collection_cannot_be_optional() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  an optional set of Tags"]);
    assert_eq!(diagnostics, [Kind::OptionalCollection]);
    assert!(!schema.sets[0].fields[0].optional);
}

#[test]
fn a_collection_cannot_be_unique() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  a unique entries seq of Item"]);
    assert_eq!(diagnostics, [Kind::UniqueCollection]);
    assert!(schema.sets[0].uniques.is_empty());
}

#[test]
fn only_set_fields_can_have_a_with_block() {
    let (schema, diagnostics) = check(&[
        "a set of Lists with",
        "  an items seq of Item with",
        "    a Bad Unknown Type",
        "    a Status is Active or Inactive",
        "    Rule: discarded sequence position",
    ]);
    assert_eq!(diagnostics, [Kind::SeqFieldBlock]);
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
    assert_eq!(kinds(&reading), [Kind::NamedCollectionSingular]);
    assert_eq!(reading.diagnostics[0].at.line, common::FIRST_STATE_LINE + 1);
    assert_eq!(
        reading.diagnostics[0].at.column,
        state[1].find('(').unwrap() + 4
    );

    let (schema, diagnostics) = check(&[state[0], "  an items seq of Item"]);
    assert_eq!(diagnostics, []);
    assert_eq!(reading.schema.unwrap(), schema);
}

#[test]
fn an_unnamed_collection_can_supply_an_explicit_singular() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  a set of People (Person)"]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![(
            "people",
            collection(Collection::Set, Type::Value("Person".into()))
        )]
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
    assert_eq!(diagnostics, []);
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
    assert_eq!(diagnostics, []);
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
            Kind::DuplicateMemberType,
        ),
        (
            ["a set of People", "a set of Accounts (People)"],
            "  a Trusted People",
            Kind::MissingSetSingular,
        ),
    ] {
        let (schema, diagnostics) = check(&[sets[0], sets[1], "a set of Notes with", field]);
        assert_eq!(
            diagnostics,
            [rejection, Kind::UnknownSubsetMember],
            "{field}"
        );
        assert!(schema.sets[1].fields.is_empty());
    }
}

#[test]
fn a_member_type_owned_by_a_later_set_does_not_count_as_rejected() {
    let (_, diagnostics) = check(&[
        "a set of Items (Person)",
        "a set of Folks (Person)",
        "a set of Notes with",
        "  a set of Person",
    ]);
    assert_eq!(
        diagnostics,
        [Kind::ParameterSetName, Kind::MissingCollectionSingular]
    );
}
