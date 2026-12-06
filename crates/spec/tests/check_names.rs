//! Set, singleton, and parameter names in the checked schema.

mod common;

use common::{kinds, with_state};
use spec::schema::{Declared, Owner, SingletonCount, Type};
use spec::written::Collection;
use spec::{Kind, read};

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
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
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
fn a_parameter_gets_one_set_name() {
    let source = with_state(&["a set of Items (Product) with", "  a Title"])
        .replace("[Item]", "[Item, Item]");
    let reading = read(&source);
    assert_eq!(
        kinds(&reading),
        [Kind::DuplicateParameter, Kind::ParameterSetName]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.parameters, ["Item"]);
    assert_eq!(schema.sets.len(), 1);
    assert_eq!(schema.sets[0].member, "Item");
    assert_eq!(schema.sets[0].declared, Declared::Implicit);
}

#[test]
fn a_set_needs_a_final_s_or_an_explicit_singular() {
    let reading = read(&with_state(&[
        "a set of People",
        "a seq of Children",
        "a set of Categories (Category)",
        "a set of Diarys",
    ]));
    assert_eq!(
        kinds(&reading),
        [Kind::MissingSetSingular, Kind::MissingSetSingular]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].member, "Category");
    assert_eq!(schema.sets[1].member, "Diary");
}

#[test]
fn a_singleton_has_a_count_and_no_explicit_singular() {
    let reading = read(&with_state(&[
        "a Limits with",
        "  a Duration",
        "an optional Terms with",
        "  a Body",
        "a Policy (Policies)",
    ]));
    assert_eq!(kinds(&reading), [Kind::SingletonSingular]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.singletons[0].name, "Limits");
    assert_eq!(schema.singletons[0].count, SingletonCount::Exactly);
    assert_eq!(schema.singletons[0].fields[0].name, "duration");
    assert_eq!(schema.singletons[1].count, SingletonCount::AtMost);
    assert_eq!(
        schema.singletons[1].fields[0].ty,
        Type::Value("Body".into())
    );
}

#[test]
fn declarations_and_member_types_must_be_distinct() {
    let reading = read(&with_state(&[
        "a set of Reviews (Review)",
        "a seq of Notes",
        "a set of Reviews (Report)",
        "a set of Reports (Review)",
        "a Limits",
        "an optional Limits",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::DuplicateDeclaration,
            Kind::DuplicateMemberType,
            Kind::DuplicateDeclaration,
        ]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].member, "Review");
    assert_eq!(schema.sets[1].member, "Note");
    assert_eq!(schema.sets.len(), 3);
    assert_eq!(schema.singletons.len(), 1);
}

#[test]
fn a_singleton_name_cannot_be_a_set_member_or_parameter_name() {
    let reading = read(&with_state(&[
        "a Reviews",
        "a Review",
        "a Item",
        "a Items",
        "a Limits",
        "a set of Reviews",
    ]));
    assert_eq!(kinds(&reading), [Kind::SingletonNameCollision; 4]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.singletons.len(), 1);
    assert_eq!(schema.singletons[0].name, "Limits");
}

#[test]
fn a_schema_requires_a_concept_header() {
    let source = with_state(&["a set of Items"]).replace("concept Example", "concept example");
    let reading = read(&source);
    assert_eq!(kinds(&reading), [Kind::MalformedHeader]);
    assert!(reading.schema.is_none());
}
