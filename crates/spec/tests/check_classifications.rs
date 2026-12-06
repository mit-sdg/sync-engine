//! Classification types and their stages.

mod common;

use common::{FIRST_STATE_LINE, check, field_types, kinds, with_state};
use spec::schema::{SubsetKind, Type};
use spec::{Kind, Position, read};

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
    let state = [
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a seq of Draft Items",
        "an optional Published Item",
        "a Archived Item",
        "a set of Notes with",
        "  a Published Item",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::StageDeclaration; 3]);
    for (diagnostic, (index, qualifier)) in
        reading
            .diagnostics
            .iter()
            .zip([(2, "Draft"), (3, "Published"), (4, "Archived")])
    {
        assert_eq!(
            diagnostic.at,
            Position {
                line: FIRST_STATE_LINE + index,
                column: state[index].find(qualifier).unwrap() + 3,
            }
        );
    }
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
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Status is Open,",
        "    Re\u{301}vise\u{301}, or Open",
        "  a Open Note",
    ]));
    assert_eq!(kinds(&reading), [Kind::RepeatedClassificationValue]);
    assert_eq!(
        reading.diagnostics[0].at,
        Position {
            line: FIRST_STATE_LINE + 2,
            column: 20
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.classifications[0].values, ["Open", "Révisé"]);
    assert_eq!(schema.subsets.len(), 2);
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
fn a_classification_type_cannot_share_a_member_parameter_or_singleton_name() {
    for (declaration, ty, first) in [
        (Some("a set of Priorities (Priority)"), "Priority", true),
        (Some("a set of Priorities (Priority)"), "Priority", false),
        (None, "Item", false),
        (Some("a Mode"), "Mode", false),
    ] {
        let classification = format!("  a rank {ty} is Low or High");
        let mut state = vec!["a set of Orders with", &classification];
        if let Some(declaration) = declaration {
            if first {
                state.insert(0, declaration);
            } else {
                state.push(declaration);
            }
        }
        state.extend(["a set of Notices with", "  a High Order"]);
        let reading = read(&with_state(&state));
        assert_eq!(
            kinds(&reading),
            [Kind::ClassificationTypeCollision],
            "{state:?}"
        );
        assert_eq!(
            reading.diagnostics[0].at,
            Position {
                line: FIRST_STATE_LINE + if first { 2 } else { 1 },
                column: 12,
            }
        );
        let schema = reading.schema.unwrap();
        let orders = schema.sets.iter().find(|set| set.name == "Orders").unwrap();
        assert_eq!(
            field_types(&orders.fields),
            [("rank", Type::Classification(ty.into()))]
        );
        let notices = schema
            .sets
            .iter()
            .find(|set| set.name == "Notices")
            .unwrap();
        assert_eq!(
            field_types(&notices.fields),
            [(
                "highOrder",
                Type::SubsetMember {
                    set: "Orders".into(),
                    qualifier: "High".into(),
                }
            )]
        );
    }
}

// This is the current behavior while the question of stage inheritance is open.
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

#[test]
fn repeating_a_declaration_does_not_repeat_its_classification() {
    for (declaration, duplicate, stages) in [
        ("a set of Items with", Kind::DuplicateDeclaration, 2),
        ("a Settings with", Kind::DuplicateDeclaration, 0),
        ("a set of Ready Items with", Kind::DuplicateSubset, 2),
    ] {
        let (schema, diagnostics) = check(&[
            declaration,
            "  a Status is Draft or Final",
            declaration,
            "  a Status is Draft or Final",
        ]);
        assert_eq!(diagnostics, [duplicate], "{declaration}");
        assert_eq!(schema.classifications.len(), 1);
        assert_eq!(
            schema
                .subsets
                .iter()
                .filter(|subset| matches!(subset.kind, SubsetKind::Stage { .. }))
                .count(),
            stages,
            "{declaration}"
        );
    }
}

#[test]
fn repeating_a_field_does_not_repeat_its_classification() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  a Status is Draft or Final",
        "  a Status is Draft or Final",
    ]);
    assert_eq!(diagnostics, [Kind::DuplicateField]);
    assert_eq!(schema.subsets.len(), 2);
}

