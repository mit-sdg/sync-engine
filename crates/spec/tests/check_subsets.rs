//! Plain subsets, singleton subsets, and stages.

mod common;

use common::{check, field_types, kinds, with_state};
use spec::schema::{SingletonCount, SubsetKind, Type};
use spec::written::Collection;
use spec::{Kind, read};

#[test]
fn subsets_use_the_set_name_or_member_type_according_to_the_count() {
    let (schema, diagnostics) = check(&[
        "a seq of Pinned Items",
        "a set of Shared Folders",
        "a Root Folder",
        "an optional Featured Item",
        "a set of Folders",
    ]);
    assert_eq!(diagnostics, []);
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
fn a_subset_requires_a_known_parent_set_in_the_right_form() {
    let (schema, diagnostics) = check(&[
        "a set of Pinned Item",
        "a Featured Items",
        "a set of Ready Reports",
    ]);
    assert_eq!(diagnostics, [Kind::UnknownSubsetSet; 3]);
    assert!(schema.subsets.is_empty());
}

#[test]
fn a_subset_takes_one_qualifier() {
    let (schema, diagnostics) = check(&["a set of Trusted Verified Items"]);
    assert_eq!(diagnostics, [Kind::SubsetWordCount]);
    assert!(schema.subsets.is_empty());
}

#[test]
fn a_stage_is_created_for_each_classification_value() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a set of Published Items with",
        "  a publishedAt Time",
        "  a unique Code",
        "a set of Pinned Items",
    ]);
    assert_eq!(diagnostics, []);
    let qualifiers: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.qualifier.as_str())
        .collect();
    assert_eq!(qualifiers, ["Published", "Pinned", "Draft", "Archived"]);
    for stage in [&schema.subsets[0], &schema.subsets[2], &schema.subsets[3]] {
        assert_eq!(stage.set, "Items");
        assert_eq!(
            stage.kind,
            SubsetKind::Stage {
                classification: "Status".into()
            }
        );
    }
    let published = &schema.subsets[0];
    assert_eq!(
        field_types(&published.fields),
        vec![
            ("publishedAt", Type::Value("Time".into())),
            ("code", Type::Value("Code".into()))
        ]
    );
    assert_eq!(published.uniques[0].fields, ["code"]);
    assert!(schema.subsets[2].fields.is_empty());
}

#[test]
fn a_stage_classification_creates_stages_of_the_top_level_set() {
    let (schema, diagnostics) = check(&[
        "a set of Released Grades with",
        "  a Timeliness is Late or Punctual",
        "a set of Grades with",
        "  a Stage is Draft or Released",
        "a set of Late Grades with",
        "  a sentAt Time",
        "a set of Notices with",
        "  a Late Grade",
    ]);
    assert_eq!(diagnostics, []);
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
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a seq of Draft Items",
        "an optional Published Item",
        "a Archived Item",
        "a set of Notes with",
        "  a Published Item",
    ]);
    assert_eq!(diagnostics, [Kind::StageDeclaration; 3]);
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
    let (schema, diagnostics) = check(&[
        "a set of Pinned Items",
        "a seq of Pinned Items",
        "an optional Pinned Item",
        "a set of Notes",
        "a set of Pinned Notes",
    ]);
    assert_eq!(diagnostics, [Kind::DuplicateSubset; 2]);
    assert_eq!(schema.subsets.len(), 2);
    assert_eq!(schema.subsets[0].set, "Items");
    assert_eq!(schema.subsets[1].set, "Notes");
}

#[test]
fn a_rejected_set_does_not_also_report_unknown_subset_or_member_references() {
    let (schema, diagnostics) = check(&[
        "a set of People",
        "a set of Verified People",
        "an optional Verified People",
        "a set of Teams with",
        "  a person People",
        "  a verified Verified People",
        "  a set of People",
        "  a set of Verified People (Person)",
    ]);
    assert_eq!(diagnostics, [Kind::MissingSetSingular]);
    assert!(schema.subsets.is_empty());
    assert!(schema.sets[0].fields.is_empty());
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
    let (schema, diagnostics) = check(&[
        state[0],
        state[1],
        "a set of Published Items with",
        state[3],
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(reading.schema.unwrap(), schema);
    assert_eq!(schema.subsets[0].fields[0].name, "publishedAt");
}

#[test]
fn a_duplicate_subset_contributes_stages_but_its_fields_are_skipped() {
    let (schema, diagnostics) = check(&[
        "a set of Notes",
        "a set of Pinned Notes with",
        "  a Title",
        "a set of Pinned Notes with",
        "  a Visibility is Public or Hidden",
        "  a Unknown Person",
        "  a optinal Label",
        "  unique missing",
        "a set of Notices with",
        "  a Public Note",
        "  a Hidden Note",
    ]);
    assert_eq!(diagnostics, [Kind::DuplicateSubset]);
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        vec![("title", Type::Value("Title".into()))]
    );
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![
            (
                "publicNote",
                Type::SubsetMember {
                    set: "Notes".into(),
                    qualifier: "Public".into()
                }
            ),
            (
                "hiddenNote",
                Type::SubsetMember {
                    set: "Notes".into(),
                    qualifier: "Hidden".into()
                }
            ),
        ]
    );
}

#[test]
fn classification_types_can_be_shared_across_sets_and_keep_the_first_value_order() {
    let (schema, diagnostics) = check(&[
        "a set of Reviews with",
        "  an optional outcome Status is Draft or Published",
        "a set of Items with",
        "  a Status is Published or Draft",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(schema.classifications.len(), 1);
    assert_eq!(schema.classifications[0].values, ["Draft", "Published"]);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![("outcome", Type::Classification("Status".into()))]
    );
    assert!(schema.sets[0].fields[0].optional);
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![("status", Type::Classification("Status".into()))]
    );
    assert_eq!(schema.subsets.len(), 4);
}

