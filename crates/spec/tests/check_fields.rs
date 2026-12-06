//! Field names, field types, classifications, and field modifiers.

mod common;

use common::{kinds, with_state};
use spec::schema::Type;
use spec::written::Collection;
use spec::{Kind, read};

#[test]
fn fields_resolve_members_subsets_classifications_and_opaque_values() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  an Item",
        "  a Category",
        "  a Verified User",
        "  a reviewStatus Status",
        "  an optional Title",
        "  a Başlıq",
        "a set of Users with",
        "  an optional Status is Verified or Banned",
        "a set of Categories (Category) with",
        "  a Title",
        "  a Weight",
        "a Limits with",
        "  an Amount",
    ]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let schema = reading.schema.unwrap();
    let fields = &schema.sets[0].fields;
    assert_eq!(
        fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        [
            "item",
            "category",
            "verifiedUser",
            "reviewStatus",
            "title",
            "başlıq"
        ]
    );
    assert_eq!(
        fields[0].ty,
        Type::Member {
            set: "Items".into()
        }
    );
    assert_eq!(
        fields[1].ty,
        Type::Member {
            set: "Categories".into()
        }
    );
    assert_eq!(
        fields[2].ty,
        Type::SubsetMember {
            set: "Users".into(),
            qualifier: "Verified".into()
        }
    );
    assert_eq!(fields[3].ty, Type::Classification("Status".into()));
    assert_eq!(fields[4].ty, Type::Value("Title".into()));
    assert!(fields[4].optional);
    assert_eq!(schema.value_types, ["Title", "Başlıq", "Weight", "Amount"]);
}

#[test]
fn field_type_errors_leave_other_fields_resolved() {
    let reading = read(&with_state(&[
        "a Limits",
        "a set of Users",
        "a set of Notes with",
        "  a Limits",
        "  a Verified User",
        "  a Trusted Verified User",
        "  a Title",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::SingletonFieldType,
            Kind::UnknownSubsetMember,
            Kind::FieldTypeWordCount,
        ]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[1].fields.len(), 1);
    assert_eq!(schema.value_types, ["Title"]);
}

#[test]
fn duplicate_field_names_include_inherited_and_unresolved_fields() {
    let reading = read(&with_state(&[
        "a set of Published Items with",
        "  a title Text",
        "  a Share",
        "a set of Items with",
        "  a Title",
        "  a Status is Draft or Published",
        "  a draft Unknown Author",
        "  a draft Text",
        "  a set of Tags with",
        "    a Title",
        "    a title Text",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::DuplicateField,
            Kind::UnknownSubsetMember,
            Kind::DuplicateField,
            Kind::DuplicateField,
        ]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets[0].fields[0].name, "share");
    assert_eq!(schema.sets[0].fields[0].name, "title");
    assert_eq!(schema.value_types, ["Share", "Title", "Tag"]);
}

#[test]
fn collections_resolve_their_elements_and_own_their_pair_fields() {
    let reading = read(&with_state(&[
        "a set of Collections with",
        "  a set of Tags",
        "  a set of People (Person)",
        "  an items seq of Item",
        "  a set of Verified Users",
        "  a set of Parts with",
        "    an optional Note",
        "    a unique Amount",
        "    Rule: the amount is positive",
        "    unique note and amount",
        "  Rule: a collection has a part",
        "a set of Users",
        "a set of Verified Users",
        "Rule: every collection has a name",
    ]));
    assert_eq!(kinds(&reading), [Kind::OptionalUniqueField]);
    let schema = reading.schema.unwrap();
    let fields = &schema.sets[0].fields;
    let expected = [
        ("tags", Collection::Set, Type::Value("Tag".into())),
        ("people", Collection::Set, Type::Value("Person".into())),
        (
            "items",
            Collection::Seq,
            Type::Member {
                set: "Items".into(),
            },
        ),
        (
            "verifiedUsers",
            Collection::Set,
            Type::SubsetMember {
                set: "Users".into(),
                qualifier: "Verified".into(),
            },
        ),
    ];
    for (field, (name, collection, element)) in fields.iter().zip(expected) {
        assert_eq!(field.name, name);
        assert_eq!(
            field.ty,
            Type::Collection {
                collection,
                element: Box::new(element),
                fields: vec![],
                uniques: vec![],
            }
        );
    }
    let Type::Collection {
        element,
        fields: pair_fields,
        uniques,
        ..
    } = &fields[4].ty
    else {
        panic!("expected a collection field")
    };
    assert_eq!(element.as_ref(), &Type::Value("Part".into()));
    assert_eq!(pair_fields[0].name, "note");
    assert!(pair_fields[0].optional);
    assert_eq!(uniques.len(), 2);
    assert_eq!(uniques[0].fields, ["amount"]);
    assert_eq!(uniques[1].fields, ["note", "amount"]);
    assert_eq!(
        schema.value_types,
        ["Tag", "Person", "Part", "Note", "Amount"]
    );
    assert_eq!(
        schema.rules,
        [
            "the amount is positive",
            "a collection has a part",
            "every collection has a name"
        ]
    );
}

#[test]
fn collection_fields_need_resolvable_elements_and_disallow_optional_and_unique() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a set of People",
        "  an optional set of Tags",
        "  a unique entries seq of Item",
        "  a set of Unknown Authors",
        "  a set of Trusted Verified Users",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::MissingCollectionSingular,
            Kind::OptionalCollection,
            Kind::UniqueCollection,
            Kind::UnknownSubsetMember,
            Kind::FieldTypeWordCount,
        ]
    );
    let schema = reading.schema.unwrap();
    let notes = &schema.sets[0];
    assert_eq!(notes.fields.len(), 2);
    assert!(notes.fields.iter().all(|field| !field.optional));
    assert!(notes.uniques.is_empty());
}