#[test]
fn a_subset_repeating_its_sets_classification_reports_only_a_duplicate_field() {
    for (subset_values, subset_first, stages) in [
        ("Draft or Final", false, 3),
        ("Draft or Final", true, 3),
        ("Final or Draft", true, 3),
        ("Draft, Archived, or Draft", true, 4),
    ] {
        let subset_field = format!("  a Status is {subset_values}");
        let mut state = [
            "a set of Items with",
            "  a Status is Draft or Final",
            "a set of Flagged Items with",
            &subset_field,
        ];
        if subset_first {
            state.rotate_left(2);
        }
        let reading = read(&with_state(&state));
        assert_eq!(kinds(&reading), [Kind::DuplicateField], "{state:?}");
        assert_eq!(
            reading.diagnostics[0].at.line,
            FIRST_STATE_LINE + if subset_first { 1 } else { 3 }
        );
        let schema = reading.schema.unwrap();
        assert_eq!(schema.classifications[0].values, ["Draft", "Final"]);
        assert_eq!(schema.subsets.len(), stages);
    }
}

#[test]
fn a_duplicate_field_still_registers_its_classification_type_and_stages() {
    for (first_field, values) in [
        ("  a flag Status is Open or Closed", "Hidden or Visible"),
        ("  a flag Status", "Hidden, Visible, or Hidden"),
    ] {
        let (schema, diagnostics) = check(&[
            "a set of Notes with",
            first_field,
            &format!("  a flag Visibility is {values}"),
            "a set of Notices with",
            "  a Hidden Note",
            "  a Visibility",
        ]);
        assert_eq!(diagnostics, [Kind::DuplicateField], "{first_field}");
        assert_eq!(
            field_types(&schema.sets[1].fields),
            [
                (
                    "hiddenNote",
                    Type::SubsetMember {
                        set: "Notes".into(),
                        qualifier: "Hidden".into(),
                    },
                ),
                ("visibility", Type::Classification("Visibility".into())),
            ]
        );
    }
}

#[test]
fn a_line_sharing_two_stage_values_reports_only_the_first_and_keeps_the_others() {
    for (phase, continuation, line, column, stages) in [
        (
            "  a Phase is Open or Closed",
            "",
            FIRST_STATE_LINE + 2,
            16,
            2,
        ),
        (
            "  a Phase is Review,",
            "    Préparé, Open, or Closed",
            FIRST_STATE_LINE + 3,
            16,
            4,
        ),
    ] {
        let reading = read(&with_state(&[
            "a set of Items with",
            "  a Status is Open or Closed",
            phase,
            continuation,
        ]));
        assert_eq!(kinds(&reading), [Kind::SharedStageValue]);
        assert_eq!(reading.diagnostics[0].at, Position { line, column });
        let schema = reading.schema.unwrap();
        assert_eq!(schema.subsets.len(), stages);
        for subset in &schema.subsets[2..] {
            assert_eq!(
                subset.kind,
                SubsetKind::Stage {
                    classification: "Phase".into()
                }
            );
        }
    }
}

#[test]
fn sibling_subsets_can_have_classifications_with_the_same_field_name() {
    let (schema, diagnostics) = check(&[
        "a set of First Items with",
        "  a status Visibility is Public or Hidden",
        "a set of Second Items with",
        "  a status Priority is Low or High",
        "a set of Notes with",
        "  a High Item",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        [("status", Type::Classification("Visibility".into()))]
    );
    assert_eq!(
        field_types(&schema.subsets[1].fields),
        [("status", Type::Classification("Priority".into()))]
    );
    assert_eq!(schema.subsets[5].qualifier, "High");
    assert_eq!(schema.subsets[5].set, "Items");
}