#[test]
fn a_classification_with_different_values_keeps_its_field_and_stages() {
    let (schema, diagnostics) = check(&[
        "a set of Reviews with",
        "  a Status is Draft or Published",
        "a set of Posts with",
        "  a Status is Open or Closed",
        "a set of Notices with",
        "  a Open Post",
        "  a Closed Post",
    ]);
    assert_eq!(diagnostics, [Kind::ClassificationValuesDiffer]);
    assert_eq!(schema.classifications[0].values, ["Draft", "Published"]);
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![("status", Type::Classification("Status".into()))]
    );
    assert_eq!(
        field_types(&schema.sets[2].fields),
        vec![
            (
                "openPost",
                Type::SubsetMember {
                    set: "Posts".into(),
                    qualifier: "Open".into()
                }
            ),
            (
                "closedPost",
                Type::SubsetMember {
                    set: "Posts".into(),
                    qualifier: "Closed".into()
                }
            ),
        ]
    );
}

#[test]
fn a_classification_with_a_repeated_value_keeps_each_distinct_stage() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a Status is Open or Open",
        "  a Open Note",
    ]);
    assert_eq!(diagnostics, [Kind::RepeatedClassificationValue]);
    assert_eq!(schema.classifications[0].values, ["Open"]);
    assert_eq!(schema.subsets.len(), 1);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![
            ("status", Type::Classification("Status".into())),
            (
                "openNote",
                Type::SubsetMember {
                    set: "Notes".into(),
                    qualifier: "Open".into()
                }
            ),
        ]
    );
}

#[test]
fn a_set_and_its_subsets_share_one_stage_namespace() {
    let (schema, diagnostics) = check(&[
        "a set of Grades with",
        "  a Status is Draft or Released",
        "a set of Released Grades with",
        "  a Timeliness is Late or Draft",
        "a set of Notices with",
        "  a Late Grade",
        "  a Draft Grade",
    ]);
    assert_eq!(diagnostics, [Kind::SharedStageValue]);
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        vec![("timeliness", Type::Classification("Timeliness".into()))]
    );
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![
            (
                "lateGrade",
                Type::SubsetMember {
                    set: "Grades".into(),
                    qualifier: "Late".into()
                }
            ),
            (
                "draftGrade",
                Type::SubsetMember {
                    set: "Grades".into(),
                    qualifier: "Draft".into()
                }
            ),
        ]
    );
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Stage {
            classification: "Status".into()
        }
    );
}

#[test]
fn a_classification_type_cannot_share_a_member_type_name_in_either_order() {
    for (lines, index) in [
        (
            [
                "a set of Priorities (Priority)",
                "a set of Orders with",
                "  a rank Priority is Low or High",
            ],
            2,
        ),
        (
            [
                "a set of Orders with",
                "  a rank Priority is Low or High",
                "a set of Priorities (Priority)",
            ],
            1,
        ),
    ] {
        let mut state = lines.to_vec();
        state.extend(["a set of Notices with", "  a High Order"]);
        let reading = read(&with_state(&state));
        assert_eq!(kinds(&reading), [Kind::ClassificationTypeCollision]);
        assert_eq!(
            reading.diagnostics[0].at.line,
            common::FIRST_STATE_LINE + index
        );
        assert_eq!(
            reading.diagnostics[0].at.column,
            state[index].find("Priority").unwrap() + 3
        );
        let schema = reading.schema.unwrap();
        let orders = schema.sets.iter().find(|set| set.name == "Orders").unwrap();
        assert_eq!(
            field_types(&orders.fields),
            vec![("rank", Type::Classification("Priority".into()))]
        );
        assert_eq!(
            field_types(&schema.sets[2].fields),
            vec![(
                "highOrder",
                Type::SubsetMember {
                    set: "Orders".into(),
                    qualifier: "High".into()
                }
            )]
        );
    }
}

#[test]
fn a_classification_type_cannot_share_a_parameter_name() {
    let (_, diagnostics) = check(&["a set of Orders with", "  a Item is Low or High"]);
    assert_eq!(diagnostics, [Kind::ClassificationTypeCollision]);
}

#[test]
fn a_classification_type_cannot_share_a_singleton_name() {
    let (_, diagnostics) = check(&["a set of Orders with", "  a Mode is Low or High", "a Mode"]);
    assert_eq!(diagnostics, [Kind::ClassificationTypeCollision]);
}

#[test]
fn subsets_with_the_same_written_words_can_have_different_parents() {
    let (schema, diagnostics) = check(&[
        "a set of People (Person)",
        "a set of Accounts (People)",
        "a set of Verified People",
        "an optional Verified People",
    ]);
    assert_eq!(diagnostics, []);
    let sets: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.set.as_str())
        .collect();
    assert_eq!(sets, ["People", "Accounts"]);
}

#[test]
fn a_stage_of_a_subset_classification_inherits_only_the_top_level_set_fields() {
    let (schema, diagnostics) = check(&[
        "a set of Grades with",
        "  a Code",
        "a set of Released Grades with",
        "  a sentAt Time",
        "  a Timeliness is Late or Punctual",
        "a set of Late Grades with",
        "  a sentAt Time",
        "  unique code",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.subsets[1].fields),
        vec![("sentAt", Type::Value("Time".into()))]
    );
    assert_eq!(schema.subsets[1].uniques[0].fields, ["code"]);
}
