//! Set, singleton, and parameter names in the checked schema.

mod common;

use common::{check, field_types, located, with_state};
use spec::read;
use spec::schema::{Declared, Owner, SingletonCount, Type};
use spec::written::Collection;

#[test]
fn written_sets_supply_parameters_and_unused_parameters_have_implicit_sets() {
    let source = with_state(&[
        "a seq of Items with",
        "  a Title",
        "a set of People (Person)",
        "a seq of Reviews",
    ])
    .replace("[Item]", "[Item, Author, Person, Reader]");
    let reading = read(&source);
    assert_eq!(located(&reading), Vec::<String>::new());
    let schema = reading.schema.unwrap();
    assert_eq!(schema.parameters, ["Item", "Author", "Person", "Reader"]);
    let sets: Vec<_> = schema.sets.iter().map(|set| set.name.as_str()).collect();
    assert_eq!(sets, ["Items", "People", "Reviews", "Authors", "Readers"]);
    assert_eq!(schema.sets[0].member, "Item");
    assert_eq!(schema.sets[0].collection, Collection::Seq);
    assert_eq!(schema.sets[0].owner, Owner::Parameter);
    assert_eq!(schema.sets[0].declared, Declared::Written);
    assert_eq!(schema.sets[0].fields[0].ty, Type::Value("Title".into()));
    assert_eq!(schema.sets[1].member, "Person");
    assert_eq!(schema.sets[1].owner, Owner::Parameter);
    assert_eq!(schema.sets[2].owner, Owner::Concept);
    assert_eq!(schema.sets[3].member, "Author");
    assert_eq!(schema.sets[3].collection, Collection::Set);
    assert_eq!(schema.sets[3].owner, Owner::Parameter);
    assert_eq!(schema.sets[3].declared, Declared::Implicit);
    assert!(schema.sets[3].fields.is_empty());
}

#[test]
fn a_parameter_can_only_be_listed_once() {
    let source = with_state(&["a set of Notes"]).replace("[Item]", "[Item, Item]");
    let reading = read(&source);
    assert_eq!(located(&reading), ["1:24 DuplicateParameter"]);
    assert_eq!(reading.schema.unwrap().parameters, ["Item"]);
}

#[test]
fn a_parameter_sets_name_is_reserved_for_its_member_type() {
    let (schema, diagnostics) = check(&["a set of Items (Product) with", "  a Title"]);
    assert_eq!(diagnostics, ["10:12 ParameterSetName"]);
    assert_eq!(schema.sets.len(), 1);
    assert_eq!(schema.sets[0].member, "Item");
    assert_eq!(schema.sets[0].declared, Declared::Implicit);
}

#[test]
fn a_set_needs_a_final_s_or_an_explicit_singular() {
    let (schema, diagnostics) = check(&[
        "a set of People",
        "a seq of Children",
        "a set of Categories (Category)",
        "a set of Diarys",
    ]);
    assert_eq!(
        diagnostics,
        ["10:12 MissingSetSingular", "11:12 MissingSetSingular"]
    );
    assert_eq!(schema.sets[0].member, "Category");
    assert_eq!(schema.sets[1].member, "Diary");
}

#[test]
fn a_singleton_has_an_exact_or_optional_count() {
    let (schema, diagnostics) = check(&[
        "a Limits with",
        "  a Duration",
        "an optional Terms with",
        "  a Body",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(schema.singletons[0].count, SingletonCount::Exactly);
    assert_eq!(schema.singletons[1].count, SingletonCount::AtMost);
    assert_eq!(
        field_types(&schema.singletons[0].fields),
        vec![("duration", Type::Value("Duration".into()))]
    );
    assert_eq!(
        field_types(&schema.singletons[1].fields),
        vec![("body", Type::Value("Body".into()))]
    );
}

#[test]
fn a_singleton_cannot_declare_a_singular() {
    let (schema, diagnostics) = check(&["a Policy (Policies)"]);
    assert_eq!(diagnostics, ["10:13 SingletonSingular"]);
    assert_eq!(schema.singletons[0].name, "Policy");
}

#[test]
fn two_sets_cannot_have_the_same_member_type() {
    let (schema, diagnostics) = check(&[
        "a set of Reviews",
        "a set of Reports (Review)",
        "a set of Pinned Reviews",
        "a set of Pinned Reports",
        "a set of Notes with",
        "  a Pinned Review",
    ]);
    assert_eq!(diagnostics, ["11:12 DuplicateMemberType"]);
    assert_eq!(schema.subsets.len(), 1);
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![(
            "pinnedReview",
            Type::SubsetMember {
                set: "Reviews".into(),
                qualifier: "Pinned".into()
            }
        )]
    );
}

#[test]
fn a_singleton_name_cannot_be_a_set_member_or_parameter_name() {
    let (schema, diagnostics) = check(&[
        "a Reviews",
        "a Review",
        "a Item",
        "a Items",
        "a Limits",
        "a set of Reviews",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:5 SingletonNameCollision",
            "11:5 SingletonNameCollision",
            "12:5 SingletonNameCollision",
            "13:5 SingletonNameCollision"
        ]
    );
    assert_eq!(schema.singletons.len(), 1);
    assert_eq!(schema.singletons[0].name, "Limits");
}

#[test]
fn a_repeated_singleton_still_checks_its_singular() {
    let (schema, diagnostics) = check(&["a Limits", "a Limits (Limit)"]);
    assert_eq!(
        diagnostics,
        ["11:5 DuplicateDeclaration", "11:13 SingletonSingular"]
    );
    assert_eq!(schema.singletons.len(), 1);
}