#[test]
fn classification_types_can_be_shared_and_preserve_the_first_value_order() {
    let reading = read(&with_state(&[
        "a set of Reviews with",
        "  an optional outcome Status is Draft or Published",
        "a set of Items with",
        "  a Status is Published or Draft",
        "a set of Posts with",
        "  a Status is Open or Closed",
        "  a Visibility is Listed or Hidden",
    ]));
    assert_eq!(kinds(&reading), [Kind::ClassificationValuesDiffer]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.classifications.len(), 2);
    assert_eq!(schema.classifications[0].name, "Status");
    assert_eq!(schema.classifications[0].values, ["Draft", "Published"]);
    assert_eq!(schema.sets[0].fields[0].name, "outcome");
    assert!(schema.sets[0].fields[0].optional);
    assert_eq!(schema.sets[1].fields[0].name, "status");
    assert_eq!(schema.sets[2].fields.len(), 1);
    assert_eq!(
        schema.sets[2].fields[0].ty,
        Type::Classification("Visibility".into())
    );
}

#[test]
fn a_set_and_its_subsets_share_one_stage_namespace() {
    let reading = read(&with_state(&[
        "a set of Grades with",
        "  a Status is Draft or Released",
        "  a Visibility is Shown or Hidden",
        "a set of Released Grades with",
        "  a Timeliness is Late or Draft",
        "a set of Notices with",
        "  a Late Grade",
        "  a Draft Grade",
    ]));
    assert_eq!(kinds(&reading), [Kind::SharedStageValue]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[1].fields.len(), 1);
    assert_eq!(
        schema.sets[1].fields[0].ty,
        Type::SubsetMember {
            set: "Grades".into(),
            qualifier: "Draft".into()
        }
    );
    assert_eq!(schema.subsets.len(), 4);
}

#[test]
fn a_classification_lists_each_value_once() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Status is Draft, Draft, or Published",
        "  a Draft Note",
    ]));
    assert_eq!(kinds(&reading), [Kind::RepeatedClassificationValue]);
    let schema = reading.schema.unwrap();
    assert!(schema.classifications.is_empty());
    assert!(schema.subsets.is_empty());
}

#[test]
fn the_unique_modifier_applies_to_fields_of_sets_but_not_singletons() {
    let reading = read(&with_state(&[
        "a Limits with",
        "  a unique Code",
        "  a unique Mode is Low or High",
        "  a set of Scopes with",
        "    a unique Name",
        "a set of Items with",
        "  an optional unique Code",
        "  a unique State is Draft or Published",
    ]));
    assert_eq!(kinds(&reading), [Kind::UniqueSingletonField; 2]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques[0].fields, ["code"]);
    assert_eq!(schema.sets[0].uniques[1].fields, ["state"]);
    assert!(schema.sets[0].fields[0].optional);
    let Type::Collection { uniques, .. } = &schema.singletons[0].fields[2].ty else {
        panic!("expected a collection field")
    };
    assert_eq!(uniques[0].fields, ["name"]);
}

#[test]
fn only_set_fields_can_have_a_with_block() {
    let state = [
        "a set of Lists with",
        "  an items seq of Item with",
        "    a Bad Unknown Type",
        "    a Status is Active or Inactive",
        "    Rule: discarded sequence position",
        "    not a field",
        "  a set of Tags with",
        "    a Weight",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::SeqFieldBlock]);
    let schema = reading.schema.unwrap();
    assert_eq!(
        schema.sets[0].fields[0].ty,
        Type::Collection {
            collection: Collection::Seq,
            element: Box::new(Type::Member {
                set: "Items".into()
            }),
            fields: vec![],
            uniques: vec![],
        }
    );
    assert!(schema.classifications.is_empty());
    assert!(schema.rules.is_empty());
    assert_eq!(schema.value_types, ["Tag", "Weight"]);

    let reading = read(&with_state(&[
        state[0],
        "  an items seq of Item",
        state[6],
        state[7],
    ]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(reading.schema.unwrap(), schema);
}

#[test]
fn only_unnamed_collection_fields_can_specify_an_explicit_singular() {
    let state = [
        "a set of Lists with",
        "  an items seq of Item (Other)",
        "  a set of People (Person)",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::NamedCollectionSingular]);
    let at = reading.diagnostics[0].at;
    assert_eq!(at.line, common::FIRST_STATE_LINE + 1);
    assert_eq!(at.column, state[1].find('(').unwrap() + 4);
    let schema = reading.schema.unwrap();

    let reading = read(&with_state(&[state[0], "  an items seq of Item", state[2]]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(reading.schema.unwrap(), schema);
    assert_eq!(schema.value_types, ["Person"]);
}
