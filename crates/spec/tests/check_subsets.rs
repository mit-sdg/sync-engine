//! Plain subsets, singleton subsets, and stages.

mod common;

use common::{kinds, with_state};
use spec::schema::{SingletonCount, SubsetKind, Type};
use spec::written::Collection;
use spec::{Kind, read};

#[test]
fn subsets_use_the_set_name_or_member_type_according_to_the_count() {
    let reading = read(&with_state(&[
        "a seq of Pinned Items",
        "a set of Shared Folders",
        "a Root Folder",
        "an optional Featured Item",
        "a set of Folders",
    ]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets[0].set, "Items");
    assert_eq!(
        schema.subsets[0].kind,
        SubsetKind::Plain {
            collection: Collection::Seq
        }
    );
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Plain {
            collection: Collection::Set
        }
    );
    assert_eq!(schema.subsets[2].set, "Folders");
    assert_eq!(
        schema.subsets[2].kind,
        SubsetKind::Singleton {
            count: SingletonCount::Exactly
        }
    );
    assert_eq!(
        schema.subsets[3].kind,
        SubsetKind::Singleton {
            count: SingletonCount::AtMost
        }
    );
}

#[test]
fn the_parent_must_exist_and_the_subset_takes_one_qualifier() {
    let reading = read(&with_state(&[
        "a set of Pinned Item",
        "a Featured Items",
        "a set of Ready Reports",
        "a set of Trusted Verified Items",
        "a set of Trusted Items",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::UnknownSubsetSet,
            Kind::UnknownSubsetSet,
            Kind::UnknownSubsetSet,
            Kind::SubsetWordCount,
        ]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets.len(), 1);
    assert_eq!(schema.subsets[0].qualifier, "Trusted");
}

#[test]
fn a_stage_is_created_for_each_classification_value() {
    let reading = read(&with_state(&[
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a set of Published Items with",
        "  a publishedAt Time",
        "  a unique Code",
        "a set of Pinned Items",
    ]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let schema = reading.schema.unwrap();
    let qualifiers: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.qualifier.as_str())
        .collect();
    assert_eq!(qualifiers, ["Draft", "Published", "Archived", "Pinned"]);
    for stage in &schema.subsets[..3] {
        assert_eq!(stage.set, "Items");
        assert_eq!(
            stage.kind,
            SubsetKind::Stage {
                classification: "Status".into()
            }
        );
    }
    let published = &schema.subsets[1];
    assert_eq!(published.fields[0].name, "publishedAt");
    assert_eq!(published.fields[0].ty, Type::Value("Time".into()));
    assert_eq!(published.uniques[0].fields, ["code"]);
    assert!(schema.subsets[0].fields.is_empty());
}

#[test]
fn a_stage_classification_creates_stages_of_the_top_level_set() {
    let reading = read(&with_state(&[
        "a set of Released Grades with",
        "  a Timeliness is Late or Punctual",
        "a set of Grades with",
        "  a Stage is Draft or Released",
        "a set of Late Grades with",
        "  a sentAt Time",
        "a set of Notices with",
        "  a Late Grade",
    ]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let schema = reading.schema.unwrap();
    let late = schema
        .subsets
        .iter()
        .find(|subset| subset.qualifier == "Late")
        .unwrap();
    assert_eq!(late.set, "Grades");
    assert_eq!(
        late.kind,
        SubsetKind::Stage {
            classification: "Timeliness".into()
        }
    );
    assert_eq!(late.fields[0].name, "sentAt");
    assert_eq!(
        schema.sets[1].fields[0].ty,
        Type::SubsetMember {
            set: "Grades".into(),
            qualifier: "Late".into()
        }
    );
}

#[test]
fn a_declared_stage_must_use_a_set() {
    let reading = read(&with_state(&[
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a seq of Draft Items",
        "an optional Published Item",
        "a Archived Item",
        "a set of Notes with",
        "  a Published Item",
    ]));
    assert_eq!(kinds(&reading), [Kind::StageDeclaration; 3]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets.len(), 3);
    assert_eq!(
        schema.sets[1].fields[0].ty,
        Type::SubsetMember {
            set: "Items".into(),
            qualifier: "Published".into()
        }
    );
}

#[test]
fn a_subset_can_only_be_declared_once_even_with_a_different_count() {
    let reading = read(&with_state(&[
        "a set of Pinned Items",
        "a seq of Pinned Items",
        "an optional Pinned Item",
        "a set of Notes",
        "a set of Pinned Notes",
    ]));
    assert_eq!(kinds(&reading), [Kind::DuplicateSubset; 2]);
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets.len(), 2);
    assert_eq!(schema.subsets[0].set, "Items");
    assert_eq!(schema.subsets[1].set, "Notes");
}

#[test]
fn a_rejected_set_does_not_also_report_an_unknown_subset_parent() {
    let reading = read(&with_state(&[
        "a set of People",
        "a set of Verified People",
    ]));
    assert_eq!(kinds(&reading), [Kind::MissingSetSingular]);
    assert!(reading.schema.unwrap().subsets.is_empty());
}

#[test]
fn a_subset_uses_its_parent_sets_member_type_without_an_explicit_singular() {
    let state = [
        "a set of Items with",
        "  a Status is Draft or Published",
        "a set of Published Items (Other) with",
        "  a publishedAt Time",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::SubsetSingular]);
    let at = reading.diagnostics[0].at;
    assert_eq!(at.line, common::FIRST_STATE_LINE + 2);
    assert_eq!(at.column, state[2].find('(').unwrap() + 4);
    let schema = reading.schema.unwrap();

    let reading = read(&with_state(&[
        state[0],
        state[1],
        "a set of Published Items with",
        state[3],
    ]));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(reading.schema.unwrap(), schema);
    assert_eq!(schema.subsets[1].fields[0].name, "publishedAt");
}
